# 22 — Value of Information

The rule that governs the data plane: a source is worth the improvement in the
decisions it changes, minus what it costs. This document gives the formula, a
worked example, the ledger and the rule that retires a source. The path a
source takes is in [15](15-Data-Discovery.md) and
[16](16-Data-Procurement.md); money is in [93](93-FinOps.md).

## 1. Verdict

- **Most data never changes a decision, and today the platform cannot tell
  which data does.** The finder prices information at the constant zero,
  marked provisional; its own comment says that at zero every net score is
  zero, "so no source is promoted on a priced gain" [V]. ADR 0712 decides an
  expected value over two
  worlds for trading questions and leaves the payoff as a figure nobody has
  stated. Nothing joins a source's cost to the decisions it touched for the
  new domains.
- **Value of information is a discipline before it is a model.** One sentence
  per source naming the decision it should change does most of the work
  (`BP4-D12`). Class `ADD` for `svc.data.voi` in `qip-registry`; `KEEP` for
  the existing uniqueness and contribution arithmetic. Priority `P1`: the
  ledger starts with the free sources, so that a history of touched decisions
  exists before the first purchase.
- **Accuracy is not value.** A signal that is right most of the time and
  never changes the action is worth nothing; section 3.2 shows one.
- **The kill rule is mechanical.** No named decision, no collection. A paid
  source that changed no decision by its review date, at most 90 days out,
  gets a cancellation drafted for the owner (v14.0 section 70.2).
- **Do not build**: a learned model that "values data"; attribution schemes
  that split credit between sources by game theory; purchases described as
  exploratory; a second cost book beside the one in finance.

## 2. What exists today

Paths are under `backend/crates/`.

| Thing | Path | State | Note |
|---|---|---|---|
| Incremental gain over incumbents; realised contribution; net score | `services/qip-data-finder/src/source_alpha.rs` | IMPLEMENTED, TESTED | Gain is one minus R-squared; at least 8 observations; the price constant is `Decimal::ZERO` [V] |
| The form of the price | ADR 0157 decision 10 | DOCUMENTED | A value declared per source by the owner; a priced source with none is unpriced, not zero; "Delay is not a second parameter". The code applies a delay discount and one global price (`Q-132`) |
| Per-source contribution to booked decisions | `runtime/qip-kernel/src/source_decision_attribution.rs` | IMPLEMENTED, TESTED | Paper profit and loss per source and the number of positions whose decisions used it |
| A journal record of each scoring round | `runtime/qip-kernel/src/source_alpha_record.rs` | IMPLEMENTED | No test in the file [V] |
| The desk that aligns signal, incumbents and outcome | `apps/qip-deepbrain/src/source_alpha.rs` | IMPLEMENTED, TESTED | Aligned at the instant the platform could first have read the signal |
| Information requests and the cheapest viable observation | `apps/qip-deepbrain/src/research.rs` | IMPLEMENTED, TESTED | Advisory. ADR 0712: until the desk states a payoff, "the score is recorded as unpriced, never as zero" |
| A budget that refuses a step worth less than its cost | `services/qip-ingest-fabric/src/budget.rs` | IMPLEMENTED, TESTED | Pure logic |
| "Sources that add nothing are dropped"; an account closed after 90 days of not paying its way | Blueprint v14.0 sections 51.2 and 70.2 | DOCUMENTED | A target; it switches nothing on |
| A ledger of cost and decisions for acquisition, valuation or financing | — | Absent | |

## 3. Design

### 3.1 The formula

A decision has actions `a`, an uncertain state `s`, and a payoff `U(a, s)` in
dollars. A source delivers a signal `x` before the action is chosen.

```
V0   = max over a of E[ U(a, s) ]                    value acting on what is known
V1   = E over x of ( max over a of E[ U(a, s) | x ] )   value acting after the signal
EVSI = V1 - V0                                        value of the signal, one decision
EVPI = E over s of ( max over a of U(a, s) ) - V0     value of knowing s exactly
0 <= EVSI <= EVPI

Net value of a source over a window
     = sum of EVSI over the decisions it touches - acquisition cost - maintenance cost
```

Three consequences, each a rule:

1. A signal that changes no action has `EVSI` of zero, however accurate.
2. `EVPI` is a ceiling on what any source about that question can be worth.
3. Value grows with the number of decisions touched in the window, so the
   same source is worth more to a weekly screen than to a yearly choice.

In operation the review uses the countable form: decisions touched, times the
share in which the action changed, times the average gain when it did, minus
all-in cost.

### 3.2 A worked example

Every number here is illustrative [E]: it shows the arithmetic and quotes
nobody. The decision is whether to commission a paid earnings review of a
target. The review is taken to cost 20,000 dollars, inside the indicative range
of `R-19`. Earnings are believed sound with probability 0.6. If they are
sound, going on is worth 60,000; if overstated, the 20,000 is lost. Passing is
worth nothing.

| Quantity | Arithmetic | Result |
|---|---|---|
| `V0`, go on | 0.6 x 60,000 - 0.4 x 20,000 | 28,000, so the default is to go on |
| `EVPI` | 0.6 x 60,000 - 28,000 | 8,000 per decision: the ceiling |
| Weak signal: flags 70% of overstated cases and 20% of sound ones | After a flag, P(sound) = 0.12 / 0.40 = 0.30; going on is still worth 0.30 x 60,000 - 0.70 x 20,000 = 4,000 | The action never changes. `EVSI` = 0 |
| Strong signal: flags 90% and 10% | After a flag, going on is worth 0.143 x 60,000 - 0.857 x 20,000 = -8,571, so pass. Avoided loss 0.36 x 20,000 = 7,200; forgone gain 0.06 x 60,000 = 3,600 | `EVSI` = 3,600 per decision; `V1` = 31,600 |
| Window of 90 days with three such decisions | 3 x 3,600 | 10,800: the source pays its way only if its all-in 90-day cost is below this. Its fee is [U] |

The weak signal is right more often than not and is worth nothing. The
strong one is worth less than half the ceiling. The prior and the payoffs are
judgements, and `Q-131` asks who states them.

### 3.3 The ledger

`svc.data.voi` keeps three things per source and reads a fourth.

| Record | Written when | Content |
|---|---|---|
| Estimate | Before acquisition ([15](15-Data-Discovery.md), step 2) | The decision, prior, payoffs, assumed signal quality, `EVPI`, `EVSI`, break-even cost, and the evidence class of every number. A missing payoff makes it "unpriced", never zero |
| Touch | Each time a decision record cites the source | The decision, and whether the action changed. "Changed" is decided by replaying the decision without the source where it can be re-run, or by the decider's own statement at approval; the method is recorded |
| Review | At the review date | Window, decisions touched, decisions changed, cost, realised value where an outcome is known, verdict |
| Cost (read, not kept) | — | Fees, tokens, storage and upkeep come from the cost entries of [93](93-FinOps.md) by cause. The ledger holds no second copy |

What the ledger cannot know, said plainly: a statement that "this changed my
mind" is self-report; the outcome of an acquisition arrives years after the
90-day review; a mistake that was avoided leaves no trace. So the review
counts changed actions, and realised value is filled in when outcomes resolve.

### 3.4 The kill rule

```mermaid
flowchart TD
    A["Source proposed"] --> B{"Names a decision it should change?"}
    B -->|"no"| X["Not collected"]
    B -->|"yes"| C["Estimate: value, all-in cost, review date"]
    C --> D{"Estimated value above cost?"}
    D -->|"no"| X
    D -->|"yes"| E["Trial or free use: every touched decision is recorded"]
    E --> F{"At the review date: did any action change?"}
    F -->|"yes, and value above cost"| K["Keep, with the next review date"]
    F -->|"no, and the source is free"| R1["Stop polling at L3, reason recorded"]
    F -->|"no, and the source is paid"| R2["Cancellation drafted for the owner, L5"]
    K --> E
```

One extension is allowed when too few decisions occurred to judge (`Q-133`),
and for a paid source only with the owner's approval. Where a source feeds a
recurring screen, the review also leaves it out and re-runs the recorded
cases: verdicts that do not move are the measurement.

### 3.5 By Version

| Version | What runs |
|---|---|
| A | Estimates in words and simple arithmetic; touches from decision records; a quarterly review of every source, all of them free |
| B | The first paid trials; leave-one-out replays in the sandbox; realised value back-filled from closed cases |
| C | Portfolio view: sources ranked by cost per changed decision; experimental design for choosing which diligence check to buy first |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.data.decision-touched.v1` | `svc.data.voi` | decision id, source ids in its evidence, changed or not, method | `svc.acct.finops`, `svc.ai.evals` |
| `evt.data.voi-reviewed.v1` | `svc.data.voi` | source id, window, touched, changed, cost, verdict, next review date | `svc.data.procure`, `svc.data.catalog`, the weekly digest |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/data/voi` | The ledger: per source, cost, touches, changes, verdicts | L1 | source and window filters |
| `POST /v1/data/voi/estimates` | Record an estimate before acquisition | L2 | decision id, prior, payoffs, signal quality, evidence classes |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `data.voi_estimate` | id, requirement_id, decision_ref, evpi, evsi, break_even, priced | `svc.data.voi` | internal; confidential when the decision is |
| `data.voi_touch` | decision_ref, source_id, changed, method, at | `svc.data.voi` | internal |
| `data.voi_review` | source_id, window_end, touched, changed, cost_ref, verdict, next_review_at | `svc.data.voi` | internal |

## 5. Brief coverage

| Before acquiring information determine | Answered by | Recorded as |
|---|---|---|
| What decision will improve? | The requirement's decision; without one the requirement is refused | `decision_ref` |
| What uncertainty will decrease? | The state `s` and its prior, in one sentence | The estimate |
| What information already exists? | The internal search, and the incumbents of the uniqueness test | Datasets found |
| How valuable is the additional knowledge? | `EVSI` per decision, capped by `EVPI` | The estimate |
| What does acquisition cost? | Fee ([U] until a quote is read), build, licence reading | Cost entries by cause |
| What does maintenance cost? | Upkeep per feed-month, storage, tokens, review minutes | Cost entries by cause |
| How long will the information remain useful? | The date after which the answer is useless, and how many decisions fall inside the window | `useful_until`; the review window |
| Is the information independently verifiable? | A second source or an arithmetic check. Unverifiable information may inform a decision and may not decide it alone | A flag on the source |
| What is the expected incremental economic benefit? | Net value over the window, with the evidence class of each input | The estimate, then the review |

Document [100](100-Technology-Selection.md) carries no row for these seven
methods, so the verdicts below are this document's. Its two nearest rows are
"Bayesian inference: ADOPT" and "Active learning: TRIAL".

| Evaluate | Verdict | Version | Use here | Limit |
|---|---|---|---|---|
| Information theory | KEEP as vocabulary | A | The language of surprise and redundancy | Bits are not dollars |
| Expected value of information | ADOPT | A | The estimate before and the review after | Needs a stated payoff |
| Bayesian experimental design | TRIAL | C | Choosing which of several checks or samples to run first | Needs explicit priors; sandbox only |
| Mutual information | ASSESS | B | A screening statistic for series with enough observations | Unstable on small samples [A]; never a purchase criterion alone |
| Entropy reduction | ASSESS | B | How much a document type narrows a screening verdict | A diagnostic in bits |
| Feature importance | TRIAL | B | Leave-one-out importance on held-out cases, for a model that decides something | Importance inside an unused model is not value |
| Incremental predictive performance | ADOPT | A | The sample test of [15](15-Data-Discovery.md) and the review; exists as `incremental_information_gain_over` | At least 8 observations today |

| Directive | Decision |
|---|---|
| "Avoid acquiring unlimited amounts of low-value data." | The kill rule; no decision, no collection; retention is bounded in [24](24-Data-Governance.md) |

## 6. Controls and authorization

| Action | Level | Note |
|---|---|---|
| Read the ledger | L1 | |
| Record an estimate, a touch or a review; run a leave-one-out replay | L2 | `svc.data.voi` reaches no higher. The service that proposed a source cannot write its review |
| Stop polling a free source on a review's verdict | L3 | Done by `svc.data.procure`, not by the ledger |
| Cancel or renew a paid source | L5 | Drafted; the owner acts |
| Change the floor, the review period or the price of an hour | L5 | They decide what is bought |

The ledger is append-only. An estimate that states a price must cite the quote
it read; otherwise the price is [U] and the estimate is unpriced. Estimates
about a deal take the deal's classification. The ledger is not in the path of
any decision: if a touch cannot be recorded the decision proceeds and the gap
is counted. If a review is overdue, a paid source is paused.

## 7. Cost and value

- **Cost**: three tables and a quarterly job. The real cost is one sentence
  per source and an hour per review. The unit is cost per changed decision
  ([93](93-FinOps.md), cost per subscription).
- **Value hypothesis**: it prevents the two commonest wastes of a data
  programme: paying for what nobody uses, and building feeds because a list
  has empty rows.
- **Stop condition for the mechanism itself**: if two review cycles retire
  nothing and question nothing, the estimates are being written to justify,
  and the process is cut back to the bare 90-day rule.

## 8. Validation

Proposed tests:

- `a_signal_that_never_changes_the_action_has_zero_value`: the weak signal
  of section 3.2 as a fixture. A mutation that scores accuracy instead of
  changed actions must fail it.
- `the_value_of_a_signal_never_exceeds_the_value_of_perfect_information`.
- `an_estimate_with_no_stated_payoff_is_unpriced_and_never_zero`.
- `a_paid_source_with_no_changed_decision_at_review_gets_a_cancellation_draft`.
- `the_proposer_of_a_source_cannot_write_its_review`.
- `a_touch_records_the_method_that_decided_whether_the_action_changed`.

Measures: sources without a named decision, none; paid sources past their
review date without a review, none; value realised per data dollar, above one
or the source is dropped ([98](98-Performance-Metrics.md)); share of live
sources that changed at least one decision in the window, reported and
expected to be low at first [A].

## 9. Risks and open questions

The scenarios are in [97](97-Failure-Scenarios.md).

| Risk | Effect | Response |
|---|---|---|
| Priors and payoffs are chosen to justify a purchase | The estimate approves everything | The challenge step ([85](85-Independent-Challenge.md)); thresholds fixed before the trial; the review counts actions, not estimates |
| Value appears years later | A good source is retired early | Changed actions are the 90-day bar; realised value is back-filled |
| "It changed my mind" is self-report | Touches overstate value | Replay without the source wherever the decision can be re-run |
| A source that matters once in a rare bad case | Retired in a quiet quarter | The estimate may state the rare case; one extension; an owner override is a recorded `L5` decision |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-131 | What is an avoided bad purchase worth, and what is an hour of the owner's time worth, in dollars? Without them every estimate is unpriced | Owner | Any priced estimate; the first paid trial |
| Q-132 | The code's net score uses one global price and a delay discount; ADR 0157 decision 10 specifies a value declared per source and says delay is not a parameter. Which stands? | Owner, by ADR or a code change | Reusing the existing net score for the new domains |
| Q-133 | How many decisions must a source touch before a review means anything, given that acquisition decisions are rare? The review proposes one extension when fewer than three occurred [A] | Owner | The review rule for low-frequency decisions |
