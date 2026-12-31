# 56 — Lender Discovery

Who might lend on a purchase, what they publish about when they lend, and
the package a lender would have to read. What a structure costs and which
rules it meets is in [55](55-Acquisition-Financing.md); people who invest
rather than lend are in [57](57-Investor-Discovery.md); the counterparty
record and the contact log are in [47](47-Deal-Origination.md).

## 1. Verdict

- **Ten current profiles beat a directory of a thousand.** One first-time
  buyer will deal with a handful of local lenders, and with the brokers and
  accountants who know them [A]. Twenty profiles read again every ninety
  days cost about forty hours a year at half an hour each [E, from an
  assumed half hour], so the registry stops at twenty. Class `ADD`, priority
  `P2`, Phase 7.
- **Matching is a comparison, never a prediction.** Each criterion a lender
  publishes is compared with a verified fact of the deal, in code. The
  answer is fits, does not fit or unknown. The platform states no chance of
  approval, because it has no lending outcomes to learn one from (`R-41`).
- **Expect "unknown" to be the commonest answer.** Small lenders publish
  little [A]. The unknowns are the owner's agenda for the call.
- **Do not build** a scraper of lender sites, a rate-comparison service, an
  approval-odds model, or anything that fills in a form.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| A register of business lenders, a lending criterion, a loan application | — | Absent | A search of the code, scripts, portal and infrastructure finds none of these terms [V]. "Lender" in the code is a party to a loan of securities or, in the deal screen, the source of a rate |
| A drafting adapter whose one effect is to add a draft to an internal outbox on the hash-chained log | `backend/crates/services/qip-agency/src/outbox.rs` | IMPLEMENTED, TESTED | "It calls no outside system and holds no credential" [V]. The pattern to copy; the crate itself is `DEFER` and not linked in Version A ([106](106-Repository-Structure.md)) |
| Checks on a draft before a person sees it: factual support, provenance, audience, jurisdiction, deceptive method | `backend/crates/services/qip-agency/src/conduct_brain.rs` | IMPLEMENTED, TESTED, shadow form only | Section 3.3 starts from this list |
| The rule that no adapter publishes, sends or deploys on an agent's initiative | ADR 0114, decision D8, accepted 2026-10-11; the owner's ruling on outreach of 2026-10-31 | DOCUMENTED | "A person sends what an agent drafts" [V]. This document allows nothing beyond it |

## 3. Design

### 3.1 A profile and its age

A lender enters the shared register of [47](47-Deal-Origination.md) as an
organization. This document adds its profile, criterion by criterion: a
lead, verified, stale or withdrawn.

1. **Only a verified profile is matched.** After ninety days, the limit
   [55](55-Acquisition-Financing.md) sets for programme rules, it is stale
   and leaves the list. The list says so.
2. **Three kinds of source count**: a term sheet the lender gave the owner,
   a conversation the owner attests, a page the lender publishes. A
   directory or a model's memory can supply a name and nothing else.
3. **An unpublished criterion is `unknown`.** It is never filled in from
   what lenders of that kind usually do.
4. **Names come from people first**: the owner's bank, the accountant, a
   broker. The lending programme also runs a public referral service [A];
   using it hands over the owner's details, so it is the owner's act.

### 3.2 Matching

```mermaid
flowchart TB
    D["Deal: verified facts from 49, structure from 55"] --> C["Compare criterion by criterion"]
    P["Profiles in state Verified"] --> C
    E["Owner's eligibility: derived values only"] --> C
    C --> H{"Does a hard criterion fail?"}
    H -->|"yes"| N["Does not fit: the criterion is named and kept"]
    H -->|"no"| U{"Is a hard criterion unknown?"}
    U -->|"yes"| Q["Cannot be judged: the question to ask is written"]
    U -->|"no"| F["Fits what is published"]
    Q --> L["List for the owner, with sources and dates"]
    F --> L
```

- An unverified deal fact cannot satisfy anything. It gives `unknown`.
- The list is ordered by hard criteria met on evidence, then fewest
  unknowns, then latest check. The rule is printed on the list. It says whom
  to read about first and is not a score.
- A lender may define cash flow and owner's pay differently from 55 [A].
  Until its definition is known, the coverage comparison is provisional.

### 3.3 The package

A package is a folder of drafts for one deal, built from stored records.

1. **One deal has one set of numbers.** No lender gets different figures.
2. **Every figure is a reference** that prints its source document and page.
3. **History and projection never share a page.** Only history supports
   coverage under the programme (`R-58`).
4. **An unknown prints as unknown**, and the package stays incomplete while
   one remains. Every page says it is a draft that has not been submitted.
5. **The owner's own papers are not in it.** A lender will ask for tax
   returns, a statement of net worth and a credit check [A]. The package
   lists what to bring; the owner adds it outside the platform (`OD-03`).
6. **The lender orders its own valuation** (`R-60`). One made for the buyer or
   the seller may not be used, so the platform's range is never offered as one.

Six facts are asked before any lender is called, because each can end the
conversation:

| Asked first | Why |
|---|---|
| Is every owner a citizen or national who lives in the country? | One who is not ends the loan, however small the share (`R-63`) |
| Could the buyer, a spouse or an ordinary bank pay for it? | Then the programme is closed to them (`R-64`) |
| What does the last full fiscal year show, and the one before? | Nothing later and nothing planned counts (`R-58`) |
| Who runs the business each day, and what have they done in this trade? | The lender must write it down (`R-64`). "Software will" is not an answer |
| Will the seller leave, with no share, no job and no payment tied to results? | Otherwise it is another kind of loan, or none (`R-61`) |
| Does it live on rent, on lending or on investments? | Such a business is not eligible (`R-64`) |

### 3.4 Worked example: a schedule that balances and is wrong

The base structure of [55](55-Acquisition-Financing.md), table 1, as a
lender would see it. It is a median, not a real business.

| Line | Dollars | Basis |
|---|---|---|
| Sources: senior loan 378,888 and buyer's cash 42,099 | **420,987** | 55, table 1 [E] |
| Use: purchase price | 420,987 | 55, table 1 [E] |
| Use: the programme's fee on that loan | 8,525 | `R-56` [E] |
| Use: quality-of-earnings report | 8,000 to 30,000 | `R-19`, the commonest range |
| Use: the lender's own fees; legal and closing costs; cash needed on day one | unknown, three times | `R-40`, `R-42` [U]; diligence |
| **Total uses** | **437,512 to 459,512, and more** | [E] |

Sources equal the price, so the schedule looks finished. Paid in cash, the fee
and the report together add 39% to 92% to what is asked of the buyer [E]. Both
may go into the loan instead (`R-65`), which takes the deal under the lender's
floor by the fee alone (55, table 7). The programme does not require the
report at this price (`R-60`). The platform still wants it, because
unverified earnings move the value most ([49](49-Business-Valuation.md)).

**Versions.** A: at most twenty profiles, matching in code and the drafts of
section 5.3. B: a real term sheet read into typed fields and scored against
what 55 predicted. C: private credit, several facilities per company, and a
person whose job is lender relations.

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.acq.provider-verified.v1` | `svc.acq.relationships` | provider id, criteria checked and changed, source references, checked at, checked by | `svc.acq.financing`, the digest |
| `evt.acq.provider-matched.v1` | `svc.acq.relationships` | deal id, provider id, profile version, verdict, criteria met, failed and unknown | `svc.acq.pipeline`, the memo |
| `evt.acq.package-drafted.v1` | `svc.acq.financing` | package id, deal id, structure id, drafts included, unknowns remaining, review state | `svc.risk.challenge`, the approvals inbox |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/acq/providers` | Profiles with their age and state | L1 | role and state filters |
| `POST /v1/acq/providers/{id}/verifications` | Record that criteria were checked at source | L2; a conversation needs the owner's attestation | criteria, source references, date |
| `GET /v1/acq/deals/{id}/provider-matches` | The match list for one deal | L1 | role filter; verdicts, unknowns and sources out |
| `POST /v1/acq/deals/{id}/packages` | Draft a package from stored records | L2 | structure id, drafts wanted; drafts and unknowns out |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `acq.provider_profile` | id, counterparty_id, version, criterion, value, hard, source_ref, verified_at, state | `svc.acq.relationships` | internal |
| `acq.provider_match` | id, deal_id, provider_id, profile_version, verdict, met, failed, unknown, computed_at | `svc.acq.relationships` | confidential |
| `acq.package` | id, deal_id, structure_id, drafts, unknowns, figures_digest, review_state, reviewed_by_role | `svc.acq.financing` | confidential |

## 5. Brief coverage

"Develop a capability to identify potential financing partners appropriate
for each opportunity." "Match financing providers to acquisition
opportunities." Both are section 3.2: one comparison in code, for lenders and
for the investors of [57](57-Investor-Discovery.md).

### 5.1 The four kinds that lend

General knowledge of the field [A]. The profile, not this table, decides.

| The brief's kind | What tends to matter to it | Fit for this owner | Version |
|---|---|---|---|
| Commercial banks | Collateral, a relationship, years of statements, more equity | Poor for a first purchase; better once a company is owned | B |
| Community banks | Location, a sector it knows, deposits moved to it | Good for a local business, usually through an introduction | A |
| SBA lenders | The programme's rules (`R-08`, `R-56`, `R-58` to `R-65`) and its own, which may be stricter | The base case of 55, if `OD-02` permits a guarantee and eligibility holds (`R-63`, `R-64`) | A |
| Private credit funds | Earnings of several million dollars, covenants, fees | None for a small deal; possible in the ten-million-dollar profile | C |

### 5.2 The fourteen fields

"Maintain a financing provider registry containing" these fields.

| Field | What is stored | Use in matching |
|---|---|---|
| Organization | Legal and trading name, held once in the register of 47 | Identity |
| Public contact information | A business line, desk or address the lender publishes. A named officer only after the owner has met them | None |
| Investment focus | The purposes it funds: change of ownership, equipment, property, working capital | Hard |
| Geographic restrictions | Areas it serves | Hard |
| Industry preferences | Preferred and excluded industries, separately | Excluded is hard, preferred is soft |
| Transaction size | Smallest and largest loan; the programme's cap beside it (`R-08`) | Hard |
| Minimum financial requirements | Coverage, years of statements, any credit condition as a yes or no | Hard. The owner's score is never stored |
| Typical financing structure | Share of price, term, amortization, treatment of a seller note | Soft, compared with the structure in 55 |
| Participation requirements | Guarantee, buyer's cash, collateral with the owner's property in it (`R-62`), insurance, accounts to be moved | Hard where it meets a limit set in `OD-02`, otherwise soft |
| Published lending criteria | The text as read, its address and a hash of the page | The source of the rows above |
| Ownership preferences | Who must own and who must guarantee (`R-62`, `R-63`) | Hard, against derived eligibility values |
| Relevant historical transactions | Purchases it is publicly known to have financed. Loan-level programme data was not verified (`R-41`) | None. Context only |
| Source references | One per criterion, with its evidence class | A criterion without one is refused |
| Last verification date | Per criterion. The profile shows the oldest | Past ninety days the profile is not matched |

### 5.3 The drafts

Six of the ten kinds under "Generate draft" answer a lender's questions. The
other four are in 57 and draw on the same records.

| Draft | What it holds | Not complete while |
|---|---|---|
| Acquisition financing proposals | Amount, use, structure, coverage on historical cash flow, the guarantee in dollars | `OD-02` is open, or the structure fails a rule of 55 |
| Lender presentations | Ten pages at most: the business, its record, why the debt is covered, what could go wrong, who will run it | A critical diligence finding is open |
| Sources and uses schedules | Every dollar in and out, and the kind of evidence behind the buyer's cash | A cost is unknown, or the totals differ by a cent |
| Financial projections | The three cases of [49](49-Business-Valuation.md), each driver stated, labelled as not supporting coverage | A driver has no source |
| Debt repayment models | Each instrument month by month, coverage per year, the balance left at maturity | A balance falls due with no committed source |
| Risk assessments | The guarantee first, then the stress table, then each open finding | The challenger has not answered |

## 6. Controls and authorization

"Do not submit applications, solicit investments, distribute offering
materials or contact third parties without appropriate authorization and
required professional review." The service is designed with no function that
submits, sends or uploads; section 8 names the test that must prove it.

| Act | Level | Note |
|---|---|---|
| Read a lender's public page; keep profiles; match; draft a package | L1, L2 | Under a source record. A page whose terms forbid automated reading is read by the owner |
| Mark a package reviewed | The owner | Names the reviewer's role: accountant, counsel or adviser |
| Contact a lender, submit an application, permit a credit enquiry, accept a term sheet, sign a guarantee | L5 | Outside the platform; attested in the contact log ([86](86-Autonomy-Authorization.md)) |

If a profile cannot be read again, the list gets shorter. Nothing is guessed.

## 7. Cost and value

Matching is arithmetic, and a package is a handful of model calls booked to
the deal ([93](93-FinOps.md)). The real cost is the owner's hours. The value
is a refusal learned before a letter of intent, and one real term sheet to
correct the model by. **Stop condition**: if no match list has helped the
owner choose whom to call by the end of the second live deal, matching is
switched off and the registry shrinks to the lenders in the contact log.

## 8. Validation

- To write; none exists or has run:
  `a_stale_or_unverified_profile_is_never_matched`,
  `an_unpublished_criterion_yields_unknown_and_never_fits`,
  `an_unverified_deal_fact_cannot_satisfy_a_criterion`,
  `two_packages_for_one_deal_carry_the_same_figures_digest`,
  `a_schedule_with_an_unknown_cost_is_not_complete`,
  `the_package_service_links_no_submission_or_mail_capability`.
- Mutations: return fits for an unknown, and the second must fail; skip the
  age check, and the first must fail.
- Measures: unknowns resolved per owner conversation; a real offer against
  the prediction ("Financing model error", [98](98-Performance-Metrics.md)).

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| "Fits" is read as "approved" | A financing condition is dropped too early | Fixed wording, no percentage anywhere, and the condition stays in the offer ([58](58-Transaction-Structuring.md)) |
| The lender withdraws before closing (`F31`) | The deal dies late, with costs spent | Two lenders in process |
| Different figures reach different lenders | A misstatement to a lender | One set of numbers per deal, checked by digest |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-260 | Which banks does the owner already use, and does an accountant or broker the owner knows work with a lender that funds purchases? | Owner | Phase 7 |
| Q-261 | What rate, fees and equity would a local programme lender quote today for a purchase near the median size? A general enquiry, with no application, would close `R-40` | Owner, by conversation | Phase 5 |
| Q-262 | May software open the pages on which the chosen lenders publish their criteria? Terms differ by site | Owner, per site, with the source record | Phase 7 |
| Q-263 | Who reviews a lender package before the owner uses it, and at what price? | Owner | Phase 7 |
