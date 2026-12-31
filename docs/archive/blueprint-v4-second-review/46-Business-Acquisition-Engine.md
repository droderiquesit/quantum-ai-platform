# 46 — Business Acquisition Engine

How one case moves from a line in an alert mail to a decision, what kills it
on the way, and what the owner is shown. The plane it runs in is
[45](45-Private-Equity-Architecture.md); the sources that feed it are in
[48](48-Business-Discovery.md).

## 1. Verdict

- **The engine is a funnel whose main output is rejections with reasons.**
  It continuously identifies companies available for acquisition and
  determines whether purchasing, improving, operating and scaling them could
  generate attractive risk-adjusted returns. For almost every case the
  answer is no, and the reason is the product: it trains the screens and it
  is what the owner reads. Class `ADD`, priority `P1`.
- **Screens are deterministic and cheap; reading is expensive and late.** A
  case costs nothing until it passes the screens that need no model. Model
  spend starts at documents.
- **Ten stages, and software moves a case through only the first four.**
  From the fifth stage every transition follows something the owner did
  outside the platform and is entered as an attestation.
- **A dead case is never deleted.** It keeps its reason, and is reopened
  when the reason changes: the price drops, the rate falls, a rule changes.
  This is v14.0's "test, double, kill" rule applied to deals.
- **Do not automate the middle of the funnel first.** Version A builds
  intake, screens, the model and the memo. Diligence tooling waits for the
  first case that reaches it.

## 2. What exists today

One stage exists: the screen in `backend/crates/services/qip-private-markets`,
on figures typed into a file ([49](49-Business-Valuation.md)). There is no case,
no state and no memo. What the engine reuses:

| Reused | Path | For |
|---|---|---|
| The universal event envelope and hash chain | `backend/crates/libs/qip-events` | Every stage change is a chained record |
| Entity resolution | `backend/crates/services/qip-entity-resolution` | One company from many listings |
| Evidence records | `backend/crates/libs/qip-evidence` | The provenance of every number |
| Decimal money | `backend/crates/libs/qip-financial` | Every figure |
| The cost router's rationale record | `backend/crates/services/qip-cost-router` | Why a case earned a more expensive model |

## 3. Design

### 3.1 The stages of a case

```mermaid
stateDiagram-v2
    [*] --> Seen: a listing or candidate arrives
    Seen --> Screened: passes the hard screens
    Seen --> Dead: fails a hard screen
    Screened --> Modelled: valuation and financing computed
    Screened --> Dead
    Modelled --> OwnerReview: memo and challenge record issued
    Modelled --> Dead: no structure survives
    OwnerReview --> Dead: owner declines
    OwnerReview --> Engaged: owner made contact and attests it
    Engaged --> Diligence: owner signed a confidentiality agreement and received documents
    Engaged --> Dead
    Diligence --> Offer: owner issued a letter of intent, with counsel
    Diligence --> Dead: a finding kills it
    Offer --> Confirmatory: exclusivity agreed
    Offer --> Dead
    Confirmatory --> Closing: financing committed, documents agreed
    Confirmatory --> Dead
    Closing --> Owned: owner closed
    Closing --> Dead
    Dead --> Seen: the recorded reason no longer holds
    Owned --> [*]
```

| Stage | Who moves the case in | What it costs | Typical reason to die here |
|---|---|---|---|
| Seen | Software | Nothing | Outside geography, size or sector |
| Screened | Software | Nothing | Price against stated earnings is beyond any financeable multiple |
| Modelled | Software | Arithmetic; one model call if a listing must be read | No structure passes coverage and stress |
| Owner review | Software issues the memo; the owner decides | The owner's minutes | Not interesting; owner dependence; thesis mismatch |
| Engaged | The owner, attested | The owner's time | The seller will not share documents |
| Diligence | The owner, attested | Model spend on documents; advisers (`R-19`) | Earnings do not verify; a liability appears |
| Offer | The owner, with counsel | Counsel (`R-42`) | Price or terms |
| Confirmatory | The owner | Quality of earnings, legal, lender | A lender declines; a finding |
| Closing | The owner, counsel, the lender | Closing costs | Conditions not met |
| Owned | The owner | — | — |

### 3.2 The screens

Screens run in this order, cheapest and most decisive first. Each is a
function from a case to pass, fail or unknown. Unknown never passes
silently: it is listed in the memo as a question for the seller.

| # | Screen | Kind | Fails when |
|---|---|---|---|
| 1 | Lawful and ownable | Hard | The owner could not lawfully or practically own it (sector licence, jurisdiction, `OD-03`) |
| 2 | Profile fit | Hard | Outside every active criteria profile ([48](48-Business-Discovery.md)) |
| 3 | Financeable at the asking price | Hard | The asking multiple is above the largest that passes coverage at any rate on the grid ([55](55-Acquisition-Financing.md)) |
| 4 | Owner's pay | Hard | Stated earnings after debt leave less than the owner's stated need (`Q-29`) |
| 5 | Owner dependence | Soft | The listing says the owner is the business |
| 6 | Customer concentration | Soft | One customer is a large share of revenue, where stated |
| 7 | Earnings quality | Soft | Add-backs are a large share of stated earnings |
| 8 | Build instead | Soft | The same cash flow could be built for less than the price ([70](70-Business-Creation.md)) |
| 9 | Improvement room | Soft, positive | Recurring revenue, automation headroom, a clear constraint to lift |

A hard screen kills. A soft screen scores, and its weight is learned from
which cases the owner pursued and which later verified. Thresholds are
configuration the owner sets, never constants in code.

**Values to start from** [A], until the owner sets others (`OD-04`, `OD-05`).
They come from the first review, and the funnel's own evidence corrects them.
At these values a screen refuses, whatever the others score:

- nothing is left after a paid manager;
- one customer brings more than 35% of revenue without a long contract. The
  example for the screen on `main` is stricter, at 25% [V];
- revenue fell more than 15% in each of the last two years;
- the seller will not show tax returns or bank statements when they are due;
- the work depends on a skill or a licence that only the seller holds.

### 3.3 The decision memo

One page first, evidence behind it. The order is fixed so that enthusiasm
cannot reorder it:

1. **Recommendation**: pursue, watch or decline, and what would change it, in
   numbers: the highest price that still passes, the owner's pay, the rate and
   the fall in earnings at which the answer turns. For the median deal the
   first two are 412,606 dollars and 78,458 ([55](55-Acquisition-Financing.md)).
2. **Exposure**: buyer cash, guaranteed amount, cash left in the worst
   stress.
3. **Reasons not to do this deal.** At least three, from the challenger.
4. **The seventeen answers** of [45](45-Private-Equity-Architecture.md),
   each with its evidence class.
5. **What is not known**, as questions for the seller, ranked by how much
   the answer would move the value.
6. **Compared with doing nothing**: the return against the bill rate on the
   same cash ([73](73-Opportunity-Cost.md)).

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.acq.deal-screened.v1` | `svc.acq.screening` | deal id, screen results, verdict, profile | `svc.acq.pipeline` |
| `evt.acq.deal-reopened.v1` | `svc.acq.pipeline` | deal id, the dead reason, what changed | The command center |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `POST /v1/acq/deals/{id}/screen` | Run the screens | L2 | profile; results out |
| `GET /v1/acq/criteria` | Criteria profiles and thresholds | L1 | — |
| `PUT /v1/acq/criteria/{profile}` | Set a profile | L3 to tighten; the owner to define a new one | thresholds, reason |
| `GET /v1/acq/funnel` | Counts and conversion by stage and by dead reason | L1 | period |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `acq.criteria_profile` | name, thresholds, weights, set_by, set_at | `svc.acq.screening` | internal |
| `acq.screen_result` | deal_id, screen, verdict, value, threshold, evidence_ref | `svc.acq.screening` | confidential |
| `acq.dead_reason` | deal_id, reason_code, detail, reopen_condition | `svc.acq.pipeline` | confidential |

## 5. Brief coverage

Section 17 of the brief asks for a dedicated Private Equity, Mergers and
Acquisitions and Corporate Development Engine. This document is its
operating core; the brief's lists are answered as follows.

| The brief asks | Where |
|---|---|
| Continuously identify companies available for acquisition | Stage `Seen`; [48](48-Business-Discovery.md) |
| Determine whether purchasing, improving, operating and scaling could generate attractive risk-adjusted returns | Stages `Screened` to `OwnerReview`; the memo's sixth part |
| The twenty-two transaction types to support | [45](45-Private-Equity-Architecture.md) section 5.1 |
| The seventeen questions to answer | [45](45-Private-Equity-Architecture.md) section 5.2; the memo's fourth part |
| Evaluate domestically and internationally where appropriate | Screen 1; [45](45-Private-Equity-Architecture.md) section 3.3 |

The engine's three roles, in the brief's terms:

| Role | What the engine does for it |
|---|---|
| Private equity | Returns on equity under each structure, exit value ranges, and the comparison with doing nothing |
| Mergers and acquisitions | The case record, the model, the document set and the questions list that counsel and advisers work from |
| Corporate development | A standing thesis, a maintained pipeline, and a record of why each case died |

## 6. Controls and authorization

| Act | Level |
|---|---|
| Move a case between `Seen`, `Screened`, `Modelled` and `OwnerReview` | L2 |
| Tighten a threshold | L3 |
| Loosen a threshold or add a profile | The owner |
| Enter `Engaged` or any later stage | L5, by attestation only |
| Reopen a dead case | L2, with the changed reason recorded |

Financial controls: a per-case ceiling on model spend, raised only by the
owner; a quarterly ceiling on adviser spend from acquisition funding, never
from the platform's operating budget ([93](93-FinOps.md)).

## 7. Cost and value

| Stage | Unit cost | Driver |
|---|---|---|
| Seen to Modelled | Near zero | Arithmetic; small-tier reading of a listing where needed |
| Owner review | The owner's minutes | The number of memos; target a handful a month [A] |
| Diligence | About 9 dollars of model spend to read 2,000 pages twice [E] ([50](50-Financial-Due-Diligence.md) section 7), plus advisers at 5,000 to 50,000 dollars (`R-19`) | Document volume |

The funnel's conversion rates are unknown until it runs. They are reported
from the first month, and the number of memos the owner is asked to read is
capped so that the funnel cannot buy activity with the owner's attention.

## 8. Validation

- `a_hard_screen_failure_never_reaches_owner_review`,
  `an_unknown_screen_result_is_listed_as_a_question_not_a_pass`,
  `a_dead_case_keeps_its_reason_and_reopens_only_when_it_changes`,
  `the_memo_always_lists_reasons_not_to_proceed_before_the_answers`,
  `a_case_cannot_enter_engaged_without_an_owner_attestation`.
- Before the screens decide anything: thirty companies whose later history is
  public, with the outcome hidden, such as loans that failed and loans that
  were repaid. Rules that cannot tell them apart are not rules. It is weak
  evidence, because most listings leave no trace, and better than none.
- Calibration: each quarter, the cases the owner pursued are compared with
  the engine's ranking; a ranking no better than chance stops the scoring
  screens until they are refit.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| Thresholds drift looser to produce more memos | Worse deals reach the owner | Loosening is the owner's act; the challenger reviews thresholds quarterly |
| The same business arrives through several brokers | Duplicate work; a confused record | Entity resolution before `Seen` |
| A good business dies at a hard screen on a listing error | A missed deal | Dead cases reopen; the owner can override a screen with a recorded reason |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-34 | How many decision memos a month does the owner want to read? The funnel is sized to this number | Owner | Phase 3 |
| Q-35 | Which soft screens should be hard for this owner, for example owner dependence? | Owner (`OD-05`) | Phase 3 |
