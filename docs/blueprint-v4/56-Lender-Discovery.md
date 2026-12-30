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
  assumed half hour]. The registry stops at twenty. Class `ADD`, priority
  `P2`, Phase 7.
- **Matching is a comparison, never a prediction.** Each criterion a lender
  publishes is compared with a verified fact of the deal, in code. The
  answer is fits, does not fit or unknown. The platform states no chance of
  approval, because it has no lending outcomes to learn one from (`R-41`).
- **Expect "unknown" to be the commonest answer.** Small lenders publish
  little beyond a loan range and a telephone number [A]. The list of
  unknowns is the useful output: it is the owner's agenda for the call.
- **The package pays before any lender sees it.** A deal whose package
  cannot be completed is not ready, and finding that out costs a few model
  calls.
- **Do not build** a scraper of lender sites, a rate-comparison service, an
  approval-odds model, or anything that fills in a form.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| A register of business lenders, a lending criterion, a loan application | — | Absent | A search of every tracked file outside this folder finds none of these terms [V]. "Lender" in the code is a party to a loan of securities |
| A drafting adapter whose one effect is to add a draft to an internal outbox on the hash-chained log | `backend/crates/services/qip-agency/src/outbox.rs` | IMPLEMENTED, TESTED | "It calls no outside system and holds no credential" [V]. The pattern to copy. The crate itself is `DEFER` and is not linked in Version A ([106](106-Repository-Structure.md)) |
| Checks on a draft before a person sees it: factual support, provenance, audience, jurisdiction, deceptive method | `backend/crates/services/qip-agency/src/conduct_brain.rs` | IMPLEMENTED, TESTED, shadow form only | The rules of section 3.3 start from this list |
| The rule that no adapter publishes, sends or deploys on an agent's initiative | ADR 0114, decision D8, accepted 2026-10-11; the owner's ruling of 2026-10-31 on outreach | DOCUMENTED | "A person sends what an agent drafts" [V]. This document adds nothing to what those records allow |
| Programme lending rules with a source and a read date | `acq.financing_rule`, designed in [55](55-Acquisition-Financing.md) | DOCUMENTED | The same ninety-day limit is used here |

## 3. Design

### 3.1 A profile and its age

A lender enters the shared register of [47](47-Deal-Origination.md) as an
organization. This document adds one profile: what that lender publishes
about lending, criterion by criterion.

```mermaid
stateDiagram-v2
    [*] --> Lead: a name, from any source
    Lead --> Verified: every criterion checked at its source
    Verified --> Stale: ninety days pass
    Stale --> Verified: read again, changed or unchanged
    Stale --> Withdrawn: the source is gone
    Verified --> Withdrawn: the lender left this kind of lending
    Lead --> Withdrawn: nobody verified it in ninety days
```

1. **Only `Verified` profiles are matched.** A stale one leaves the match
   list the day it goes stale, and the list says that it did.
2. **Three kinds of source count, in this order**: a term sheet the lender
   gave the owner; a conversation the owner attests; a page the lender
   publishes. A directory, a listing site or a model's memory can supply a
   name and nothing else.
3. **A criterion that is not published is `unknown`.** It is never filled in
   from what lenders of that kind usually do.
4. **Names come from people first**: the owner's own bank, the accountant,
   a broker. Bank regulators keep public registers that give a name and a
   place and say nothing about appetite [A]. The lending programme runs a
   public referral service for borrowers [A]. Using it hands over the
   owner's details, so it is the owner's act.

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

- **Hard and soft.** Location, purpose, loan size, excluded industries,
  minimum coverage and eligibility can rule a lender out. Everything else
  only orders the list.
- **An unverified deal fact cannot satisfy anything.** It gives `unknown`,
  the same as an unpublished criterion.
- **The order is stated on the list**: hard criteria met on evidence, then
  fewest unknowns, then most recently checked. It is an order of whom to
  read about first and not a score.
- **Coverage is compared with a warning.** A lender may define cash flow and
  owner's pay differently from [55](55-Acquisition-Financing.md) [A]. Until
  its definition is known, the comparison is marked provisional.
- **One lender on the list is a finding.** A purchase that rests on a single
  lender is exposed to `F31`, and the memo says so.

### 3.3 The package

A package is a folder of drafts for one deal, built from stored records.

1. **One deal has one set of numbers.** Another lender may get another order
   of pages. It never gets other figures.
2. **Every figure is a reference.** It prints its source document and page.
   A number with no record behind it cannot be typed in.
3. **History and projection never share a page.** Only history supports
   coverage under the programme (`R-03`).
4. **An unknown prints as unknown**, and the package stays incomplete while
   one remains.
5. **Every page says it is a draft and has not been submitted.** `Reviewed`
   needs the reviewer's role and the date, entered by the owner.
6. **The owner's own papers are not in it.** A lender will ask for tax
   returns, a statement of net worth and a credit check [A]. The package
   lists what to bring. The owner adds it by hand, outside the platform
   (`OD-03`).

### 3.4 Worked example: a schedule that balances and is wrong

The base structure of [55](55-Acquisition-Financing.md), table 1, laid out
as a lender would see it. It is a median, not a real business.

| Line | Dollars | Basis |
|---|---|---|
| Source: senior loan | 378,888 | 55, table 1 [E] |
| Source: buyer's cash | 42,099 | 10% injection (`R-05`) [E] |
| **Total sources** | **420,987** | |
| Use: purchase price | 420,987 | 55, table 1 [E] |
| Use: quality-of-earnings report | 8,000 to 30,000 | `R-19`, the commonest range |
| Use: lender and guaranty fees | unknown | `R-40` [U] |
| Use: legal and closing costs | unknown | `R-42` [U] |
| Use: cash the business needs on day one | unknown | Diligence, per deal |
| **Total uses** | **at least 428,987 to 450,987** | [E] |

Sources equal the price, so the schedule looks finished. The report alone
adds 19% to 71% to the cash asked of the buyer [E], before three costs
nobody has quoted. The programme does not require that report at this price
(`R-04`). The platform still wants it, because unverified earnings are what
move the value most ([49](49-Business-Valuation.md)).

### 3.5 Versions

| Version | What is added |
|---|---|
| A | At most twenty profiles, typed by the owner or read from a page the owner names; matching in code; the six drafts of section 5.3 |
| B | A real term sheet read into typed fields; each real offer scored against what [55](55-Acquisition-Financing.md) predicted; answers from conversations fed back into profiles |
| C | Several facilities per company, private credit, and a person whose job is lender relations |

## 4. Contracts

The profile and the match serve investors as well ([57](57-Investor-Discovery.md)).
The organization itself stays in the register of 47.

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.acq.provider-verified.v1` | `svc.acq.relationships` | provider id, criteria checked, criteria changed, source references, checked at, checked by | `svc.acq.financing`, the digest |
| `evt.acq.provider-matched.v1` | `svc.acq.relationships` | deal id, provider id, verdict, criteria met, failed and unknown, profile version | `svc.acq.pipeline`, the memo |
| `evt.acq.package-drafted.v1` | `svc.acq.financing` | package id, deal id, structure id, drafts included, unknowns remaining, review state | `svc.risk.challenge`, the approvals inbox |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/acq/providers` | Profiles with their age and state | L1 | role and state filters |
| `POST /v1/acq/providers/{id}/verifications` | Record that criteria were checked at source | L2; the owner confirms a conversation | criteria, source references, date |
| `GET /v1/acq/deals/{id}/provider-matches` | The match list for one deal | L1 | role filter; verdicts, unknowns and sources out |
| `POST /v1/acq/deals/{id}/packages` | Draft a package from stored records | L2 | structure id, drafts wanted; drafts and unknowns out |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `acq.provider_profile` | id, counterparty_id, version, criterion, value, hard, source_ref, verified_at, state | `svc.acq.relationships` | internal |
| `acq.provider_match` | id, deal_id, provider_id, profile_version, verdict, met, failed, unknown, computed_at | `svc.acq.relationships` | confidential |
| `acq.package` | id, deal_id, structure_id, drafts, unknowns, figures_digest, review_state, reviewed_by_role | `svc.acq.financing` | confidential |

## 5. Brief coverage

"Develop a capability to identify potential financing partners appropriate
for each opportunity." Four of the twelve kinds the brief lists lend. The
other eight invest and are in [57](57-Investor-Discovery.md).

### 5.1 The kinds that lend

What each looks for is general knowledge of the field [A]. The profile, not
this table, decides a match.

| The brief's kind | What it is, for this owner | What tends to matter to it [A] | Fit | Version |
|---|---|---|---|---|
| Commercial banks | A regional or national bank lending without a government guaranty | Collateral, a relationship, years of statements, more equity | Poor for a first purchase; better once a company is owned | B |
| Community banks | A bank that decides near the borrower | Location, a sector it knows, deposits moved to it | Good for a local business, usually reached through an introduction | A |
| SBA lenders | A bank or licensed lender making guaranteed loans | The rules `R-01` to `R-08`, and its own, which may be stricter | The base case of 55, if `OD-02` permits a guarantee and eligibility holds (`R-07`) | A |
| Private credit funds | A fund lending against cash flow at a higher price | Earnings of several million dollars, covenants, fees | None for a small deal; possible in the ten-million-dollar profile | C |

### 5.2 The fourteen fields

"Maintain a financing provider registry containing" the fields below. For an
investor the same fields carry the meanings given in 57.

| Field | What is stored | Use in matching |
|---|---|---|
| Organization | Legal and trading name, held once in the register of 47 | Identity |
| Public contact information | A business line, desk or address the lender publishes. A named officer only after the owner has met them | None |
| Investment focus | The purposes it funds: change of ownership, equipment, property, working capital | Hard |
| Geographic restrictions | Areas it serves | Hard |
| Industry preferences | Preferred and excluded industries, separately | Excluded is hard, preferred is soft |
| Transaction size | Smallest and largest loan; the programme's own cap beside it (`R-08`) | Hard |
| Minimum financial requirements | Coverage, years of statements, and any credit condition as a yes or no | Hard. The owner's score is never stored |
| Typical financing structure | Share of price, term, amortization, treatment of a seller note | Soft, compared with the structure in 55 |
| Participation requirements | Guarantee, buyer's cash, collateral, insurance, accounts to be moved | Hard where it meets a limit set in `OD-02`, otherwise soft |
| Published lending criteria | The text as read, its address and a hash of the page | The source of the rows above |
| Ownership preferences | Who must own and who must guarantee (`R-07`, `R-09`) | Hard, against derived eligibility values |
| Relevant historical transactions | Purchases it is publicly known to have financed. Programme loan-level data was not verified (`R-41`) | None. Context only |
| Source references | One per criterion, with its evidence class | A criterion without one is refused |
| Last verification date | Per criterion. The profile shows the oldest | Past ninety days the profile is not matched |

### 5.3 The drafts

The brief's list under "Generate draft" has ten kinds. These six answer a
lender's questions. The other four are in 57 and use the same records.

| Draft | What it holds | Not complete while |
|---|---|---|
| Acquisition financing proposals | Amount, use, structure, coverage on historical cash flow, the guarantee offered in dollars | `OD-02` is open, or the structure fails a rule of 55 |
| Lender presentations | Ten pages at most: the business, its record, its customers, why the debt is covered, what could go wrong, who will run it | A critical diligence finding is open |
| Sources and uses schedules | Every dollar in and out, and the kind of evidence behind the buyer's own cash | A cost is unknown, or the two totals differ by a cent |
| Financial projections | The three cases of [49](49-Business-Valuation.md) with each driver stated, labelled as not supporting coverage | A driver has no source |
| Debt repayment models | Each instrument month by month, coverage per year, and the balance left at each maturity | A balance falls due with no committed source |
| Risk assessments | The guarantee first, then the stress table, then each open finding and what is being done about it | The challenger has not answered |

### 5.4 The brief's sentences

| The brief says | How it is held |
|---|---|
| Match financing providers to acquisition opportunities. | Section 3.2. One comparison in code, for lenders and investors alike |
| Do not submit applications, solicit investments, distribute offering materials or contact third parties without appropriate authorization and required professional review. | Section 6. The service has no function that submits, sends or uploads, and a test proves it |

## 6. Controls and authorization

| Act | Level | Note |
|---|---|---|
| Read a lender's public page; keep profiles; run a match | L1, L2 | Under a source record. A page whose terms forbid automated reading is read by the owner |
| Draft a package | L2 | Confidential, one deal |
| Mark a package reviewed | The owner | Names the reviewer's role: accountant, counsel or adviser |
| Contact a lender, submit an application, permit a credit enquiry, accept a term sheet, sign a guarantee | L5 | Outside the platform; recorded in the contact log by attestation ([86](86-Autonomy-Authorization.md)) |

Failure handling: a profile that cannot be read again goes stale and the
list gets shorter. A match is never computed on an old criterion to keep the
list full.

## 7. Cost and value

- **Cost**: matching is arithmetic. A package is a handful of model calls,
  booked to the deal ([93](93-FinOps.md)). The real cost is the owner's
  hours, which is why the registry has a ceiling.
- **Value**: fewer wasted approaches, a refusal learned before a letter of
  intent rather than after, and one real term sheet to correct the model by.
- **Stop condition**: if the owner has not used a match list to choose whom
  to call by the end of the second live deal, matching is switched off and
  the registry shrinks to the lenders in the contact log.

## 8. Validation

- `a_stale_or_unverified_profile_is_never_matched`
- `an_unpublished_criterion_yields_unknown_and_never_fits`
- `an_unverified_deal_fact_cannot_satisfy_a_criterion`
- `a_match_carries_no_probability_of_approval`
- `two_packages_for_one_deal_carry_the_same_figures_digest`
- `a_schedule_with_an_unknown_cost_is_not_complete`
- `the_package_service_links_no_submission_or_mail_capability`
- Mutations: return fits for an unknown, and the second test must fail; skip
  the age check, and the first must fail.
- Measures: unknowns resolved per owner conversation; a real offer against
  the model's prediction ("Financing model error" in
  [98](98-Performance-Metrics.md)).

None of these has been written or run. Nothing here is built.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| A lender changes its criteria quietly | The owner calls a lender that no longer funds purchases | Dates and the ninety-day limit; the first question on every list asks whether it still does |
| "Fits" is read as "approved" | A financing condition is dropped too early | Fixed wording, no percentage anywhere, and the condition stays in the offer ([58](58-Transaction-Structuring.md)) |
| The lender withdraws before closing (`F31`) | The deal dies late, with costs already spent | Two lenders in process |
| Different figures reach different lenders | A misstatement to a lender | One set of numbers per deal, checked by digest |
| The registry grows for its own sake | Upkeep nobody uses | The ceiling of twenty and the stop condition |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-260 | Which banks does the owner already use, and does an accountant or broker the owner knows work with a lender that funds purchases? | Owner | Phase 7 |
| Q-261 | What rate, fees and equity would a local programme lender quote today for a purchase near the median size? A general enquiry, with no application, would close `R-40` | Owner, by conversation | Phase 5 |
| Q-262 | May software open the pages on which the chosen lenders publish their criteria? Terms differ by site | Owner, per site, with the source record | Phase 7 |
| Q-263 | Who reviews a lender package before the owner uses it, and at what price? | Owner | Phase 7 |
