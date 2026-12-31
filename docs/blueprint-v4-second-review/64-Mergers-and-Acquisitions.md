# 64 — Mergers and Acquisitions

How two companies are judged as one: the combined case, the ways of joining
them including the ways that fail, and the rule that keeps a synergy from
being counted twice. Readiness to grow is in [63](63-Business-Scaling.md);
finding and refusing add-ons is in [65](65-Roll-Up-Strategies.md); terms are
in [58](58-Transaction-Structuring.md); several entities under one owner are
in [67](67-Holding-Company-Management.md).

## 1. Verdict

- **Decide on a combination with every synergy at zero.** If it does not
  clear the hurdle that way it is refused, however good the story. Class
  `DEFER`, priority `PX`, Version B, entered in Phase 20 when one company is
  owned and stable.
- **Two sound purchases do not make a safer one.** Two median businesses
  together leave 31,674 dollars a year against 757,776 of personal
  guarantees. If joining costs the second a fifth of its earnings, 490
  dollars of that is left [E, section 3.2].
- **The cost of joining comes early and is almost certain. The gain comes
  late and is doubtful** [A]. A case with no integration cost cannot be
  recommended.
- **A synergy is a change in the books, not a sentence in a memo.** It counts
  once, in one line of one company's accounts, after someone other than its
  proposer has measured it.
- **Do not build** a synergy estimator, a score for cultural fit or an
  integration project tool.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| A combined case, an integration cost, a synergy | — | Absent | A search of every tracked file outside this folder finds neither "synergy" nor "integration cost" [V] |
| A breakdown that must add up exactly, with no "other" line | `backend/crates/services/qip-learning-engine/src/attribution.rs`; ADR 0007, accepted | IMPLEMENTED, TESTED | Written for investment returns. Section 3.4 applies the same rule to synergies |
| The challenger's question on inflated synergies | [85](85-Independent-Challenge.md), section 5 | DOCUMENTED | Owner, date, cost, no double counting. This document supplies the ledger it reads |

## 3. Design

### 3.1 Four layers, decided on the third

```mermaid
flowchart TB
    A["Layer 0: each company alone, verified figures"] --> B["Layer 1: added together, overlaps removed"]
    B --> C["Layer 2: less the cost of joining and the loss in the failed scenario"]
    C --> D{"Clears the hurdle of 73 and the limits of 42?"}
    D -->|"no"| X["Refused, with the layer named"]
    D -->|"yes"| O["Memo, challenge, the owner"]
    O --> L["Layer 3: synergies, as the books later show them"]
    L --> R["Reported each quarter. Never used to approve"]
```

Layer 1 is less than the sum. Sales to each other vanish, a customer of both
is one customer, and the second company needs a manager the owner was not
paying before.

### 3.2 Two median businesses, joined

Two copies of the median deal of [55](55-Acquisition-Financing.md) at a 10%
rate, before the programme's own fee. The owner runs the first for 80,000 dollars; a manager runs the second
for the same pay [A]. All [E].

| The second company's earnings after joining | Cash left from both | Coverage of both loans |
|---|---|---|
| As verified | 31,674 | 1.26x |
| 10% lower | 16,082 | 1.13x |
| 20% lower | 490 | 1.00x |
| 30% lower | -15,102 | 0.87x |

No integration cost is in the table, because no figure for companies of this
size was found (`Q-279`). The fee is left out too, and it is higher for two:
loans approved within ninety days of each other count as one, so the pair
pays 19,892 dollars and not 17,050 (`R-56`) [E]. The truth is therefore worse
than the table. The
first business did nothing wrong in any row.

### 3.3 Scenarios for joining

"Develop alternative integration scenarios." "Include unsuccessful
integration scenarios." Each case carries at least three: kept apart, the
intended way, and one that fails. The failing one is priced, and the group
must survive it without new money.

| Scenario | Kind | What is done or happens | What it costs | Seen early by |
|---|---|---|---|---|
| Kept apart | Alternative | Shared reporting and nothing else | A second manager; no savings. The baseline the others must beat | — |
| Back office joined | Alternative | Books, payroll, purchasing | A new system and two closes run twice | Closes that slip |
| Fully joined | Alternative | One name, one system, one team | All of that, plus notices, contracts and customers unsettled | Repeat orders from the second company's customers |
| Stalled halfway | **Unsuccessful** | Joining stops after the first trouble | Both systems and both teams, for as long as it lasts | Two missed milestones |
| People leave | **Unsuccessful** | The seller or a key person goes and customers follow (`F24`, `F25`) | Priced at the 20% row above, or worse [A] | Resignations; calls not returned |
| Undone | **Unsuccessful** | The second company is sold or closed | After a year, with earnings a fifth lower, the sale leaves 52,536 dollars still owed ([68](68-Exit-Strategies.md), section 3.2) [E] | Two quarters under its own plan |

A stalled joining gets one month and one decision: finish it or go back.
Remaining halfway is the most expensive way to be undecided.

### 3.4 One synergy, counted once

```mermaid
stateDiagram-v2
    [*] --> Claimed: somebody says it
    Claimed --> Owned: an owner, a date, a cost and a baseline
    Owned --> Measured: two quarters of books show it
    Owned --> Struck: the date passes without it
    Measured --> Counted: the key is unique and the lines add up
    Measured --> Struck: it is already booked elsewhere
    Counted --> [*]
    Struck --> [*]
```

1. **One key.** Company, account line, period and cause. A second entry with
   the same key is refused.
2. **One home.** An effect recorded as an initiative of
   [60](60-Business-Transformation.md) cannot also be a synergy, and neither
   can one already in the upside case of [49](49-Business-Valuation.md).
3. **Never in the price.** Paying for a synergy gives it to the seller.
4. **Net, in cash, after the cost to achieve it.** A saved salary counts
   when the last severance is paid.
5. **The lines add up to the change in the books.** A difference is an error
   to find, never a rounding line. That is the rule of ADR 0007.
6. **Revenue synergies stay at zero in every forecast.** They are the easiest
   to claim and the hardest to separate from growth that was coming anyway.

### 3.5 Versions

| Version | What is added |
|---|---|
| B | One combined case at a time, three scenarios, the synergy ledger filled from two sets of books |
| C | Several companies on one ledger; services shared between entities ([67](67-Holding-Company-Management.md)) |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.acq.combination-evaluated.v1` | `svc.acq.valuation` | combination id, company ids, layer results, scenarios priced, limits passed and failed | `svc.risk.challenge`, `svc.acq.pipeline` |
| `evt.ops.synergy-decided.v1` | `svc.ops.transformation` | synergy id, key, counted or struck, amount, reason, measured by | `svc.risk.challenge`, `svc.ops.holdco` |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `POST /v1/acq/combinations` | Evaluate two companies as one | L2 | company, deal, scenarios; layers and refusals out |
| `GET /v1/acq/combinations/{id}` | One case with its layers and scenarios | L1 | — |
| `GET /v1/ops/synergies` | The ledger, with state and evidence | L1 | company, period and state filters |
| `POST /v1/ops/synergies/{id}/measurements` | Record what the books show | L2, by a principal that did not propose it | period, amount, book references |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `acq.combination` | id, company_id, deal_id, layer, measure, value, overlap_removed, verdict | `svc.acq.valuation` | confidential |
| `acq.integration_scenario` | id, combination_id, kind, cost, loss, early_signs, survivable, response | `svc.acq.valuation` | confidential |
| `ops.synergy` | id, company_id, account_line, period, cause, owner_role, due_on, cost_to_achieve, baseline_ref, amount, state, measured_by | `svc.ops.transformation` | confidential |

## 5. Brief coverage

"For each potential combination evaluate" these sixteen. `Layer` is where
the item enters section 3.1.

| Item | How it is evaluated | Layer | The usual mistake [A] |
|---|---|---|---|
| Combined revenue | Both, less sales to each other and customers in both lists | 1 | Adding two totals |
| Combined EBITDA | Verified earnings on one definition, after a real manager's pay for the second | 1 | Adding one company's adjusted figure to the other's plain one |
| Cash flow | After pay, debt, tax and equipment, by month for two years | 1 | Annual figures that hide the worst month |
| Financing capacity | The rules of [55](55-Acquisition-Financing.md) on both together; the first lender's consent (`Q-277`) | 1 | Expecting the second loan to be like the first |
| Integration expenses | A list with a quote for each: systems, double running, notices, advisers, the owner's hours ([73](73-Opportunity-Cost.md)) | 2 | One round number |
| Management requirements | Who runs each company in year one, and who does the joining | 1 | The owner, three times |
| Customer overlap | The two lists matched as entities, with revenue for each match | 1 | Read as growth |
| Customer concentration | The largest customers of the joined list against `EL-09` | 1 | Two modest shares that are one large customer |
| Operational compatibility | Hours, sites, seasons, suppliers and promises, side by side | 2 | The same sector taken for the same work |
| Technology compatibility | Systems, formats and contract end dates; what must move ([53](53-Technology-Due-Diligence.md)) | 2 | Migration assumed to be free |
| Cultural compatibility | Questions for a visit: who decides, how mistakes are treated, pay, leavers in two years. Written down, never scored | 2, through people leaving | A number |
| Regulatory considerations | Licences per place, notices, competition questions for counsel | 2 | Found after signing |
| Revenue synergies | Listed with an owner and a date, at zero | 3 | In the price |
| Cost synergies | Listed net of cost, counted when the books show them | 3 | Counted gross, or twice |
| Integration risks | The unsuccessful rows of section 3.3, in dollars | 2 | Listed and not priced |
| Potential enterprise value | The rule of [49](49-Business-Valuation.md) for the two together, at the multiple of their real size | 2 | The multiple of the next size up ([65](65-Roll-Up-Strategies.md)) |

"Prevent double counting of synergies." is section 3.4.

## 6. Controls and authorization

| Act | Level | Note |
|---|---|---|
| Evaluate a combination; price scenarios; keep the ledger | L2 | From books and a data room, read only |
| Count a synergy | L2, by someone other than its proposer | `BP4-D17` |
| Buy, merge or close a company; guarantee a second loan; move or dismiss staff; give notice to customers | L5 | The owner, with counsel ([86](86-Autonomy-Authorization.md)) |

If one company's books are late, the combined case is shown as incomplete
and is not decided.

## 7. Cost and value

The analysis is arithmetic on two sets of books, plus a few model calls on a
data room. Joining is the real cost, and it is unknown. The value is the
combination that is refused. **Stop condition**: no combination is evaluated
while the owned company is under its plan. If the first one ends a year
below its Layer 2 figure, there is no second until the reason is written
down and challenged.

## 8. Validation

- To write; none exists or has run:
  `a_combination_is_decided_with_every_synergy_at_zero`,
  `a_case_without_an_integration_cost_cannot_be_recommended`,
  `every_case_carries_an_unsuccessful_scenario`,
  `two_entries_with_the_same_synergy_key_are_refused`,
  `an_initiative_cannot_also_be_a_synergy`,
  `the_proposer_of_a_synergy_cannot_measure_it`.
- Mutations: let Layer 3 reach the verdict, and the first must fail; drop the
  period from the key, and a synergy booked twice must be caught by the
  adding-up rule instead.
- Measures: integration cost against its list; the second company's earnings
  against its own plan; synergies counted against synergies claimed.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| A second loan stands on the first company's cash | One failure takes both | The failed scenario is priced on the group, with all guarantees added |
| Joining takes the owner away from the first company (`F85`) | The business that worked declines | Who does the joining is named before the offer |
| Growth that was coming anyway is booked as a synergy | The next purchase is approved on a false record | A baseline before closing; revenue synergies at zero |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-277 | Does the first loan agreement permit a second purchase or a second loan, and on what terms? | The lender's agreement, read by counsel | Phase 20 |
| Q-278 | Who measures a synergy when one person owns both companies? | Owner, with the accountant | Phase 20 |
| Q-279 | What did joining two companies of this size cost, and how much business was lost? No source in this review says | Owners who have done it, asked by the owner; an accountant | Phase 20 |
