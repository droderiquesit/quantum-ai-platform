# 68 — Exit Strategies

Whether to keep, change or sell a business the owner holds, decided on a
date and on numbers. What it is worth uses the methods of
[49](49-Business-Valuation.md); where the money goes afterwards is in
[69](69-Capital-Recycling.md); the reason to buy it in the first place is in
[46](46-Business-Acquisition-Engine.md).

## 1. Verdict

- **Holding is a decision and gets the same page as selling.** Once a year,
  and when a named event happens, each asset is asked: would the owner buy it
  today at this price? Class `ADD`, priority `PX`, Phase 21.
- **A quick sale of a leveraged small business usually loses money.** Sold
  after one year with nothing changed, the median purchase returns 23,242 of
  the 42,099 dollars put in. With earnings a fifth lower the owner still owes
  the lender 52,536 dollars after the sale [E, section 3.2].
- **So the exit is paid by repaying the loan, not by the market.** In the
  same example every dollar left after the sale is loan the business has
  repaid, because the selling fee takes back the deposit. A plan that needs a
  higher multiple at sale is a hope, and is labelled one.
- **Readiness to sell is a by-product of running it well.** The papers a
  buyer will ask for are the ones the owner asked the seller for. A company
  that closes its books monthly has most of them.
- **Do not build** a timing model for the price of small businesses, a
  buyer-matching site, or anything that tells a third party an asset might be
  for sale.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| An exit planner for a private position that needs an evidenced discount and refuses a guessed one | `backend/crates/libs/qip-financial/src/secondary_exit.rs` | TESTED, simulated | `KEEP` the rule: "a plan carrying a guessed 10% reads as an estimate and is a fiction" [V] |
| Every simulated position carries an exit plan from the day it opens | `backend/crates/libs/qip-financial/src/position_record.rs` | TESTED, simulated | The same rule for a business: the purchase memo states the exit |
| Valuation by several methods with stated ranges | [49](49-Business-Valuation.md) | DOCUMENTED | Reused; not repeated |
| A review of an owned business | — | Absent | |

## 3. Design

### 3.1 The review

```mermaid
flowchart TB
    Y["Once a year, or a trigger of section 3.6"] --> V["Value today: a range from three methods, with its evidence"]
    V --> N["Net to the owner: less fee, less loan, less a tax estimate from the accountant"]
    N --> O["Ten answers scored on twelve measures"]
    O --> H{"Is the best answer better than keeping it as it is?"}
    H -->|"no"| K["Held, with the reasons and the next date"]
    H -->|"yes"| C["Challenge: argue for keeping it"]
    C --> L{"Lender, investors and key contracts allow it?"}
    L -->|"no"| K
    L -->|"yes"| P["Packet for the owner"]
    P --> D["The owner decides; advisers act"]
    D --> R["Proceeds, if any, go through 69"]
```

The default is `Held`. It wins ties, because every other answer costs money
to carry out.

### 3.2 What an owner takes away

Written by `bp4.py deal` from the inputs of
[55](55-Acquisition-Financing.md) and checked by `bp4.py check`. Illustrative
[E]; not a forecast for any business.

<!-- exit:begin -->
The purchase of [55](55-Acquisition-Financing.md), table 1: $420,987 paid, $42,099 of it the buyer's own, 10% interest (illustrative), owner paid $80,000 a year. Sold at the multiple it was bought at, less a 10% fee. Before tax.

| Sold after | Loan still owed | Left to the owner, earnings unchanged | Left to the owner, earnings 20% lower | Cash received while holding, earnings unchanged |
|---|---|---|---|---|
| 1 year | $355,646 | $23,242 | -$52,536 | $15,837 |
| 3 years | $301,607 | $77,281 | $1,503 | $47,510 |
| 5 years | $235,658 | $143,230 | $67,453 | $79,183 |
| 7 years | $155,174 | $223,714 | $147,936 | $110,856 |
| 10 years | $0 | $378,888 | $303,110 | $158,366 |
<!-- exit:end -->

Reading it:

- The first row is the case against flipping. The fee alone is as large as
  the buyer's cash.
- The negative cell is the personal guarantee, in dollars. A sale does not
  end the obligation if the price does not cover it.
- What a sale leaves and what holding pays (the last column) are different
  kinds of return. One needs a buyer. The other arrives month by month.
- Not in the table: the owner's pay for working there, any growth, the price
  of the owner's hours, and tax.

### 3.3 The ten answers

"Continuously assess whether an owned business should be" one of these.
Continuous means the monthly numbers can raise a trigger; the full review is
yearly.

| Answer | It wins when | It needs | Main way it goes wrong |
|---|---|---|---|
| Held | Nothing below beats it after cost and tax | Nothing | Habit. The date of the next review is the control |
| Expanded | Demand is turned away today | An initiative with a baseline ([60](60-Business-Transformation.md), [63](63-Business-Scaling.md)) | Growth that eats working capital |
| Reinvested in | An asset or system is failing, or a repair pays back inside two years | A costed plan from the company's own cash | Spending to avoid a decision |
| Refinanced | A lower rate saves more than the fees, or a balloon is coming | A lender's written terms | A longer guarantee for a lower payment (`F19`) |
| Recapitalized | Coverage stays above every limit after new debt or a new partner | Counsel, a valuation, `EL-04` to `EL-07` | Taking cash out just before a bad year |
| Merged | Two owned or allied businesses share customers or premises | [64](64-Mergers-and-Acquisitions.md) | Integration costs more than it saves |
| Partially sold | A manager or partner should own part of it | Terms for leaving, written first | A minority partner and no exit (`F32`) |
| Fully sold | A buyer pays more than it is worth to this owner | Section 3.5 | Tax, tail obligations and regret |
| Restructured | It is sound and its debts are not | Counsel before the first missed payment | Waiting |
| Closed through appropriate procedures | It loses money, and will | Section 3.7 | Staff and tax paid last instead of first |

### 3.4 The twelve measures

| Measure | Where it comes from | Usual evidence class |
|---|---|---|
| Current enterprise value | Three methods of [49](49-Business-Valuation.md) on verified earnings; the range, never the middle | [E] |
| Future growth potential | Twelve months of measured results, not the plan | [E] |
| Free cash flow | The books: cash after tax, debt service and needed spending | [V] |
| Debt obligations | Balance, rate, maturity, penalty for early payment, guarantee | [V] |
| Market valuations | Published multiples for the size and sector, with their date (`R-13`, `R-14`) | [V] secondary |
| Strategic buyers | A written list of who would gain what, from public sources | [A] |
| Financial buyers | Whether it is large enough to interest one; most of the smallest are not | [A] |
| Management buyouts | Whether a manager wants it, and how they would pay | [V] once asked |
| Transaction expenses | The broker's fee (`R-11`), counsel and accountant (`R-42`) | [V] secondary, [U] |
| Tax consequences | The accountant's estimate. The kind of sale changes it (`R-38`) | Supplied, never computed |
| Alternative uses of capital | The best candidate in [72](72-Enterprise-Capital-Allocation.md) today | [E] |
| Opportunity costs | The hurdle and the owner's hours ([73](73-Opportunity-Cost.md)) | [E] |

### 3.5 If it is to be sold

1. **Decide who may know.** Staff, customers and lenders hear in an order
   that is written down first. A leak is the commonest way to lose value on
   the way out [A].
2. **Run the owner's own diligence questions against the company**
   ([50](50-Financial-Due-Diligence.md) to [54](54-Legal-Due-Diligence.md))
   and fix what they find, a year ahead if possible.
3. **Choose the route**: a broker, an approach to a known buyer by the owner,
   or a sale to a manager. Each is an engagement or a contact, so `L5`.
4. **Compare offers by what is paid in each case**, not by headline. The
   method is [58](58-Transaction-Structuring.md), read from the other side
   of the table.
5. **List what survives closing**: a seller note to collect, a promise about
   past taxes, a period of help, a guarantee the lender must release in
   writing. Each has a date in the obligations calendar.

### 3.6 Triggers between reviews

| Trigger | Source |
|---|---|
| Covenant headroom below its warning level | `EL-11` |
| Three months below plan, or the largest customer leaves | Company indicators; `F22`, `F23` |
| The owner cannot or will not work in it any more | The owner; `F84`, `F85` |
| An unasked offer arrives | The owner's record of it |
| A loan balance falls due within eighteen months | The obligations calendar; `F19` |
| A key licence, lease or supplier will end | The company's register |

### 3.7 Closing a business

The order below is a checklist for counsel's first meeting, not advice [A].
Get counsel first. Take no new customer deposits and no new credit. Keep
wages, payroll taxes and sales tax separate and current. Tell the lender
before a payment is missed. Settle or assign contracts. Sell assets with the
lender's consent. File the final returns. Keep the records for as long as
the accountant says. The purchase memo's failure is written up and kept
([26](26-Institutional-Memory.md)).

### 3.8 Versions

| Version | Exits |
|---|---|
| A | The exit is a page of every purchase memo: how, when, and what is left if it goes badly |
| B | The yearly review of an owned company; triggers from its indicators |
| C | Reviews across several assets on the same date, so that they compete |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.ops.exit-review-completed.v1` | `svc.ops.holdco` | review_id, entity, answer, value_low, value_high, net_low, net_high, next_review_on | `svc.acct.capital`, `svc.ctl.command` |
| `evt.ops.exit-trigger-raised.v1` | `svc.ops.holdco` | entity, trigger, source_ref | `svc.ctl.command`, `svc.risk.enterprise` |

| Path | Purpose | Level | Fields |
|---|---|---|---|
| `POST /v1/ops/exit-reviews` | Run a review | L2 | entity, as_of, tax_estimate_ref; refused without verified books |
| `GET /v1/ops/exit-reviews` | Reviews with their answers | L1 | entity |
| `GET /v1/ops/exit-reviews/{id}/readiness` | What a buyer would ask for and is missing | L1 | item, state, owner |

| Table | Key columns | Owner | Class |
|---|---|---|---|
| `ops.exit_review` | id, entity, as_of, trigger, answer, value_low, value_high, net_low, net_high, decided_at, next_review_on | `svc.ops.holdco` | confidential |
| `ops.exit_option` | review_id, answer, measures, blocked_by, rank | `svc.ops.holdco` | confidential |
| `ops.exit_readiness` | entity, item, state, evidence_ref, checked_at | `svc.ops.holdco` | confidential |

## 5. Brief coverage

| The brief's words | Where it is met |
|---|---|
| Continuously assess whether an owned business should be, in ten ways | Section 3.3 |
| Evaluate the twelve measures | Section 3.4 |
| Generate proposed exit strategies and capital redeployment scenarios. | Section 3.1 produces the first; [69](69-Capital-Recycling.md) the second |
| Maintain appropriate approval requirements for all transactions. | Section 6. Every answer except `Held` ends at the owner |

## 6. Controls and authorization

| Act | Level | Note |
|---|---|---|
| Run a review; keep the readiness list | `L2` | |
| Choose `Held` | `L4`: the owner confirms | A hold is recorded like any decision |
| Any other answer | `L5` | Counsel and the accountant before it is acted on |
| Speak to a buyer, sign an engagement, share a document | `L5` | One recipient, one document, one approval |

An asset under review for sale is marked confidential above its usual class.
The fact of the review is not visible to the company's own staff accounts.

## 7. Cost and value

- **Cost**: a day of the owner's time a year per asset, and the accountant's
  estimate.
- **Value**: the largest gain or loss of the whole programme is decided on
  this page. A purchase that cannot fill it in is not bought.
- **Stop condition**: none is needed. With nothing owned, nothing runs.

## 8. Validation

- `a_purchase_memo_without_an_exit_page_is_refused`
- `a_review_without_a_closed_month_is_refused`
- `net_to_the_owner_never_omits_the_loan_the_fee_or_the_guarantee`
- `a_missing_tax_estimate_is_shown_as_missing_and_not_as_zero`
- `held_carries_reasons_and_a_next_date`
- Mutation: leave the loan balance out of the net; the third test must fail.
- Measure: the range given at each review against the price finally paid.

The table of section 3.2 is checked by `bp4.py check --only dealmodel`.
Nothing else here has been built.

## 9. Risks and open questions

| Risk | Consequence | Mitigation |
|---|---|---|
| The owner is attached to it | A sound offer is refused by feeling | The question "would you buy it today at this price?" is asked in writing |
| The value is flattered by the best month | A sale is planned on a number no buyer pays | Twelve months of closed books; three methods |
| The guarantee outlives the sale | The owner owes money on a business owned by someone else | A written release is a condition of closing |
| Staff learn of it early | Key people leave (`F25`) | Section 3.5, step 1 |

| Q | Question | Who answers | Blocks |
|---|---|---|---|
| Q-295 | How long does the owner want to hold a first purchase, and is running it part of the appeal or a price to pay? | Owner (`OD-05`) | Phase 5 |
