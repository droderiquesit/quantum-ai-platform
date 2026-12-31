# 65 — Roll-Up Strategies

How a company already owned finds companies worth adding, and the conditions
under which adding them is refused. The combined case, the failing scenarios
and the synergy rule are in [64](64-Mergers-and-Acquisitions.md); growing
without buying is in [63](63-Business-Scaling.md); the funnel and its screens
are in [46](46-Business-Acquisition-Engine.md).

## 1. Verdict

- **A roll-up is refused unless each purchase would be worth making with no
  resale in mind.** The usual case for one is arithmetic: buy small companies
  at a low multiple, and call the group worth a higher one. Here that gain
  is counted at zero.
- **At the median the arithmetic does not even begin.** The 5.8 multiple was
  observed for businesses of 5 to 50 million dollars (`R-14`). It takes six
  median businesses to enter that band, and their loans carry 2,273,328
  dollars of personal guarantees [E, section 3.3].
- **One add-on at a time, through the same screens as the first purchase.**
  Owning a company in the sector is not a reason to relax one.
- **Add-ons wait for Phase 20; a declared roll-up waits for more.** Class
  `DEFER`, priority `PX`. An add-on is Version B, once one company is owned
  and stable. A roll-up as a strategy is Version C, after a second company
  has been joined and a year has passed.
- **Do not build** a second pipeline, a sector map or a target score.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| A flag on a small company that could be added to a larger one being pursued | [48](48-Business-Discovery.md), section 5.5 | DOCUMENTED | The only trace of add-ons in the design until now |
| The funnel, its screens and its dead reasons | [46](46-Business-Acquisition-Engine.md) | DOCUMENTED | Reused whole |
| An add-on, a bolt-on or a roll-up of companies, in code | — | Absent | "Roll up" in the code means adding scores or ledger lines [V, search of every tracked file outside this folder] |

## 3. Design

### 3.1 The add-on pipeline

"Create an acquisition pipeline for strategic add-on opportunities." It is
the existing funnel with one more thesis, one more gate and a limit of one.

```mermaid
flowchart TB
    OC{"Owned company ready? Five tests of 63"} -->|"no"| W["No search is run"]
    OC -->|"yes"| TH["Add-on thesis: what the company lacks, and why a contract cannot supply it"]
    TH --> CA["Candidates, by the rules of 48"]
    CA --> SC["The same hard screens as the first purchase"]
    SC --> RF{"Any of the ten refusals?"}
    RF -->|"yes"| DEAD["Refused, with the number"]
    RF -->|"no"| CC["Combined case in 64, synergies at zero"]
    CC --> ME["One memo, challenged"]
    ME --> OW["The owner: every approach is an L5 act"]
```

The best source costs nothing. The owned company's customers, suppliers and
staff know who is good, who is tired and who is retiring (`Q-281`). The
company's manager asks. The platform keeps the list.

### 3.2 The ten refusals

Any one stops the case. Each is a comparison in code and none is a weight.

| # | Refused when | Read from |
|---|---|---|
| 1 | The owned company was under its plan in either of the last two quarters | Its monthly closes ([62](62-Portfolio-Company-Operations.md)) |
| 2 | The last add-on is not finished: a scenario of 64 is still open | The combination record |
| 3 | The case clears the hurdle only with a higher multiple at sale | The case run again at the multiple paid |
| 4 | The case clears it only with a synergy | Layer 2 of [64](64-Mergers-and-Acquisitions.md) |
| 5 | No named person has the time to join the companies, or it is the person who runs both | The management row of 64 |
| 6 | All guarantees together pass the owner's cap (`EL-06`, `OD-02`) | [42](42-Financial-Risk.md) |
| 7 | The group cannot cover its debt in the failed scenario (`EL-05`) | [42](42-Financial-Risk.md) |
| 8 | One customer would pass the concentration limit (`EL-09`) once the two lists are joined | The customer row of 64 |
| 9 | A contract would give the same benefit: a supply agreement, a licence, a referral fee | The thesis itself |
| 10 | The plan needs a buyer for the whole group to exist | The thesis itself |

Number 9 is the one most often skipped [A]. Owning is the dearest way to
obtain something a contract can provide.

### 3.3 The arithmetic, shown so that it can be refused

Copies of the median business (`R-13`), bought at 2.7 times earnings with
the base structure of [55](55-Acquisition-Financing.md). All [E].

| | One | Three | Six |
|---|---|---|---|
| Earnings | 155,921 | 467,763 | 935,526 |
| Paid, at 2.7 times | 420,987 | 1,262,960 | 2,525,920 |
| Claimed value, at 5.8 times | 904,342 | 2,713,025 | 5,426,051 |
| Inside the band where 5.8 was observed? | No | No | Just |
| Personal guarantees, added | 378,888 | 1,136,664 | 2,273,328 |
| **Gain this platform counts** | **0** | **0** | **0** |

The claimed gain at six is 2,900,131 dollars. It assumes no central manager,
no integration cost, no lost customer and a buyer on the day. It is a price
the group has not been offered.

**Each seller was also doing a job, and somebody must be paid to do it.** At
83,337 dollars a year for each business the whole claimed gain is gone [E]:
that pay times 5.8 is the difference between the two prices of one business.
The first review found the same with other numbers. Four companies showed a
gain of 1,144,000 dollars, and a loss of 348,000 once managers were paid
([its page](../blueprint-v4/65-Roll-Up-Strategies.md)). So the question to
settle first is a practical one: can one manager run two of these?

**The lending rules make a second purchase easier, and no safer.** A company
held for two full fiscal years that buys all of another in its own four-digit
industry group needs cover of 1.15 and not 1.25, and the lender may ask for no
cash (`R-58`, `R-59`). The median business then passes at 448,485 dollars and
not at 412,606 ([55](55-Acquisition-Financing.md), table 8). None of the ten
refusals moves: every guarantee still adds up, and less cover means more debt
on the same earnings. What it does change is the first search. A sound company
in a trade where others like it come up for sale is worth more than the same
company in a trade with no neighbours, so the thesis of
[47](47-Deal-Origination.md) asks.

### 3.4 Versions

| Version | What is added |
|---|---|
| B | One add-on at a time from one thesis, with the ten refusals |
| C | A declared roll-up, only if the first add-on met its Layer 2 case for a year; a line of credit for several purchases ([55](55-Acquisition-Financing.md)) is then modelled, never assumed |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.acq.add-on-assessed.v1` | `svc.acq.screening` | add-on id, company id, candidate or deal id, kind, refusals fired, combination id | `svc.acq.pipeline`, `svc.risk.challenge` |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/acq/add-ons` | The list for one owned company, with refusals | L1 | company and state filters |
| `POST /v1/acq/add-ons` | Assess one candidate as an add-on | L2 | company, candidate or deal, kind; refusals out |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `acq.add_on` | id, company_id, candidate_or_deal_ref, kind, contract_alternative, refusals, combination_id, state | `svc.acq.screening` | confidential |

Candidates, deals and theses stay in the records of
[47](47-Deal-Origination.md) and [48](48-Business-Discovery.md).

## 5. Brief coverage

The four kinds of value, of the brief's eleven, that mean buying a company.
The other seven are in [63](63-Business-Scaling.md).

| Kind | What it must prove first | Where candidates come from | The usual mistake [A] |
|---|---|---|---|
| Horizontal acquisitions | One function can really be shared, tried for two closes | Firms the owned company's customers also call | Buying more of the same weakness |
| Vertical integration | The supplier or channel is the constraint today, and a contract was tried | The company's own supplier list | The new subsidiary loses its other customers, who are now competitors |
| Technology acquisitions | It already works inside the owned company under a trial licence | Tools the company pays for | Buying the code without the person who keeps it running |
| Intellectual property acquisitions | Clear title, and somebody who pays for it now ([53](53-Technology-Due-Diligence.md), [54](54-Legal-Due-Diligence.md)) | The owners of what the company licenses; public registers | Value that ends on a date or in a dispute |

## 6. Controls and authorization

| Act | Level | Note |
|---|---|---|
| Hold an add-on thesis; assess candidates; run the refusals | L2 | One open thesis per owned company |
| Override a refusal | Not available | A refusal is lifted by changing the fact behind it |
| Ask staff, customers or suppliers about a candidate | The company's manager or the owner | The platform contacts nobody |
| Approach, offer, sign, borrow | L5 | The rules of the first purchase, unchanged ([86](86-Autonomy-Authorization.md)) |

On a first purchase the owner may override a screen with a recorded reason
([46](46-Business-Acquisition-Engine.md)). These ten have no override,
because by then two sets of employees and two loans depend on the answer.

## 7. Cost and value

Marginal cost is one more thesis in a funnel that already runs. The value is
the pipeline of refusals: a sector story ends in a number before it reaches
an adviser. **Stop condition**: the owned company falls under its plan, or
two add-ons in a row are refused for the same reason. The thesis is then
retired, not adjusted.

## 8. Validation

- To write; none exists or has run:
  `an_add_on_passes_the_same_hard_screens_as_a_first_purchase`,
  `a_case_that_needs_a_higher_multiple_at_sale_is_refused`,
  `no_principal_can_override_an_add_on_refusal`,
  `a_second_add_on_cannot_open_while_one_is_unfinished`,
  `guarantees_are_added_across_the_group_before_the_cap_is_read`.
- Mutations: run test 3 of the refusals at the claimed multiple, and the
  second must fail; read the cap per company, and the fifth must fail.
- Measure: refusals by number, and add-ons at or above their Layer 2 case
  after a year.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| Buying becomes the business | The owned companies are neglected while the next is chased | Refusals 1, 2 and 5 |
| Each purchase is sound and the sum is not (`F11`, `F17`) | One recession meets every loan at once | Refusals 6 and 7 read the group, not the deal |
| The sector is crowded with other consolidators | Prices rise until only the story pays | Refusal 3; the walk-away of [59](59-Negotiation-Intelligence.md) |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-280 | Does the owner want to run several companies at all, or is one good one enough? | Owner | Phase 20 |
| Q-281 | Whom do the owned company's customers and suppliers name as good, tired or retiring? | The company's manager, asked by the owner | Phase 20 |
| Q-282 | At what size, in the target sector, would competition or licensing law need a review before an add-on? | Counsel | Phase 20 |
