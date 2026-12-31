# 60 — Business Transformation

How a business would be improved after it is bought, and why none of that may
justify buying it. Facts come from [50](50-Financial-Due-Diligence.md) to
[54](54-Legal-Due-Diligence.md), the first hundred days are in
[61](61-Post-Acquisition-Planning.md), growth in [63](63-Business-Scaling.md).

## 1. Verdict

- **An improvement plan exists before a purchase is recommended, and it is
  worth nothing in the price.** A deal that needs the plan is declined. Class
  `ADD`: writing the plan is `P1` in Phase 6, running it is `PX` in Phase 19.
- **Time saved is not money saved.** A saving is real when a named cost line
  stops. In a firm of five, ten hours a week is 5% of the hours [E] and none
  of the cash until somebody is paid for fewer.
- **The wall between plan and price must be structural, not a promise.** The
  valuation service gets no way to name, read or receive an initiative (3.1).
- **Begin with money already earned**: work never billed, invoices never
  chased, prices never raised. Automation waits until a process works by hand.
- **Do not build**: a synergy model, an automation score, a library of best
  practice, or an agent that changes a company's systems.

## 2. What exists today

"Synergy", "cross-sell", "upsell", "improvement plan", "value creation",
"payback" and "workflow automation" match no file in the whole repository
outside this folder [V]. `TESTED` means a test exists; none was run here.

| Thing | Path | State | Use here |
|---|---|---|---|
| A baseline recorded once and never refreshed | `PilotBaseline` in `backend/crates/services/qip-lifecycle/src/demotion.rs` | IMPLEMENTED, TESTED | For strategies. Its reason is copied: "a baseline that follows the strategy down is not a baseline" |
| Estimates that state how far they identify a cause | `backend/crates/services/qip-agency/src/estimate.rs` | IMPLEMENTED, TESTED | The measured result, under the rules of [09](09-Causal-Intelligence.md) |
| "no invented cost saving" | Blueprint v13.0 source text | DOCUMENTED | The rule, already written |
| Improvement plan, initiative register, measured result | — | Absent | No company is owned |

## 3. Design

### 3.1 From findings to a plan, with a wall

```mermaid
flowchart TB
    subgraph ACQ["Crate qip-private-markets"]
        DIL["Findings, process records, customer figures"]
        VAL["svc.acq.valuation: the governing price"]
        MEMO["svc.acq.pipeline: the memo"]
    end
    subgraph ENT["Crate qip-enterprise"]
        PLAN["svc.ops.transformation: improvement plan"]
        INIT["Initiatives: baseline, cost, range, way back"]
    end
    DIL -->|"verified facts"| VAL
    DIL -->|"the same facts, read only"| PLAN
    PLAN --> INIT
    PLAN -->|"an event: a plan exists, no amounts"| MEMO
    VAL -->|"price"| MEMO
    INIT -.->|"forbidden: no dependency, no grant, no amount"| VAL
    MEMO -->|"the price, first"| OWN["The owner"]
    PLAN -->|"its total, on its own page"| OWN
```

The first crate exists and the second does not. The wall has three parts.
**Code**: `qip-private-markets` may not depend on `qip-enterprise`, so no valuation function can name an
initiative. **Data**: the database role of `svc.acq.valuation` has no grant on
the `ops` schema. **Messages**: the event that says a plan exists carries
counts, never an amount. The upside scenario of [49](49-Business-Valuation.md)
is thus computed without initiatives. The owner sees both; nothing adds them.

### 3.2 Achievable saving or speculative synergy

An initiative is **achievable** only when all five hold. The rest is
**speculative** and stays out of the plan's total. In the price, neither counts.

| Condition | What it excludes |
|---|---|
| The cost or the lost sale is measured in twelve months of the company's own records | Percentages borrowed from articles |
| The line that ends, or the customer who has already ordered, is named | Hours saved that nobody stops paying for |
| Someone has quoted the work in writing | "A small project" |
| It needs neither a change of habit by customers nor a second company | Most of what is called synergy; between two companies it has its own ledger ([64](64-Mergers-and-Acquisitions.md)) |
| It can be undone, or its worst case is under a stated cap | Bets on the business |

**What passes is still discounted in the plan**, until the platform has its own
record. The first review's values to start from [A]: 90% of a saving already
signed, 60% of a cost cut inside the company's control, 50% of a price rise,
and 20% of new sales. The evidence behind them is second-hand
([its row S8](../blueprint-v4/112-Research-References.md)). The price still
counts none of it.

### 3.3 Which levers first

The example of [55](55-Acquisition-Financing.md) leaves 15,837 dollars a year
on implied revenue of 601,410 ([51](51-Commercial-Due-Diligence.md)). An
initiative that costs 30,000 dollars takes nearly two years of it [E].

| Turn | Levers | Why in this turn, on the example [E] |
|---|---|---|
| 1. Money already earned | Billing, collections | Being paid ten days sooner frees 16,477 dollars, once and not each year |
| 2. Price | One rise, on new quotes first | 1% with nobody leaving is 6,014 a year. A 5% rise breaks even if 9% of volume leaves, when half of revenue is profit before fixed costs [A] |
| 3. What is bought | Purchasing, vendors, subscriptions | The next invoice proves it |
| 4. How work is done | Process, then software, then automation | It changes daily work, so it breaks things (`F29`) |
| 5. Growth | Products, places, partners | It takes cash first: the five tests of [63](63-Business-Scaling.md) |

### 3.4 Can operations be automated?

| Kind of process ([52](52-Operational-Due-Diligence.md)) | What does it well [A] | Condition |
|---|---|---|
| The same steps on typed data | A rule or ordinary software | Exceptions have been counted for a month |
| Reading a document into fields | A model, then a check that is not a model | Totals, dates or a lookup can prove the result |
| Drafting a reply or a quote | A model drafts, a person sends | Few enough for a person to read them all |
| Promises, exceptions on price, safety, anything about staff | A person | Always |

### 3.5 Running an initiative

Version A stops at the plan. Version B runs initiatives one at a time, from
Phase 19 and after six months of clean reporting: **proposed, costed, approved,
trial, measured, kept or undone**. Before a trial the baseline is frozen and the
way back written. The new way first runs beside the old, and someone other than
the proposer measures it. No result by the end date means undone.

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.ops.improvement-plan-issued.v1` | `svc.ops.transformation` | subject, plan id, counts by class, none found, digest; no amount | `svc.acq.pipeline`, `svc.risk.challenge` |
| `evt.ops.initiative-stage-changed.v1` | `svc.ops.transformation` | initiative id, from, to, reason, approval id | `svc.ops.company`, `svc.ctl.command` |
| `evt.ops.initiative-verified.v1` | `svc.ops.transformation` | initiative id, measure, baseline, observed, cost, measured by, kept or undone | `svc.acct.capital`, `svc.know.memory` |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `POST /v1/ops/improvement-plans` | Draft a plan for a deal or an owned company | L2 | subject; plan id out |
| `GET /v1/ops/initiatives` | The register | L1 | subject, stage and class filters |
| `POST /v1/ops/initiatives/{id}/stage` | Move an initiative | L2 to cost; L4 to start a trial; L5 where the act is protected | stage, approval id |
| `POST /v1/ops/initiatives/{id}/results` | Record a measured result | L3; refused from the proposer | measure, value, period, source |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `ops.improvement_plan` | id, subject_kind, subject_ref, version, diligence_digest, none_found, issued_at | `svc.ops.transformation` | confidential |
| `ops.initiative` | id, plan_id, lever, improves, class, baseline_ref, the ten quantities of section 5, way_back, stage | `svc.ops.transformation` | confidential |
| `ops.initiative_result` | initiative_id, measure, baseline, observed, period, source_ref, measured_by, verdict | `svc.ops.transformation` | confidential |

## 5. Brief coverage

| Directive | Decision |
|---|---|
| "For every potential acquisition develop a business improvement plan before recommending purchase." | A memo cannot say "pursue" without a plan on file. The plan may say "none found" |
| "Distinguish achievable savings from speculative synergy." | The five conditions of 3.2; two lists, one total |
| "Do not require unproven improvements to justify the base acquisition valuation." | The wall of 3.1. If the price needs the plan, the answer is decline |

| Evaluate opportunities to improve | Baseline from | First thing worth testing |
|---|---|---|
| Revenue | Revenue by customer by month | Asking the customers who stopped why they did |
| Gross margin | Supplier invoices against sales | Quoted price against the true cost of ten jobs |
| EBITDA | Verified earnings ([49](49-Business-Valuation.md)) | Nothing. It is the result of the others, and a plan that targets it names no act |
| Free cash flow | Monthly bank figures | Deposits and payment terms on new work |
| Customer acquisition | New customers by source | Recording the source, for a quarter |
| Customer retention | Retention by year of first sale | One call to each customer who did not reorder |
| Customer satisfaction | Refunds, repeat visits, complaints | Counting them |
| Pricing | The date and size of the last rise | One rise, on new quotes only |
| Product quality | Returns and rework | The single commonest fault |
| Service delivery | Promised against actual dates | The step where work waits longest |
| Operating efficiency | Hours per job from the process records | Removing a step before automating it |
| Working capital | Aged balances | Invoicing on the day the work ends |
| Technology architecture | The system list of [53](53-Technology-Due-Diligence.md) | Nothing, until a process needs it |
| Infrastructure | Age and failures of equipment | Whatever stopped work most often last year |
| Employee productivity | Output per paid hour by role, never by person | Removing waiting, not people |
| Automation | The process records | Section 3.4 |
| Market positioning | Why customers say they chose it | Saying that on the site and the quotes |
| Competitive advantage | Lost quotes, with the reason | Naming one, if there is one |

| Identify potential improvements through | What it changes | Achievable when | Turn (3.3) |
|---|---|---|---|
| Artificial intelligence | Reading and drafting time | A paid hour or an outside invoice ends | 4 |
| Workflow automation | Handling time, errors | The same | 4 |
| Software modernization | Failures, licence cost | The old licence is cancelled | 4 |
| Cloud optimization | A monthly bill | The next bill is lower | 3 |
| Process redesign | Waiting, rework | More output from the same hours, already sold | 4 |
| Vendor consolidation | Unit price inside one company | A written quote for the joined volume | 3 |
| Improved purchasing | Unit price, waste | A quote for the same goods | 3 |
| Improved billing | Work done and never billed | Unbilled work is found in the records | 1 |
| Collections improvement | When cash arrives | Aged receivables fall. Counted once | 1 |
| Better forecasting | Stock, overtime | Last year is predicted better than by habit | 4 |
| Customer segmentation | Whom to call, what to charge | It changes a price or a visit | 2 |
| Cross-selling | Sales per customer | Present customers ordered it in a trial | 5 |
| Upselling | Sales per order | The same | 5 |
| New product creation | New revenue | Orders exist before it is made | 5 |
| Subscription revenue | How far ahead income is known | Present customers sign a written plan | 5 |
| Geographic expansion | New revenue | The tests of [63](63-Business-Scaling.md) pass | 5 |
| Strategic partnerships | Access to buyers | A signed agreement and a first order | 5 |
| Additional acquisitions | Everything at once | Never here: a new deal ([64](64-Mergers-and-Acquisitions.md)) | — |

| For each initiative calculate | How it is found | If it is missing |
|---|---|---|
| Implementation expense | Written quotes, plus hours at what they cost | Speculative |
| Time to implement | From approval to the first measured month | Speculative |
| Expected financial benefit | A range: the line that ends, or margin on sales already ordered. One-off cash is kept apart | Counted at zero |
| Confidence level | Measured here, measured elsewhere, quoted, or guessed | A guess counts as zero |
| Execution risk | What must go right, and what breaks if it does not | Not approved |
| Required personnel | Roles and weekly hours, the owner's first (`Q-244`) | Not approved |
| Operational dependencies | Processes and systems it touches | Not approved |
| Potential customer impact | What a customer would notice, and how many | Not approved |
| Regulatory implications | Licences, notices, data and employment duties | Counsel is asked |
| Expected payback period | Expense over the monthly benefit, at the low end of the range | Not ranked |

## 6. Controls and authorization

| Act | Level |
|---|---|
| Draft a plan; cost an initiative | L2 |
| Start a reversible trial inside the company's approved budget | L4 |
| Change pay, a role, a contract or a customer's price; write to a company system | L5: the owner. The change is made by the company's own people or software |
| Record a result; stop an initiative | A principal who did not propose it; anyone, at once |

Money comes from the company or from Portfolio development capital
([72](72-Enterprise-Capital-Allocation.md)). At even odds, a payoff after one
year must be 2.09 times the cost ([73](73-Opportunity-Cost.md)).

## 7. Cost and value

The plan costs an hour or two over records diligence already made [A], and it
drops an idea that cannot name the line it ends before anyone pays for it.
**Stop**: decline a deal that passes only with the plan; pause after two
initiatives in a row that harm a company measure; close the register after a
year of trials without one measured gain.

## 8. Validation

- `the_valuation_service_cannot_read_the_initiative_table`: crate graph, grants
  and event fields. Adding a dependency, a grant or an amount must turn it red.
- `a_memo_cannot_recommend_pursuit_without_an_improvement_plan_on_file`,
  `an_initiative_missing_one_of_the_five_conditions_is_counted_at_zero`,
  `the_measurer_of_an_initiative_is_not_its_proposer`,
  `a_baseline_cannot_change_after_a_trial_has_started`.
- Measure: benefit observed over benefit promised, per initiative.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| The plan becomes the sales pitch for a deal | Overpayment (`F15`) | The wall; the price is shown first |
| Change breaks a working business (`F24`, `F29`) | Lost customers | Nothing before Phase 19; one trial; a way back |
| Savings on paper never reach the bank | The covenant is met only in the plan | A result is read from the company's ledger |
| The owner has no hours left (`F85`) | Everything half done | A weekly cap; the plan waits |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-244 | How many of the owner's hours a week may improvement work take in the first year? | Owner | Phase 19 |
| Q-245 | Who measures a result when the owner is both the proposer and the operator? | Owner, with the company's accountant | Phase 19 |
| Q-246 | Which results from comparable small businesses, if any, may set a range before anything is tried here? | Research, with a source per range | Phase 19 |
