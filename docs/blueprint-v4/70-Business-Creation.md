# 70 — Business Creation

When starting a business beats buying one, how an idea becomes a case, and
when it is dropped. The first income routes and their experiments are in
[71](71-Revenue-Generation.md); every use of capital is ranked in
[72](72-Enterprise-Capital-Allocation.md).

## 1. Verdict

- **Building is the row every purchase must beat, and buying is the row every
  build must beat.** One comparison serves both: cost, time and odds of
  reaching the same cash flow. Class `ADD`, priority `P1` as a screen on
  purchases, `P2` as an engine.
- **Building a small product is a way to a first dollar, not a substitute
  for a business.** Among founders who publish their revenue, fewer than
  half report any, and the median of those earns 145 dollars a month
  (`R-36`). The median small business produces 12,993 dollars a month [E].
- **Thirteen outputs for every idea is how the idea factory becomes the
  product.** They are made in order of cost, and the case stops at the first
  one that fails. Financial projections come last, because before anyone has
  paid they are fiction.
- **Of the brief's fourteen kinds, two are worth a test now**, one of them
  sold as a service. Eight wait for a named condition and four are declined
  for Version A.
- **The code is not something to sell.** The repository is public and its
  manifest declares a permissive licence (`OD-10`). What can be sold is
  operation, current data, results and somebody answering.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| Demand before product: nothing is built for more than two days until an outsider wants it | Blueprint v14.0 section 46.4 | DOCUMENTED | `KEEP`, unchanged. The best rule in v14.0 |
| Test, double, kill, with the reason a way died | Blueprint v14.0 section 47.3 | DOCUMENTED | `KEEP`; the record is in [71](71-Revenue-Generation.md) |
| Five generators of new ways to earn | Blueprint v14.0 section 47.4 | DOCUMENTED | `IMPROVE`: two in Version A, section 3.1 |
| Layers of a business, B1 to B11 | Blueprint v14.0 section 69 | DOCUMENTED | `DEFER` past B5 until something sells |
| A simulated commerce plane for physical goods | `backend/crates/libs/qip-financial/src/commerce.rs` | TESTED, simulated | "Paper only, structurally" [V]. `DEFER`; physical resale needs stock and space |
| A correction for the number of strategies tried | `deflated_sharpe` in `backend/crates/libs/qip-numerics/src/validation.rs` | TESTED | The core of one product idea |
| A customer, a price, a venture record | — | Absent | |

## 3. Design

### 3.1 From an idea to a verdict

```mermaid
flowchart TB
    G1["Sell the tools: something built for our own use"] --> P["Problem card: who has it, what they pay today"]
    G2["Repeated pain seen while screening businesses"] --> P
    G3["An idea from the owner"] --> P
    P --> D0{"Ten people who already pay to solve it?"}
    D0 -->|"no"| X["Rejected, with the reason it died"]
    D0 -->|"yes"| C["Comparison: build, buy, partner, invest, license"]
    C --> D1{"Is building the best row?"}
    D1 -->|"no"| O["Sent to the engine for that row"]
    D1 -->|"yes"| T["A capped test of demand"]
    T --> D2{"Did the number set beforehand arrive?"}
    D2 -->|"no"| X
    D2 -->|"yes"| B["Two-day prototype, then a priced offer"]
    B --> V["Venture with its own book, budget and kill rule"]
    X -->|"the cause of death changes"| P
```

Two generators run in Version A. *Sell the tools* costs nothing extra,
because the tool exists already. *Repeated pain* is a by-product of sourcing:
a problem seen in twenty businesses on offer is evidence, and nobody else is
reading those twenty. The other generators of v14.0 wait until one venture
pays.

### 3.2 The six answers

| Answer | What it means for this owner | It wins when | First cost | Who decides |
|---|---|---|---|---|
| `BUILD` | Make the product or service and sell it | The need is narrow, the tool half exists, and the sum wanted is small | A test cap set in [71](71-Revenue-Generation.md) | The owner approves the cap |
| `BUY` | Acquire a business that already has the cash flow | The sum wanted is a living, not a bill | Search and diligence, then the injection ([55](55-Acquisition-Financing.md)) | The owner, at every step |
| `PARTNER` | Someone else has the customers; the platform supplies the work | The hard part is reach and a partner has it | A written agreement and counsel's reading | The owner signs |
| `INVEST` | Put money into someone else's version | The owner can lose all of it and the terms are readable | The stake, from Long-term investment capital | The owner; [66](66-Private-Equity-Fund-Investing.md) for funds |
| `LICENSE` | Pay for the right to use, or sell the right to use | The part exists and rebuilding it earns nothing | A licence record ([16](16-Data-Procurement.md)) | The owner |
| `REJECT` | Do none of these | The default. Every row above must beat holding bills | Nothing | Automatic; the reason is kept |

`BUILD` against `BUY` is one arithmetic: dollars at risk, months to the first
dollar, the odds of getting there, owner-hours a week, and the cash flow if it
works. Each is given with its evidence class, and a missing odds figure is
shown as unknown and never as a middle value.

### 3.3 What the odds say

Written by `bp4.py deal` from `tools/deal-inputs.json` and checked by
`bp4.py check`. Founders chose to publish these numbers, so the sample is
better than the field and every bound here is generous.

<!-- ventures:begin -->
| Measure | Value | Basis |
|---|---|---|
| Products that reported any recurring revenue | 43.5% | 3,787 of 8,699 (`R-36`) |
| Median among those | $145 a month | `R-36` |
| Revenue that covers the $250 platform budget | $357 a month | at a 70.0% margin ([93](93-FinOps.md)) |
| Share of all products that reach it | below 21.8% | fewer than half of those with revenue, because their median is lower |
| Chance that at least one of 3 tries reaches it | below 52.1% | independent tries at that rate |
| Revenue that equals the cash flow of the median small business | $18,562 a month | $155,921 a year (`R-13`), same margin |
| Share of products at $100,000 a year or more | 2.4% | `R-36`; that is 44.9% of the row above |
<!-- ventures:end -->

Reading it:

- Three tries at a small product are a sensible use of a few hundred dollars
  and roughly a coin toss at paying the platform's own bill. They are not a
  plan for an income.
- The two routes answer different questions. A first sale teaches the owner
  to sell and costs little. A purchase starts with customers, and puts
  42,099 dollars and a personal guarantee at risk
  ([55](55-Acquisition-Financing.md)).
- So the order is build small first, then buy: the sales experience is worth
  more to a first-time buyer than the revenue.

### 3.4 The fourteen kinds

`Test now` means Phase 8 may run it. `Waits` names the condition.

| Kind | Who might pay | What the platform has | What stands in the way | Verdict |
|---|---|---|---|---|
| AI SaaS products | Small firms with one narrow, repeated task | A gateway, cost records, a delivery system | No customer and no known task | Waits: a problem card with ten payers |
| Subscription intelligence | Readers of one narrow subject | A research loop | No audience; must stay impersonal (`R-35`) | Waits: 50 free readers who return |
| Financial analytics | People who test their own trading rules | `deflated_sharpe`, trial counting, cost models | Unknown willingness to pay | **Test now**: the honesty check of [71](71-Revenue-Generation.md) |
| Commercial forecasting | Firms that plan stock or staff | Scored forecasts, once there are some | No record yet to show | Waits: a season of scored results (`R-34`) |
| Licensed data products | Anyone who needs a clean series | Nothing it may resell: every source needs a right to redistribute | Licences (ADR 0157) | Waits: data the platform measured itself |
| Specialized APIs | The buyers of a product, later | The same engine behind an address | An interface without users is upkeep | Waits: ten paying users who ask |
| Software development tools | Teams that use agents to write code | A document checker, mutation practice | A crowded field; most give theirs away | Declined for Version A |
| Workflow automation | A small business in the owner's target industry | The owner's own skill, and the platform's drafting | It sells the owner's hours | **Test now**, as a fixed-price service |
| Digital products | First-time buyers of a small business | The screens and models of [48](48-Business-Discovery.md), [49](49-Business-Valuation.md) and [55](55-Acquisition-Financing.md) | Lending rules age; it must never read as advice | Waits: the model has run on real cases, after Phase 4 |
| Research services | A firm that needs one question answered | Cited research drafts | Owner-hours, again | Waits: a client who asks |
| Technology licensing | — | Nothing exclusive: public and permissively declared | `OD-10` | Declined |
| Infrastructure optimization | Teams with large cloud bills | Its own history of cutting one | Access to other people's systems, and liability | Declined for Version A |
| Business process automation | An owned company, then others like it | — | It needs an owned company to learn on | Waits: a company is owned ([60](60-Business-Transformation.md)) |
| Industry-specific AI applications | Businesses like the ones being screened | Notes from screening | No industry chosen (`OD-05`) | Declined until a thesis exists; then it becomes a problem card |

### 3.5 The thirteen outputs, in the order they are made

| Step | Output | Made by | The case stops if |
|---|---|---|---|
| 1. An hour | Customer problem | The owner, one paragraph | It cannot be said in one paragraph |
| 1 | Market research | A model, with sources: who pays to solve it today, and how much | Nobody pays today |
| 1 | Competitive analysis | A model, with sources: what they use instead | The substitute is free and good |
| 2. A test | Commercial validation plan | The owner: one claim, one number, one date, one cap | The number would not change the decision |
| 2 | Pricing model | One price, asked for in the test | Nobody will say the price out loud to a buyer |
| 3. After demand | Product requirements | Drafted from what buyers said | It needs more than two days before a first sale |
| 3 | Technical architecture | The factory ([84](84-Autonomous-SDLC.md)); a page | It adds a service the owner must patch |
| 3 | Prototype | The factory, two days | It is not finished in two days |
| 3 | Operating expense model | Arithmetic from [93](93-FinOps.md): cost per customer per month | A customer costs more than they pay |
| 3 | Break-even analysis | Arithmetic: customers needed at this price and cost | The number exceeds what the test can plausibly reach |
| 4. After ten customers | Go-to-market proposal | Drafted from how the first ten arrived | They all came from the owner's friends |
| 4 | Financial projections | Three cases, from measured prices, costs and losses of customers | The middle case does not beat the hurdle ([73](73-Opportunity-Cost.md)) |
| 4 | Business case | One page over the rows above | The challenger's finding stands |

### 3.6 Versions

| Version | Business creation |
|---|---|
| A | Problem cards, the comparison, at most three experiments, one venture |
| B | One venture run as its own line with its own book; a separate entity only on advice ([67](67-Holding-Company-Management.md)) |
| C | Ventures inside owned companies, chosen by those companies' customers |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.ops.venture-assessed.v1` | `svc.ops.ventures` | venture_id, kind, answer, comparison rows, evidence classes, reason | `svc.acct.capital`, `svc.risk.challenge` |
| `evt.ops.venture-closed.v1` | `svc.ops.ventures` | venture_id, cause_of_death, what_would_revive_it, spent, owner_hours | `svc.know.memory` |

| Path | Purpose | Level | Fields |
|---|---|---|---|
| `POST /v1/ops/ventures` | Open a problem card | L2 | problem, who_pays_today, generator, evidence_refs |
| `GET /v1/ops/ventures` | Cards with their answer and stage | L1 | kind, answer, stage |
| `POST /v1/ops/ventures/{id}/comparison` | Compute the six rows | L2 | target cash flow, assumptions; unknowns come back as unknown |
| `POST /v1/ops/ventures/{id}/close` | Close with a reason | L2 | cause_of_death, what_would_revive_it |

| Table | Key columns | Owner | Class |
|---|---|---|---|
| `ops.venture` | id, kind, problem, who_pays_today, generator, stage, answer, opened_at, closed_at | `svc.ops.ventures` | confidential |
| `ops.venture_comparison` | venture_id, answer, cash_at_risk, months_to_first_dollar, odds, odds_class, owner_hours, cash_flow_if_works | `svc.ops.ventures` | confidential |
| `ops.venture_output` | venture_id, output, step, artifact_ref, produced_by, verdict | `svc.ops.ventures` | confidential |

## 5. Brief coverage

| The brief's words | Where it is met |
|---|---|
| Continuously discover opportunities to create new businesses where building could be more economical than acquisition. | Section 3.1: two generators, fed by sourcing. Continuous means a card a week, not a stream |
| Evaluate the fourteen kinds | Section 3.4, one verdict each |
| For every opportunity generate the thirteen outputs | Section 3.5, in order of cost, stopping at the first failure |
| Compare: BUILD, BUY, PARTNER, INVEST, LICENSE, REJECT | Section 3.2 |

## 6. Controls and authorization

| Act | Level | Note |
|---|---|---|
| Open, compare and close a card; draft any output | `L1`, `L2` | |
| Spend a test's cap | `L5` once, for the experiment | The cap is a budget in [93](93-FinOps.md) and stops work when spent |
| Publish anything, take a payment, sign with a partner | `L5` | Protected acts under [86](86-Autonomy-Authorization.md) |

Lock 1 of v14.0 applies to every row: no invented customers, no false
urgency, no claim the books cannot support. A buyer who asks whether software
wrote something is told yes.

## 7. Cost and value

- **Cost**: a problem card is a few cents of model use and an hour of the
  owner's reading [A]. The whole engine is three tables.
- **Value**: a purchase that building would beat is not made, and a build
  that a purchase would beat is not started.
- **Stop condition**: twenty cards with no test worth running. Then the
  generators are the problem, and the owner's own list is used instead.

## 8. Validation

- `every_purchase_case_carries_a_build_row`
- `an_unknown_odds_figure_is_shown_as_unknown_and_never_as_a_midpoint`
- `financial_projections_cannot_be_made_before_a_payment_is_recorded`
- `a_closed_card_without_a_cause_of_death_is_refused`
- Mutation: let step 4 outputs run at step 1; the third test must fail.
- Measure: share of cards closed at step 1. Above nine in ten is healthy.

Nothing here has been built. The table of section 3.3 is checked by
`bp4.py check --only dealmodel`.

## 9. Risks and open questions

| Risk | Consequence | Mitigation |
|---|---|---|
| Building is more fun than selling | Another product nobody asked for (`F75`, `F88`) | The two-day limit before demand |
| The published revenue data flatters the odds | Too much hope | It is used only as an upper bound |
| A product becomes advice | A licence the owner lacks (`F78`) | Impersonal output only (`R-35`); counsel before a priced research product |
| A service eats the owner's week | Phases 3 to 7 slip | Owner-hours are a column in every comparison |

| Q | Question | Who answers | Blocks |
|---|---|---|---|
| Q-290 | Which licence does the owner want the code to carry, if the repository stays public? | Owner (`OD-10`) | Phase 0 |
| Q-291 | Is the owner willing to sell a few hours a week as a fixed-price service, or must every route run without them? | Owner | Phase 8 |
