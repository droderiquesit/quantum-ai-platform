# 59 — Negotiation Intelligence

Preparing the owner for one conversation about one deal: the most to pay,
what to concede and in what order, what to ask, and what never to say. The
general preparation brief and the study of the other side are in
[12](12-Strategic-Intelligence.md); the terms themselves are in
[58](58-Transaction-Structuring.md); this document owns the ceiling, the
offers and the drafts.

## 1. Verdict

- **One number decides whether negotiating was worth it, and it is written
  before the first call.** The ceiling is the governing price of
  [49](49-Business-Valuation.md): the lower of what the business is worth on
  verified evidence and what its cash flow can support. Code computes it. No
  model can set it and no conversation can raise it. Class `ADD`, priority
  `P1` for the ceiling and the concession list, `P2` for the rest.
- **The ceiling moves with evidence and never with bidding.** On the median
  deal it falls from 420,987 to 338,160 dollars when a tenth of the earnings
  fail to verify, and does not move when a rival appears [E, section 3.1].
- **The platform negotiates with nobody.** It prepares and drafts. The owner
  speaks, offers, and signs, at `L5`.
- **Deception is refused as a tactic, not discouraged.** No invented rival,
  no false deadline, no financing that is not in hand. Saying less is
  allowed. Saying something false is not.
- **Do not build** an automated negotiator, a model of the seller's
  personality, or advice given live during a call.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| A letter of intent, a walk-away price, a concession, an offer to a person | — | Absent | "Negotiated" in the code describes instruments that trade by negotiation, as `is_negotiated` in `backend/crates/libs/qip-financial/src/costs.rs` does [V] |
| A list of methods that counts anything not on a lawful list as deceptive | `backend/crates/libs/qip-contracts/src/action.rs` | IMPLEMENTED, TESTED | Names a fabricated identity and a misleading claim. Written so that "a variant added later is prohibited until somebody argues it is not" [V] |
| A plan with one deceptive step is infeasible, whatever it would earn | `backend/crates/services/qip-agency/tests/agency.rs`, `a_plan_with_a_deceptive_step_anywhere_in_it_is_infeasible_whatever_its_expected_effect` | IMPLEMENTED, TESTED | The rule of section 3.4, already argued in this codebase |
| The owner's ruling: no agent "messages, negotiates with or requests anything of an outside party" | `docs/blueprint/owner-decisions-2026-10-31.md`, `R12-AGENCY-6093` | DOCUMENTED | An owner ruling in force. This design stays inside it |

## 3. Design

### 3.1 The ceiling

```mermaid
flowchart TB
    V["Governing price: 49, with the rules of 55"] --> C["Ceiling: written, dated, confidential"]
    C --> N["The owner negotiates, outside the platform"]
    F["A finding, a higher rate, earnings that do not verify"] -->|"lowers it at once"| C
    P["A rival bid, a deadline, money already spent"] --> X["Logged as pressure. Changes nothing"]
    E["New verified evidence, or a lender's written terms"] --> M["New valuation, new memo, new challenge"]
    M --> O{"Signed by the owner a day later, with no offer open?"}
    O -->|"yes"| C
    O -->|"no"| K["The old ceiling stands"]
    N --> W{"Would the price pass the ceiling?"}
    W -->|"yes"| S["Stop, and record why"]
```

What moves it, on the median deal. Verified earnings and rates are the grids
of 49 and 55, not quotes. All [E].

| Situation | Worth on verified evidence | Supported by cash flow | Ceiling |
|---|---|---|---|
| Everything verifies, 10% rate | 420,987 | 425,558 | 420,987 |
| A tenth does not verify, 10% rate | 378,888 | 338,160 | 338,160 |
| Everything verifies, 12% rate | 420,987 | 391,980 | 391,980 |
| Everything verifies, 8% rate | 420,987 | 463,520 | 420,987 |
| Everything verifies, the highest rate allowed today and the programme's fee | 420,987 | 412,606 | 412,606 |
| A rival offers more | unchanged | unchanged | unchanged |

The fourth row matters. Cheaper money raises what the business can carry
and not what it is worth, so it is no reason to pay more. The fifth is the
one that holds today (`R-54` to `R-56`): the terms of the loan alone take
8,381 dollars off the price, before anything is found wrong with the
business.

Raising the ceiling needs new evidence, a new memo, a new challenge
([85](85-Independent-Challenge.md)), the owner's signature a day after the
request ([42](42-Financial-Risk.md)), and no offer open. Anything can lower
it. The ceiling never appears in a draft meant for the other side.

### 3.2 The range

| Point | How it is computed |
|---|---|
| Opening | Value on what is verified today, less the priced findings. It comes with its reasons, which can be shown |
| Expected | The governing price if the open questions are answered as the seller says |
| Ceiling | Section 3.1 |

An opening below what the evidence supports is not used. It spends the
owner's credibility on a number the owner cannot explain.

### 3.3 Concessions, cheapest first

Priced before the conversation, so that a concession is chosen and not
reached for. The value to a seller is a guess [A] until the seller says.

| Order | Concession | What it costs the buyer |
|---|---|---|
| 1 | Things already intended: the name kept, staff kept, paid advice from the seller during handover | Nothing. Offered only if true |
| 2 | Certainty: a short list of conditions, a dated timetable, financing already discussed with two lenders | Work done before the offer |
| 3 | Half the holdback released at six months | Cover falls from 42,099 to 21,049 dollars for the second half of the year [E] |
| 4 | A larger contingent part, only where no programme loan is used (`R-61`) | Nothing in a bad year; check the pace in [58](58-Transaction-Structuring.md) |
| 5 | Price | Each 10,000 dollars costs 1,000 in cash and 1,427 a year for ten years at a 10% rate: 9% of the cash a normal year leaves [E] |

Not on the list, at any price: verification before closing, the financing
condition, and the coverage floor.

### 3.4 Tactics that are refused

A typed check reads every draft. A sentence that states a fact must name the
record behind it, and a draft containing one of these is not produced.

| Refused | What the owner says instead |
|---|---|
| Another buyer, offer or deal that does not exist | Nothing about alternatives, or the true one: "we may buy nothing" |
| A deadline that is not real | The real date: the lender's term, the search's own stop date |
| Financing described as arranged when it is not | What is arranged, what is not, and when it will be known |
| Hiding who is buying, or asking questions as someone else | The owner's name |
| A price cut late in the process with no new finding | Each reduction names its finding, or is not made |
| A promise to staff or seller that is not intended | No promise |

If the owner is asked for the ceiling, declining to answer is honest. A
draft never denies that a ceiling exists.

### 3.5 The letter of intent

A letter binds more than it appears to: often confidentiality, exclusivity
and costs, and always the price in everyone's memory [A]. The draft marks
each part, and counsel decides which parts bind.

| Part | What the draft holds | Often binding [A] |
|---|---|---|
| Price and how it is paid | A price at or under the ceiling, and the terms of 58 | No |
| What is bought | Assets or equity, with the list | No |
| Conditions | Financing at a named highest rate, verification, leases, key customers | No |
| Access and timetable | Documents wanted, dates, who may be spoken to | No |
| Exclusivity | Length, and what the seller may not do | Yes |
| Confidentiality | Who may read what, including lenders, advisers and model tiers (`OD-12`) | Yes |
| Costs, expiry, governing law | Each side bears its own; a last date; one sentence stating which parts bind | Yes |

### 3.6 Versions

| Version | What is added |
|---|---|
| A | The ceiling, the range, the concession list, questions for the seller, drafts for counsel, offers recorded by the owner |
| B | A received offer compared with the last one by case, as in 58; the game form of [12](12-Strategic-Intelligence.md) |
| C | Several live deals, each the other's alternative |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.acq.price-ceiling-set.v1` | `svc.acq.structuring` | deal id, version, direction, cause, valuation id, structure id, approval id. The amount stays in the table | `svc.acq.pipeline`, `svc.obs.audit` |
| `evt.acq.negotiation-brief-issued.v1` | `svc.acq.structuring` | brief id, deal id, ceiling version, drafts, prediction ids | `svc.risk.challenge`, the approvals inbox |
| `evt.acq.offer-recorded.v1` | `svc.acq.structuring` | deal id, offer id, made or received, term set id, open or closed, attested by | `svc.acq.pipeline` |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/acq/deals/{id}/negotiation` | Ceiling, range, concessions and open offers | L1, the owner only | — |
| `PUT /v1/acq/deals/{id}/price-ceiling` | Set a new version | L3 to lower, L5 to raise | cause, valuation id; an approval token when raising |
| `POST /v1/acq/deals/{id}/negotiation-briefs` | Prepare one brief | L2 | purpose of the conversation; brief and drafts out |
| `POST /v1/acq/deals/{id}/intent-drafts` | Draft a letter for human and legal review | L2 | term set id; draft and binding parts out |
| `POST /v1/acq/deals/{id}/offers` | Record an offer made or received | L5 attestation | direction, terms, date |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `acq.price_ceiling` | id, deal_id, version, amount, valuation_id, structure_id, direction, cause, approval_id, effective_at | `svc.acq.structuring` | confidential |
| `acq.negotiation_brief` | id, deal_id, ceiling_version, opening, expected, concessions, questions, state | `svc.acq.structuring` | confidential |
| `acq.offer` | id, deal_id, direction, term_set_id, headline, at, state, attested_by | `svc.acq.structuring` | confidential |
| `acq.intent_draft` | id, deal_id, term_set_id, version, binding_parts, counsel_review_id, state | `svc.acq.structuring` | confidential |

## 5. Brief coverage

"Develop proposed negotiation strategies based on" the eight below.

| Basis | Where it comes from | How it moves the strategy |
|---|---|---|
| Verified business valuation | [49](49-Business-Valuation.md), conservative scenario | Sets the opening and the reasons shown with it |
| Financial performance | Three years of verified statements | A falling year shortens the timetable and widens the holdback |
| Identified risks | Findings of diligence, each in dollars | Each becomes a term, a reduction or a reason to stop |
| Market conditions | Published multiples and time to close (`R-13`, `R-14`); how long this one has been listed | Supports patience. Never raises the ceiling |
| Seller objectives | What the seller has said, from the contact log; guesses marked | Orders the concessions |
| Financing constraints | The floors of [55](55-Acquisition-Financing.md) | What cannot be conceded |
| Alternative transactions | The next best case on file, and buying nothing ([73](73-Opportunity-Cost.md)) | The strength to stop |
| Maximum supportable purchase price | [55](55-Acquisition-Financing.md), at the lender's terms | Half of the ceiling's definition |

| The brief says | How it is held |
|---|---|
| Generate draft negotiation materials and letters of intent for human and legal review. | Sections 3.2 to 3.5. No draft is ready without the counsel record of [57](57-Investor-Discovery.md) |
| No autonomous execution of legally binding agreements. | Section 6. No function signs, sends or accepts |

## 6. Controls and authorization

| Act | Level | Note |
|---|---|---|
| Compute the range; prepare a brief; draft a letter | L2 | Confidential; read only by a tier the owner accepted (`OD-12`) |
| Lower the ceiling | L3 | Automatic when a finding lands |
| Raise the ceiling | L5 | The five conditions of section 3.1 |
| Speak, offer, accept, counter, sign | L5 | The owner, outside the platform. Letters of intent and binding agreements are protected ([86](86-Autonomy-Authorization.md)) |

If verification is incomplete the ceiling uses what is verified. If the
valuation cannot run there is no ceiling, and no letter can be drafted.

## 7. Cost and value

One brief is about a quarter of a dollar of model use ([12](12-Strategic-Intelligence.md),
section 7). Its value is one unprepared concession avoided, priced in
section 3.3. **Stop condition**: if the outcome of five real negotiations
falls outside the prepared range more often than inside it, the range method
goes back to 49. If the owner does not read the briefs, they stop.

## 8. Validation

- To write; none exists or has run. The rival-bid test is in 12.
  `the_ceiling_is_the_lower_of_worth_and_support`,
  `the_ceiling_cannot_rise_while_an_offer_is_open`,
  `no_model_principal_can_write_a_ceiling`,
  `a_factual_sentence_without_a_record_stops_the_draft`,
  `the_ceiling_never_appears_in_a_draft_for_the_other_side`,
  `a_letter_without_a_counsel_review_is_never_ready`.
- Mutation: take the higher of the two prices, and the first must fail.
- Measures: outcomes inside the range; concessions made that were not on the
  list; price paid against the ceiling on the day the first offer was made.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| The owner raises the ceiling to save a deal | Overpayment (`F15`) decided under pressure | No rise with an offer open; a day's delay; a written cause |
| Sunk diligence cost argues for closing (`F13`) | A bad purchase to rescue a small loss | Money spent is logged as pressure and is not an input |
| The brief leaks (`F33`) | The other side knows the most the owner would pay | The amount is in one table, in no event and in no outgoing draft |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-272 | Does the owner accept that the ceiling cannot rise while an offer is open, even if a deal is lost by a small amount? | Owner | Phase 7 |
| Q-273 | Which parts of a letter of intent would bind where the owner is, and what length of exclusivity is usual at this size? | Counsel | Phase 7 |
| Q-274 | Will the owner record each offer and answer on the day? Neither the ceiling rule nor the scoring works without it | Owner | Phase 7 |
