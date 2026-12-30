# 61 — Post-Acquisition Planning

What is done before closing, on the day itself, and in the first hundred days,
twelve months and five years, kept as tracked state. The seller's promises are
in [58](58-Transaction-Structuring.md), improvement in
[60](60-Business-Transformation.md), routine operation in
[62](62-Portfolio-Company-Operations.md).

## 1. Verdict

- **In the first hundred days the job is to lose nothing.** Payroll, the bank,
  customers and suppliers come before any improvement. The improvements the
  brief places at day 60 and day 100 are cut to repairs. The rest waits for
  six months of clean reporting (Phase 19).
- **The plan is state, not a document.** Each item has an owner, a date, a
  state and the evidence that will prove it. Class `ADD`: a draft goes with
  every recommendation (`P1`, Phase 6); tracking begins when a purchase closes
  (`PX`, Phase 18).
- **A first-time owner has about five hours a week for it** [E, section 3.3].
  A plan that needs more hours than its people have is refused.
- **Five gates, computed from evidence.** Nobody can mark one green, and a red
  one stops every new initiative.
- **Do not build**: an integration project tool, a plan written by a model, or
  any day-one dashboard longer than a page.

## 2. What exists today

"Operating plan", "integration plan", "transition plan" and "cash forecast"
match no file in the whole repository outside this folder [V]. `TESTED` means
a test exists; none was run here.

| Thing | Path | State | Use here |
|---|---|---|---|
| A gate that one failed check fails, and that recomputes instead of trusting | `backend/crates/services/qip-lifecycle/src/gates.rs` | IMPLEMENTED, TESTED | For strategies. The gates below follow the same two rules |
| Written procedures: what it means, first actions, who is told | `docs/ops/runbooks/` | DOCUMENTED | The shape of the day-one checklist |
| Plan, checklist or cash forecast for a company | — | Absent | No company is owned |

## 3. Design

### 3.1 From diligence to a tracked plan

```mermaid
flowchart TB
    F50["50: findings to repair after closing"] --> GEN["Fixed template plus this deal's facts"]
    F52["52: processes only the seller knows"] --> GEN
    F53["53: accounts and whose name they are in"] --> GEN
    F54["54: consents, notices, licences"] --> GEN
    F58["58: what the seller promised"] --> GEN
    GEN --> DR["Draft, filed with the memo"]
    DR -->|"a purchase closes"| LIVE["Tracked items"]
    LIVE --> G{"On the gate date: is every required item proven?"}
    G -->|"yes"| NXT["Next gate"]
    G -->|"no"| RED["Red: no initiative starts"]
    RED -->|"proven late, or waived by the owner in writing"| NXT
```

The template is rules, not a model: about forty items [A], plus one for each
open minor finding, each consent and each process only the seller knows. An
item is never deleted, only marked not applicable with a reason. A model may
word an item. It cannot add a date, an owner or a fact. An item that names no
evidence is refused.

### 3.2 Five gates

| Gate | Green only when | While it is red |
|---|---|---|
| Ready to close | Payroll, bank accounts, insurance, licences and card payments work in the buyer's name; a deputy is named (`Q-49`); the reserve of [55](55-Acquisition-Financing.md) is in the bank | Do not sign. A later closing costs less than a missed payday [A] |
| Day 1 | Access has moved and old access has ended; a call, an order and a payment were tried | Nothing else begins |
| Day 30 | The first payday was met; every bank entry since closing is explained; the ten largest customers were spoken to | No improvement work; the owner draws the agreed pay and no more |
| Day 100 | Three monthly closes; sales within a tenth of last year [A]; covenant headroom above the warning of `EL-11`; each process only the seller knew has been done by somebody else | The register of [60](60-Business-Transformation.md) stays shut |
| Month 12 | Twelve closes at or above plan | [63](63-Business-Scaling.md) stays shut; two quarters under plan stop Phase 18 |

The first gate is the one beginners miss. The default of 58 is to buy assets,
so on its first morning the buyer is a **new company**: never registered for
payroll, with no supplier credit, no card processing and no insurance in force.
Each can take weeks [A] (`Q-248`), and none can be hurried on the day.

The day-100 gate also says something about price. The example of 55 covers its
debt 1.26 times before the programme's own fee and 1.23 with it. If the loan's
covenant is 1.25 [A], the first is 1% of headroom and the second is a breach
on the first morning; `EL-11` warns at 15%. Even in the first case the deal
would be red from its first month, and stay red until earnings rose by 10,450
dollars a year, or 6.7% [E]. No plan repairs a price with no room in it.

### 3.3 What a first-time owner can really do in a hundred days

A hundred days are 14.3 weeks, or 714 hours at 50 a week. If the seller's own
job takes 45 hours a week [A], it uses 643 of them. What remains is 71 hours,
five a week [E], for the numbers, the lender, the accountant, and learning.

| Can | Cannot |
|---|---|
| Meet the customers that matter, with the seller beside them | Replace years of the seller's goodwill |
| Meet about seven paydays, if staff are paid every two weeks [E] | Redesign roles or pay |
| Close three months and compare each with last year | Know whether the business is growing |
| Do each "seller only" process twice, and write it down | Automate it |
| Repair one thing that was already broken | Deliver a transformation |
| Forecast cash for thirteen weeks and see how wrong it was | Forecast a year |

The help has an end date. With a programme loan the seller may advise under
contract for 24 months at most and may not stay on the payroll (`R-61`). A plan
that needs the seller in month 25 is a plan without an owner.

### 3.4 Versions

| Version | What it does |
|---|---|
| A | Writes the draft. Its main use is before signing: it shows what must be ready, and what the buyer will have no time for |
| B | Tracks one company through the five gates; feeds the red state to [42](42-Financial-Risk.md) |
| C | Rewrites the template from what was late or missing in earlier plans |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.ops.plan-issued.v1` | `svc.ops.company` | plan id, deal, version, item count, hours needed, hours available | `svc.acq.pipeline`, `svc.ctl.command` |
| `evt.ops.plan-item-changed.v1` | `svc.ops.company` | item id, from, to, evidence reference, recorded by | `svc.ctl.command` |
| `evt.ops.plan-gate-evaluated.v1` | `svc.ops.company` | plan id, gate, green, red or waived, items missing | `svc.risk.enterprise`, `svc.ops.transformation`, `svc.ctl.command` |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `POST /v1/ops/plans` | Generate a draft from a deal's findings | L2 | deal, closing date, hours available; plan id and refusals out |
| `GET /v1/ops/plans/{id}` | The plan, its gates and what is late | L1 | — |
| `POST /v1/ops/plans/{id}/items/{item_id}` | Record a state with its evidence | L2; L5 attestation where the item is a protected act | state, evidence reference |
| `POST /v1/ops/plans/{id}/gates/{gate}/waiver` | Waive a red gate | L5: the owner | reason |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `ops.operating_plan` | id, deal_id, company_ref, version, diligence_digest, closing_on, hours_available, issued_at | `svc.ops.company` | confidential |
| `ops.plan_item` | id, plan_id, horizon, action, owner_role, due_on, hours, evidence_kind, evidence_ref, required_for_gate, state | `svc.ops.company` | confidential |
| `ops.plan_gate` | plan_id, gate, due_on, verdict, missing_items, waived_reason, evaluated_at | `svc.ops.company` | confidential |

## 5. Brief coverage

"Automatically generate a detailed operating plan for every recommended
acquisition." Section 3.1 does so. The seven horizons follow; dates run from
closing.

| Horizon | Item | What is done | Evidence |
|---|---|---|---|
| PRE-CLOSING | Integration planning | With one company nothing is integrated: a list of what changes hands | The draft, filed with the memo |
| | Leadership assessment | Who decides what today, by role ([52](52-Operational-Due-Diligence.md)) | Who acts if the owner is ill |
| | Financial validation | Verified earnings brought up to the latest month | Statements to the month before closing |
| | Customer retention planning | Who introduces the buyer to each large customer, and when | A dated call list |
| | Business continuity planning | What would stop the company for a day | A fallback for each, tried once |
| | Technology transition planning | The account list of [53](53-Technology-Due-Diligence.md), each with its new holder | All can move on one day |
| | Regulatory readiness | Licences, consents and notices of [54](54-Legal-Due-Diligence.md), with the time each takes | Written confirmations |
| DAY 1 | Authorized access transition | Accounts move to the company; the seller keeps only what the terms allow | Signed list. The platform holds no password |
| | Operating continuity | Staff hear in person what stays the same; open jobs, keys, stock and insurance are handed over | The list, signed by both |
| | Banking and financial controls | The bookkeeper prepares and the owner releases; new payee details are checked by a call (`F80`); no personal spending (`F82`) | The bank's signatory record |
| | Payroll continuity | The first payday has a date, an amount and cash behind it | The provider's confirmation |
| | Customer service continuity | Same number, same people, same hours | A test call, a test order |
| | Vendor continuity | Each supplier knows who pays, and when | Terms in writing |
| | Security governance | Shared passwords changed; second factor on mail, domain and bank | The access list, dated |
| FIRST 30 DAYS | Validate baseline financial performance | The first close against the verified earnings | A gap over a tenth [A] goes to counsel while money is held back |
| | Establish operating dashboards | One page a week ([62](62-Portfolio-Company-Operations.md)) | Four issues, on time |
| | Identify immediate risks | The customer, person, supplier, licence or bill that could stop the company | Each with an owner and a date |
| | Document critical processes | Those only the seller knows, first | Someone else did it once |
| | Assess management effectiveness | The owner watches who decides well. No score, no change of role | The owner's own notes, never in the platform |
| | Prioritize improvement opportunities | The plan of 60 is ranked again | A new version; nothing starts |
| FIRST 60 DAYS | Implement approved low-risk improvements | At most one, on something already broken | Its way back, written first |
| | Consolidate reporting | Bank, books and job system agree on sales | A second close, no unexplained difference |
| | Establish performance metrics | The measures of [98](98-Performance-Metrics.md), section 5.5 | Baselines frozen |
| | Improve operational workflows | Only the step where work stops today | It has not stopped for a month |
| | Address service delivery weaknesses | The commonest complaint | Counted, and fewer |
| FIRST 100 DAYS | Execute approved transformation initiatives | **Not in this period**: Phase 19 needs six months of clean reporting | A start date after month six |
| | Introduce appropriate automation | Exceptions are counted; nothing is automated | A month of counts |
| | Implement revenue improvement strategies | Money already earned: unbilled work, late invoices | Aged receivables fall |
| | Improve financial forecasting | Thirteen weeks of cash, checked weekly | The size of the miss, falling |
| | Establish scalable operating processes | A written process, followed by someone who did not write it | Done without help |
| FIRST 12 MONTHS | Optimize operating margins | Price, then purchasing, from month seven | Margin in the closes |
| | Introduce new products | Only against orders in hand | The orders |
| | Improve customer retention | Everyone who stopped buying is called | Reorders against last year |
| | Evaluate geographic expansion | Evaluated at month twelve, not before | The five tests of 63 |
| | Assess additional acquisitions | Sourcing is paused until those tests pass | [65](65-Roll-Up-Strategies.md) |
| | Improve cash flow | Deposits, terms, stock | The lowest balance of each quarter |
| | Evaluate refinancing opportunities | When written terms save more than their fees | [68](68-Exit-Strategies.md), section 3.3 |
| THREE-TO-FIVE YEAR PLAN | Organic growth | One constraint at a time | [63](63-Business-Scaling.md) |
| | Strategic acquisitions | Each one judged with synergies at zero | [64](64-Mergers-and-Acquisitions.md) |
| | Market expansion; Product development | A small trial before a lease or a hire | [63](63-Business-Scaling.md) |
| | Operational maturity | The owner can be away for two weeks | Test 2 of 63 |
| | Capital allocation | Spare cash competes with every other use | [72](72-Enterprise-Capital-Allocation.md) |
| | Debt reduction | In the example, 378,888 dollars falls to 301,607 after three years and 235,658 after five [E] | [68](68-Exit-Strategies.md), section 3.2 |
| | Potential exit strategies | One review a year | [68](68-Exit-Strategies.md) |

## 6. Controls and authorization

| Act | Level |
|---|---|
| Draft a plan; mark an item late; turn a gate red | L2; the last two happen without anyone asking |
| Record an item as done | The person who did it, with evidence |
| Waive a gate | L5: the owner, with a reason. It then reads "waived", never "green" |
| Open an account, name a signatory, sign, hire, release payroll | L5: the owner, outside the platform |
| Speak to staff, customers or suppliers | A person. The platform drafts, and sends nothing |

## 7. Cost and value

A draft takes the owner an hour or two to read and correct [A]. Its value comes
before signing: it names what takes weeks. **Stop conditions**: if the hours do
not fit, do not close until they do. If the first close shows earnings more
than a tenth under the verified figure [A], spend only on continuity and see
counsel and the lender that week. If the owner ignores the first two drafts,
keep a one-page checklist and drop the generator.

## 8. Validation

- `a_gate_is_red_on_its_date_unless_every_required_item_has_evidence`;
  mutation: remove one piece of day-one evidence, and it must turn red.
- `a_plan_that_needs_more_hours_than_its_people_have_is_refused`,
  `every_open_minor_finding_becomes_a_plan_item`,
  `no_initiative_starts_while_a_gate_is_red`.
- Rehearsal: before the first letter of intent, somebody who has run such a
  business reads the draft and says what is missing.
- Measure: items late at each gate; sales, customers and staff kept at day 100.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| Eagerness to improve breaks what worked (`F24`) | Lost customers | No initiative before month six |
| The seller leaves early (`F26`) | Knowledge is gone | "Seller only" processes first; price held back |
| Key people leave (`F25`) | Work stops | Named before closing; terms through counsel |
| The owner is ill (`F84`) | Nobody can release payroll | The deputy of `Q-49` |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-247 | How many hours a week will the owner give the company in the first hundred days, and which work stops to make room? | Owner | Phase 17 |
| Q-248 | How long do payroll registration, licences, card processing, insurance and supplier credit take for a new owner where the business is? | Accountant, counsel, providers | Phase 17 |
| Q-249 | How far below last year is still ordinary variation for a small firm over three months? | Research, from the target's own monthly history | Phase 18 |
