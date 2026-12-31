# 63 — Business Scaling

When an owned company is ready to grow, which lever to pull first, and what
growth costs before it pays. Improving what the company already does is in
[60](60-Business-Transformation.md); buying another company to grow is in
[64](64-Mergers-and-Acquisitions.md) and
[65](65-Roll-Up-Strategies.md); sharing functions across legal entities is
in [67](67-Holding-Company-Management.md).

## 1. Verdict

- **Nothing here is built until one company has stood at or above its plan
  for twelve months.** That is the entry to Phase 20. Class `DEFER`,
  Version B, priority `PX`. Until then this page has one use: it says which
  growth claims in a seller's story to distrust.
- **Growth takes cash before it gives any.** On the median deal, sales up by
  a fifth with customers paying in 45 days tie up 14,829 dollars, which is
  94% of the cash a normal year leaves after pay and debt [E, section 3.3].
- **Three of the seven levers below need two companies.** Shared
  services, operational consolidation and vendor consolidation are ordinary
  cost cutting while there is one company, and belong to
  [60](60-Business-Transformation.md).
- **One lever at a time, as an experiment that can be undone.** A company
  that opens a place, launches a line and hires a manager in one quarter
  learns nothing about any of them.
- **Do not build** a scaling score, a market-entry model or a growth
  forecast. Five yes-or-no tests do the work.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| Operating leverage, cross-selling, vendor consolidation: any measure of an owned company's growth | — | Absent | A search of the code, scripts, portal and infrastructure finds none of these terms [V]; no company is owned |
| The rule that a change is tried with a baseline, a cost cap and an end date | Phases 8 and 19 of [107](107-Implementation-Roadmap.md) | DOCUMENTED | Reused unchanged |
| Exact decimal money and the projected cash position | `backend/crates/libs/qip-financial`; [41](41-Capital-Management.md) | The type is TESTED; the projection is DOCUMENTED | Test 4 below is a query on that projection |

## 3. Design

### 3.1 Five readiness tests

All five pass, or growth waits. Each is read from the company's own books and
calendar, not from an opinion.

| # | Test | Evidence | Fails when |
|---|---|---|---|
| 1 | The plan was met | Twelve monthly closes ([62](62-Portfolio-Company-Operations.md)) | Two quarters in a row under plan stop Phase 18 itself |
| 2 | It runs without the owner | Two consecutive weeks of absence with no missed commitment [A] | The owner is the best salesperson, or the only one with a licence |
| 3 | The next unit earns | Margin on added sales after the cost of serving them, from the last two quarters | The average is good and the latest customers are not |
| 4 | The cash is there | The lowest projected balance stays above its floor with the added working capital in it, and coverage holds with no new revenue at all ([55](55-Acquisition-Financing.md)) | It passes only if the growth arrives |
| 5 | The limit is known | One named constraint with a measure | The lever pulled does not act on it |

### 3.2 From the constraint to a lever

```mermaid
flowchart TB
    R{"Do all five tests pass?"} -->|"no"| FIX["Repair first: document 60"]
    R -->|"yes"| B{"What stops growth today?"}
    B -->|"too few buyers"| D["Customers, products or places"]
    B -->|"capacity or skill"| T["People"]
    B -->|"cost, and two companies are owned"| S["Shared services, consolidation, vendors"]
    D --> X["One lever, as an experiment: baseline, cost cap, end date"]
    T --> X
    S --> X
    X --> M{"Better than the baseline and the hurdle of 73?"}
    M -->|"yes"| K["Keep it, then look for the next constraint"]
    M -->|"no"| U["Undo it and record why"]
    K --> R
    B -->|"none of these"| BUY["Consider buying: documents 64 and 65"]
```

Buying comes last because it cannot be undone. An experiment that fails
costs its cap. A purchase that fails costs up to its guarantee.

### 3.3 What growth costs in cash

The median business of [55](55-Acquisition-Financing.md) at 0.7 times revenue
(`R-13`) implies sales of about 601,410 dollars. If each added dollar of
sales waits for the customer to pay, this much cash is tied up. It is shown
beside the 15,837 dollars a normal year leaves. All [E]; the payment times
are assumptions [A].

| Sales growth | Added sales | Paid in 30 days | Paid in 45 days | Paid in 90 days |
|---|---|---|---|---|
| 10% | 60,141 | 4,943 (31% of a year's surplus) | 7,415 (47%) | 14,829 (94%) |
| 20% | 120,282 | 9,886 (62%) | 14,829 (94%) | 29,659 (187%) |
| 30% | 180,423 | 14,829 (94%) | 22,244 (140%) | 44,488 (281%) |

The table leaves out hiring, stock and equipment, so the true need is
higher. A business paid on the day has none of this problem, which is one
reason payment terms are read in [51](51-Commercial-Due-Diligence.md).

### 3.4 Versions

| Version | What is added |
|---|---|
| A | Nothing is built. This page is read while a seller describes growth to come |
| B | The five tests after each monthly close, and one lever at a time |
| C | The same tests for each company of a group, with shared services at written rates ([67](67-Holding-Company-Management.md)) |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.ops.scaling-readiness-assessed.v1` | `svc.ops.transformation` | company id, tests passed and failed, evidence references, constraint named, lever proposed | `svc.acct.capital`, `svc.ctl.command` |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/ops/companies/{id}/scaling-readiness` | The five tests with their evidence | L1 | period |
| `POST /v1/ops/companies/{id}/scaling-readiness` | Assess again after a monthly close | L2 | constraint, lever; verdict out |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `ops.scaling_review` | id, company_id, period, tests, evidence_refs, constraint_measure, lever, cash_needed, verdict | `svc.ops.transformation` | confidential |

A lever that is tried uses the initiative record of
[60](60-Business-Transformation.md). This document does not keep a second
one.

## 5. Brief coverage

"Develop the ability to identify complementary companies that could create
value through acquisition or merger." The brief lists eleven kinds of value.
Seven are levers a company can pull without buying anything, and are here.
The four that mean buying are in [65](65-Roll-Up-Strategies.md).

| Lever | The cheap test before the commitment | Commonest way it fails [A] | Companies needed |
|---|---|---|---|
| Geographic expansion | Serve the new area from the present site for a quarter | Travel and supervision cost more than the sales | 1 |
| Customer portfolio expansion | Sell the present offer to ten customers of the next kind | The new kind pays later and complains more | 1 |
| Product portfolio expansion | Offer it to present customers before making it | Interest without orders | 1 |
| Talent acquisition | Hire one person for the named constraint | A manager is hired to fix a process | 1 |
| Shared services | Run one function for both companies for two closes | The smaller company waits in the larger one's queue | 2; an organization for it waits for three ([67](67-Holding-Company-Management.md)) |
| Operational consolidation | Move one task, not one department | The people who knew the exceptions leave | 2 |
| Vendor consolidation | Quote the joint volume before promising it | The better price needs a volume neither has | 2 |

## 6. Controls and authorization

| Act | Level | Note |
|---|---|---|
| Assess readiness; propose one lever | L2 | From the company's books, read only |
| Start a lever inside the company's approved budget | L4 | With a baseline, a cost cap and a way back |
| Sign a lease, hire or dismiss a person, take on debt, commit to a volume | L5 | The owner or the company's manager, never the platform |

Money for growth comes from the company or from Portfolio development
capital ([72](72-Enterprise-Capital-Allocation.md)), never from Protected
reserves. If a monthly close is missing, test 1 has no evidence and fails.

## 7. Cost and value

Close to nothing to run: five queries after a monthly close. The value is a
"not yet" that arrives before the lease is signed. **Stop condition**: when
the owned company falls below its plan, every scaling lever stops and
[60](60-Business-Transformation.md) takes over
([107](107-Implementation-Roadmap.md), Phase 20). A lever that has not beaten
its baseline by its end date is undone, not extended.

## 8. Validation

- To write; none exists or has run:
  `a_company_with_a_missing_close_is_never_ready`,
  `coverage_is_tested_with_no_new_revenue`,
  `the_cash_need_includes_added_working_capital`,
  `a_second_lever_cannot_start_while_one_is_open`,
  `a_two_company_lever_is_refused_for_one_company`.
- Mutation: credit the expected sales in test 4, and the second must fail.
- Measure: levers kept against levers tried, and cash used against the
  estimate of section 3.3.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| Growth hides a falling margin | More work for less money | Test 3 reads the latest customers, not the average |
| The owner's time runs out (`F85`) | The first business slips while the second effort starts | Test 2, and one lever at a time |
| Growth is paid for by paying suppliers late | A cash crisis that looks like success | The projected low point, not today's balance |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-275 | How much of a good year's surplus will the owner leave in the company to grow it, rather than take it out or repay debt early? | Owner | Phase 20 |
| Q-276 | How long an absence, and which commitments kept meanwhile, would convince the owner that the business runs without the owner? | Owner | Phase 18 |
