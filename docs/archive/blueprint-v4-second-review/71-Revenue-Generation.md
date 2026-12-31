# 71 — Revenue Generation

The first outside dollar: which routes are tried, in what order, what each
must prove, and when it stops. Whether to build a business at all is in
[70](70-Business-Creation.md); how a receipt enters the books is in
[44](44-Financial-Accounting.md); the twelve-month checkpoints are in
[97](97-Failure-Scenarios.md) section 3.3.

## 1. Verdict

- **There is no income, no customer and no price anywhere in the repository**
  [V]. Everything else in this set is spending. Class `ADD`, priority `P1`,
  Phase 8, three experiments at most.
- **v14.0's first route is reordered.** A forecasting contest is a good
  examination and a poor income. A bot with no edge can expect 177 dollars of
  a 50,000 dollar pool, and the winner spent 978 to 1,630 dollars [E, section
  3.2]. Enter it as a test of the forecasts, on a small model budget.
- **The first income test should be a service**, because one buyer is enough
  to answer it and it costs no cash. It costs owner-hours, which is why
  `Q-291` comes first.
- **Trading is not a first route.** On 2,000 dollars an excellent 30% year is
  600 dollars, the same as one customer at 50 dollars a month, and the
  published record of such traders is poor (`R-32`).
- **An experiment that reached too few people has not failed. It has not
  happened.** Every test states how many people it must reach, not only how
  many days it may run.
- **Selling needs a decision the owner has not made** (`OD-21`). v13.0 section
  34.7 is in force and marks outside customers as blocked "until the owner
  records a decision that permits it". v14.0 puts the same behind its first two
  doors, which open together: earning, and real books for what is earned.
- **Do not build**: a storefront, a billing system, a marketing machine, a
  ranking model over three routes, or anything that writes to strangers.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| Thirteen lawful ways to earn, with the earliest stage of each | Blueprint v14.0 section 47.1 | DOCUMENTED | `KEEP` as a list. Eleven of them need money or customers first |
| Five first routes in order | Blueprint v14.0 section 46.3 | DOCUMENTED | `IMPROVE`: reordered in section 3.1 |
| Stages from nothing to scale, G0 to G5 | Blueprint v14.0 section 46.2 | DOCUMENTED | `KEEP`; G1, the first dollar, is this document's goal |
| A scoring formula with cash, days and the scarcest resource | Blueprint v14.0 section 47.2 | DOCUMENTED | `DEFER`: with three tests every input is a guess |
| The statistics behind an honesty check | `backend/crates/libs/qip-numerics/src/validation.rs` | TESTED | No page, no account, no price around it |
| Scored forecasts | `backend/crates/services/qip-prediction` | TESTED on simulated data | The bot a contest needs does not exist, and today a model may not supply its numbers ([29](29-Decision-Intelligence.md) section 3.2) |
| A real receipt, a refund, a tax set-aside | — | Absent | [44](44-Financial-Accounting.md) |

## 3. Design

### 3.1 The routes, ranked

The order is: cheapest test first, then shortest wait for an answer, then
what is learned if the answer is no.

| Order | Route | Evidence | First test and its number | Cap | Drop when |
|---|---|---|---|---|---|
| 1 | A fixed-price workflow service for a small business in the owner's target industry | No base rate found [U]. One buyer settles it | Ten conversations with owners already within reach; two ask the price; one pays a deposit | No cash, 20 owner-hours | Ten conversations and nobody asks the price |
| 2 | A strategy honesty check: upload your results and the number of variants tried, learn whether the result survives | The statistics exist; demand is unknown [U] | v14.0's test, kept: twenty real sign-ups or conversations in 14 days, before more than two days of building | $60 | Section 3.3's reach is met with fewer than twenty |
| 3 | A forecasting contest for bots | `R-34`; section 3.2 | Top quarter after 100 resolved questions | Section 3.2 | Outside the top quarter |
| 4 | A narrow research letter, the same for every reader | `R-35` allows it if it stays impersonal; needs an audience | 50 readers who open three issues, in 60 days | $20 | Fewer than 50 |
| 5 | The deal model, sold to other first-time buyers | The audience exists: most funded searchers are still looking (`R-16`) | Twenty conversations after the model has run on real cases | $60 | Fewer than five would pay the stated price |
| — | Startup credits and grants | Lower cost, not income; the ones v14.0 cites need a company | One application, once a company exists | None | — |
| — | Paid code work on public bounty boards | v14.0 cites 151 open submissions in a week and 3 merged | Not pursued | — | — |
| — | Trading | `R-32` | Not an income route in Version A | — | — |
| — | Interest on money that has to sit still | `R-33` | Not a test. It starts when reserves exist ([41](41-Capital-Management.md)) | — | — |

Route 1 has a second return. A few weeks inside a business of the kind the
owner might buy is the cheapest diligence training there is, and the people
met there are a lawful source of deals ([47](47-Deal-Origination.md)).

Routes 1, 2 and 3 are this review's recommendation for Phase 8. The choice is
the owner's (`Q-14`).

### 3.2 The contest, priced

| Item | Value | Basis |
|---|---|---|
| Pool, one season | $50,000 | `R-34` |
| Entrants in the last scored season | 282 | v14.0 section 46.3 |
| Expected prize with no edge over the field | $177 | the pool divided by the entrants [E] |
| Questions in that season | 326 | v14.0 section 46.3 |
| What the winner spent | $978 to $1,630 | 3 to 5 dollars a question, as v14.0 cites |
| The most to spend a question with no edge | 54 cents | 177 dollars over 326 questions [E] |

So the entry rule is a cost per question well under 54 cents, paid from the
model budget and from the credit some entrants receive. The prize is a bonus.
The product is a scored record against 281 others, which no backtest gives.

Three rules of the contest bind the design (`R-34`): no person may take part
in a forecast; the maker must share the code or describe it; and a commercial
bot cannot win unless its code is opened. Selling forecasts and winning
prizes with the same bot are therefore alternatives.

### 3.3 The experiment record

```mermaid
stateDiagram-v2
    [*] --> Written: claim, number, reach, cap, end date
    Written --> Approved: the owner signs the cap
    Approved --> Running
    Running --> Reached: the number arrived
    Running --> Failed: reach met, number missed
    Running --> Inconclusive: end date or cap came before the reach
    Reached --> Doubled: one more round, twice the cap
    Reached --> Venture: a payment was received
    Failed --> [*]: cause of death written
    Inconclusive --> [*]: does not count as evidence either way
    Doubled --> Venture
    Doubled --> Failed
```

Five things are written before the first person is contacted: the claim, the
number that would prove it, the reach needed, the cap in dollars and
owner-hours, and the end date. They are frozen when the owner signs.

**Reach** is arithmetic. If a page is shown to `n` people and none buys, the
true rate could still be as high as about `3 / n` at 95% confidence:

| People reached, no sale | What it rules out | What it does not |
|---|---|---|
| 50 | A rate above about 6% | v14.0's own target of one in fifty |
| 150 | A rate above about 2% | One in a hundred |
| 300 | A rate above about 1% | — |

So "nobody bought in two weeks" is a finding only with the first column
filled in.

### 3.4 When someone pays

1. **The account is the owner's.** A payment processor checks identity, so
   the owner opens it ([17](17-Account-Management.md)). The platform reads
   its statements and cannot send money from it.
2. **A receipt is a real entry with evidence**, tagged with its experiment.
   Its tax share is set aside the same day by the accountant's rule. With no
   rule, the close stops ([44](44-Financial-Accounting.md)).
3. **A refund is given when asked for in the first thirty days** [A].
   Arguing about a small sum costs more than the sum.
4. **A customer is a duty.** Before the second customer the owner writes down
   who answers, how fast, and what happens if the owner is away for two weeks.
   A venture that cannot answer that stays at one customer.

### 3.5 What is never done to win

The brief's rules and Lock 1 of v14.0, applied to selling: no false identity,
no invented review, no message to someone who did not ask, no claim of a
return, no personal investment advice, no automated sign-up where terms
forbid it, and no reading of a site against its terms. Results are published
with their losses.

### 3.6 Versions

| Version | Revenue |
|---|---|
| A | Three experiments; at most one venture; the target is any outside dollar |
| B | Income that covers the platform three months running; then a second line, chosen from recorded results; v14.0's 70/20/10 split of effort starts here |
| C | Lines of business inside and beside owned companies, each with its own book ([62](62-Portfolio-Company-Operations.md)) |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.ops.experiment-opened.v1` | `svc.ops.ventures` | experiment_id, route, claim, number, reach_needed, cap, owner_hours_cap, ends_on, terms_hash | `svc.acct.finops`, `svc.ctl.command` |
| `evt.ops.experiment-closed.v1` | `svc.ops.ventures` | experiment_id, result, reached, number_observed, spent, owner_hours, cause_of_death | `svc.know.memory`, `svc.acct.capital` |

| Path | Purpose | Level | Fields |
|---|---|---|---|
| `GET /v1/ops/income-routes` | The ranked list with evidence classes | L1 | state |
| `POST /v1/ops/experiments` | Write an experiment | L2 | the five frozen fields; refused if one is missing |
| `POST /v1/ops/experiments/{id}/observations` | Record people reached and what they did | L2; the owner for a conversation | reached, responses, payment_entry_ref |
| `POST /v1/ops/experiments/{id}/result` | Close with a result computed from the observations | L2 | cause_of_death where failed |

| Table | Key columns | Owner | Class |
|---|---|---|---|
| `ops.income_route` | id, name, rank, evidence, evidence_class, state, revive_condition | `svc.ops.ventures` | confidential |
| `ops.experiment` | id, route_id, claim, number, reach_needed, cap, owner_hours_cap, ends_on, terms_hash, result | `svc.ops.ventures` | confidential |
| `ops.experiment_observation` | experiment_id, at, reached, responses, payment_entry_ref | `svc.ops.ventures` | confidential |

People spoken to are counted, not listed. A contact with a name lives in the
register of [47](47-Deal-Origination.md) under its rules.

## 5. Brief coverage

| The brief's words | Where it is met |
|---|---|
| Continuously discover opportunities to create new businesses | The two generators of [70](70-Business-Creation.md) feed the list of section 3.1 |
| Pricing model; Commercial validation plan | One price asked in the test; the record of section 3.3 |
| Subscription intelligence; Research services; Specialized APIs | Verdicts in [70](70-Business-Creation.md) section 3.4 |
| How will the platform survive twelve months without generating revenue? | [97](97-Failure-Scenarios.md) section 3.3; this document supplies the tests it checks for |
| Do not fabricate pricing, revenue or guaranteed returns. | Every figure above carries its class; no route carries a revenue forecast |

## 6. Controls and authorization

| Act | Level | Note |
|---|---|---|
| Rank routes, draft a test, draft a page or an offer | `L2` | |
| Open a route to income at all | `L5` | `OD-21`, one named route at a time |
| Approve an experiment and its cap | `L5` | Once per experiment |
| Speak to a person, publish, take a payment, refund, sign terms | `L5` | The owner's act, recorded |
| Spend inside an approved cap | `L3` | Stops at the cap |

## 7. Cost and value

- **Cost**: the three caps together stay inside three months of the reserve
  line, 120 dollars at the 250 dollar scenario ([93](93-FinOps.md)). The
  contest's model use is charged to the model line.
- **Value**: the arithmetic of [70](70-Business-Creation.md) puts the chance
  that one of three small products pays the platform's bill below 52.1%. A
  service has different odds and nobody has measured them. The certain
  return is knowing.
- **Stop condition**: ninety days with no customer and no prize ends product
  building on these routes (`F75`), whatever the enthusiasm.

## 8. Validation

- `an_experiment_missing_any_of_its_five_terms_cannot_start`
- `the_terms_of_a_running_experiment_cannot_change`
- `an_experiment_below_its_reach_closes_as_inconclusive_and_not_as_failed`
- `spending_stops_at_the_cap`
- `a_venture_needs_a_payment_entry_and_a_sign_up_is_not_one`
- Mutations: compute the result from days instead of reach; allow the number
  to be edited after approval. Each must fail its own test.
- Measures: days to first payment; cost and owner-hours per experiment;
  share of experiments that ended inconclusive.

Nothing here has been built or run.

## 9. Risks and open questions

| Risk | Consequence | Mitigation |
|---|---|---|
| Friends sign up to be kind | A false yes | Only a payment opens a venture |
| The service becomes a second job | Phases 3 to 7 stop | The owner-hours cap; one client at a time |
| A research letter drifts into advice | A licence problem (`F78`) | One text for every reader; no answers to "what should I buy" |
| Money received is not booked or taxed | `F76`, `F82` | A receipt without an entry is a break in the close |
| Discouragement | The owner stops selling and returns to building (`F88`) | A failed test counts as a completed deliverable of Phase 8 |

| Q | Question | Who answers | Blocks |
|---|---|---|---|
| Q-292 | Does the owner accept that the contest needs the bot's method to be shared, and that a commercial bot cannot win unless its code is open? | Owner | Phase 8 |
| Q-293 | Which ten business owners could the owner talk to without a cold approach? | Owner | Phase 8 |
