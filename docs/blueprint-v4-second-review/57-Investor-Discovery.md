# 57 — Investor Discovery

Who might put equity beside the owner in one purchase, what that equity
costs the owner, and the drafts prepared for a conversation counsel has
cleared. Lenders, the registry fields and the matching code are in
[56](56-Lender-Discovery.md); the terms of a shared deal are in
[58](58-Transaction-Structuring.md); investing the owner's own money in a
fund is in [66](66-Private-Equity-Fund-Investing.md).

## 1. Verdict

- **The law comes first, and the design stops one step before it.** Raising
  money from other people touches securities law [A] and is the owner's
  decision `OD-14`. The platform prepares drafts and a list of questions for
  counsel. It holds no way to distribute anything and states no legal
  conclusion. "Never" is a complete answer to `OD-14`. Class `ADD`, priority
  `P2`, Phase 7.
- **At the median deal, outside equity is a dear way to shrink the
  guarantee.** With the same 21,049 dollars of the owner's cash, 105,247 from
  others cuts the personal guarantee by 22% and the owner's yearly cash from
  ownership by 69% [E, section 3.3].
- **Of the eight kinds the brief lists, two could fit a first small
  purchase**: people the owner already knows, and search fund investors.
  Independent sponsors fit the ten-million-dollar profile. The other five
  look for something else [A].
- **The base rate goes on the first page.** About 58% of funded searchers
  ever acquire a company, and 48% in a recent cohort (`R-16`, `R-17`).
- **Do not build** an investor database of individuals, a shared data room,
  an investor portal, or any export made for sending.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| A register of investors, a deck, a memorandum, a counsel record | — | Absent | No tracked file outside this folder mentions an angel investor, an accredited investor or an offering memorandum [V] |
| The rule on other people's money: "Not in this edition. It needs registration advice from a lawyer first" [V] | Blueprint v14.0, section 50.2 | DOCUMENTED | Kept. This document prepares the questions for that lawyer |
| Eligibility computed on every request, where an empty record means "eligible nowhere" | `backend/crates/services/qip-capital/src/ledger/entitlement.rs` | IMPLEMENTED, TESTED | About products on a simulated ledger. Its rule is reused: no counsel record means no |
| The drafting adapter, the conduct checks and the ruling that agents contact nobody | Listed in [56](56-Lender-Discovery.md), section 2 | As stated there | They bind here with more force |

## 3. Design

### 3.1 The gate

```mermaid
flowchart TB
    OD{"OD-14: raise money from others?"} -->|"never"| X["Research stops. The design is kept"]
    OD -->|"possibly"| R["Research and drafts, marked not for distribution"]
    R --> QL["Question list for counsel"]
    QL --> C{"Counsel's written answer recorded for this deal, this draft and this version?"}
    C -->|"no"| R
    C -->|"yes"| RD["The draft may be marked ready"]
    RD --> OW["Whom, how and whether: the owner's acts at L5"]
    RD -->|"a figure, a term or the audience changes"| R
```

1. **The clearance belongs to a version.** Change one figure and it is gone.
2. **Only the owner enters it**, from counsel's written advice, with its
   scope and an end date. No model and no service can set it.
3. **There is no way out of the platform.** No link, no upload, no address
   list. The owner copies a ready draft by hand and the copy is logged.
4. **Organizations are researched; people are not.** A fund, a family office
   or an investor group that publishes itself can have a profile. A private
   person enters the register only if the owner already knows them, and no
   file is built about their means ([24](24-Data-Governance.md)).

### 3.2 The questions for counsel

The platform writes the list and answers none of it. Each matters for a
reason that is general knowledge [A], not advice.

| Question | Why it is asked |
|---|---|
| Is what would be offered a security: a share, a note, a share of profit? | The answer decides whether the rest applies |
| Which exemption might be available, what must be filed, where and by when? | A missed condition may not be repairable afterwards (`F35`) |
| Who may be approached, and may the raise be mentioned in public at all? | One public post may close the route |
| How is an investor's status checked, and what record is kept? | The burden may lie on the owner |
| What must be disclosed, and who is liable for an omission? | It fixes what the memorandum must contain |
| Must anyone who is paid for introductions be licensed? | It may rule out finders' fees |
| Does the owner's own role need a registration (`F78`)? | Running other people's money may be a licensed activity |
| Do the planned investors fit the loan? The agency's text says each must hold under 20% without control, or guarantee it all (`R-59`, `R-62`), and be a citizen or national living in the country (`R-63`) | A structure can be lawful and still fail the loan |

### 3.3 What outside equity costs the owner

From table 5 of [55](55-Acquisition-Financing.md), if cash is shared in
proportion to cash put in. Sponsor fees, a preferred return and carried
interest would change the split and are left out. All [E].

| Structure | Owner's cash | Others' cash | Owner's share | Guarantee | Cash a year after pay and debt | Owner's part |
|---|---|---|---|---|---|---|
| Low buyer-capital | 21,049 | 0 | 100% | 378,888 | 15,837 | 15,837 |
| Investor-backed | 21,049 | 105,247 | 16.7% | 294,691 | 29,189 | 4,865 |
| Mixed debt and equity | 42,099 | 63,148 | 40.0% | 252,592 | 19,764 | 7,906 |
| Independent sponsor | 4,210 | 164,185 | 2.5% | none assumed | 25,601 | 640 |

An owner who runs the company is paid in every row, so the last column is
the return on ownership and not the whole income. In the last row the owner
would be paid through the sponsor's terms (`R-18`), not through 2.5%.

**A programme loan makes the second row harder than it looks.** The others hold
83.3% together and each must stay under 20%, or guarantee the whole loan. So
the row needs at least five investors, and the third needs four [E]. None of
them may have control, and every one must be eligible (`R-59`, `R-62`, `R-63`).

### 3.4 The same deal as an investor sees it

The investor-backed row again, when earnings disappoint [E].

| Earnings against the verified figure | Cash to all owners | Investors' part | Yield on their 105,247 |
|---|---|---|---|
| Equal | 29,189 | 24,324 | 23.1% |
| 10% lower | 13,597 | 11,331 | 10.8% |
| 20% lower | -1,995 | none, and the company needs money | none |

One part of their money waits. Of the 105,247 dollars, 21,049 fill the
injection, and that part may be paid nothing beyond the tax it causes until
the loan is repaid (`R-59`). In the first row that holds back 4,865 dollars
of the 24,324, for up to ten years, and leaves a yield of 18.5% [E].

These are before tax, reserves and equipment. An investor presentation that
shows only the first row is incomplete, and the template refuses it.

### 3.5 Versions

| Version | What is added |
|---|---|
| A | Profiles of organizations, the question list, the four drafts, all marked not for distribution |
| B | One cleared raise for one named deal, run by counsel; reports to co-owners of an owned company |
| C | A standing relationship with institutions, through a person registered to conduct it |

## 4. Contracts

Profiles and matches use the tables of [56](56-Lender-Discovery.md). The
counsel record also serves the findings of
[50](50-Financial-Due-Diligence.md) and [54](54-Legal-Due-Diligence.md), the
terms of [58](58-Transaction-Structuring.md) and the letters of
[59](59-Negotiation-Intelligence.md).

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.acq.investor-material-drafted.v1` | `svc.acq.relationships` | material id, deal id, kind, version, figures digest, marking | `svc.risk.challenge`, the approvals inbox |
| `evt.acq.counsel-review-recorded.v1` | `svc.acq.relationships` | review id, subject kind, subject reference and version, scope, answered on, expires on | `svc.acq.pipeline`, `svc.acq.diligence`, `svc.acq.structuring`, `svc.obs.audit` |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/acq/deals/{id}/investor-materials` | Drafts, their version and whether each is cleared | L1 | — |
| `POST /v1/acq/deals/{id}/investor-materials` | Draft one material from stored records | L2, on the owner's request | kind; draft, gaps and marking out |
| `POST /v1/acq/counsel-reviews` | Record counsel's written answer | L5 attestation | subject, version, scope, dates, document hash |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `acq.investor_material` | id, deal_id, kind, version, figures_digest, marking, counsel_review_id, state | `svc.acq.relationships` | confidential |
| `acq.counsel_review` | id, subject_kind, subject_ref, subject_version, scope, answered_on, expires_on, document_hash, entered_by | `svc.acq.relationships` | confidential |

## 5. Brief coverage

### 5.1 The eight kinds that invest

What each looks for is general knowledge of the field [A].

| The brief's kind | What it looks for | What it asks of the owner | Fit for a first small purchase | Version |
|---|---|---|---|---|
| Private equity firms | Companies earning several million dollars, and control | To be a manager with a minority share | None | C |
| Family offices | Patient holdings, often through people they know | A relationship, reporting, sometimes a board seat | None without an introduction | C |
| Angel investors | Young companies; some will back a person they trust | Trust, and a share of a business with little prospect of a sale | Possible, among people the owner knows (`OD-14`) | B |
| Independent sponsors | A deal to bring to investors, and a manager for it | Terms of the kind in `R-18` | Not at the median; the natural partner for the ten-million-dollar profile | B, research |
| Search fund investors | One full-time operator who will search, buy and run one company | Full time, and a minority share at the start | Possible, if `OD-05` says the owner operates | B, research |
| Venture capital firms | Fast growth and a large sale | — | None. A steady small business is not what they fund. See [70](70-Business-Creation.md) | C |
| Strategic investors | A company whose own business gains from the target | Commercial terms, sometimes a right to buy the rest | Rare | C |
| Acquisition-focused investment groups | Several deals a year in a stated size and sector | A deal that fits, or an operator | Worth a profile each; many publish criteria | B |

### 5.2 The registry fields, read for an investor

The fourteen fields are in [56](56-Lender-Discovery.md), section 5.2. Four
change their meaning. Minimum financial requirements are the target's lowest
earnings. The typical structure is the instrument and the preferred return.
Participation requirements are board seats, vetoes, reports and fees.
Ownership preferences are control or minority, and how long they hold.

### 5.3 The four remaining drafts

| Draft | What it holds | Not ready while |
|---|---|---|
| Executive summaries | One page: the business, the price and how it was reached, who puts in what, the three things most likely to go wrong | Any figure lacks a record |
| Investment memorandums | The memo of [45](45-Private-Equity-Architecture.md) for an outside reader: evidence classes kept, the owner's fees and conflicts stated, the search base rate, every open finding | The challenger's objections are not printed beside the answers |
| Investor presentations | The memorandum in ten pages, with the table of section 3.4 | The downside rows are missing |
| Business improvement plans | First-year initiatives, each with an owner, a cost, a date and a baseline ([60](60-Business-Transformation.md)); worth nothing in the price | An initiative has no baseline |

## 6. Controls and authorization

The brief forbids the platform to solicit investments or distribute offering
materials without authorization and professional review.

| Act | Level | Note |
|---|---|---|
| Research organizations; draft materials and questions | L1, L2 | Each page marked draft, not an offer, not for distribution |
| Record counsel's answer; mark a draft ready | The owner | Refused without a review of that version |
| Engage counsel; approach anyone; accept a commitment or money | L5 | Protected ([86](86-Autonomy-Authorization.md)). The platform holds no account, link or page that could take money |

If a review expires, every draft it covered loses its clearance that day.

## 7. Cost and value

A draft is a few model calls. Counsel is the real cost, is unknown (`R-42`),
and is booked to the deal ([93](93-FinOps.md)). The value is mostly a cheap
"no": the tables above show in a minute what a round of conversations would
take a season to teach. **Stop condition**: `OD-14` answered with never, or
two quarters in which no valued deal needed outside equity.

## 8. Validation

- To write; none exists or has run:
  `a_material_cannot_be_ready_without_a_counsel_review_of_that_version`,
  `changing_one_figure_clears_the_counsel_review`,
  `no_service_principal_can_record_a_counsel_review`,
  `every_page_of_a_draft_carries_its_marking`,
  `a_presentation_without_the_downside_rows_is_incomplete`,
  `no_profile_of_a_natural_person_is_built_from_a_public_source`.
- Mutations: compare the review by deal instead of version, and the second
  must fail; drop the principal check, and the third must fail.
- Measure: figures counsel or a reader had to correct in a cleared draft.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| A conversation counts as an offer before counsel is asked (`F35`) | Personal liability that no draft can undo | The gate; the owner reads section 3.2 before talking to anyone |
| Co-owners disagree later (`F32`) | A stalled company | Exit, deadlock and information rights written before money moves ([58](58-Transaction-Structuring.md)) |
| Money from friends is lost | A loss that is not only financial | The downside rows and the base rate are on the first page they see |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-264 | Which lawyer with securities experience would the owner consult, and what would a first opinion cost? | Owner | Phase 7 |
| Q-265 | What is the smallest share of ownership, and which decisions must stay with the owner, in a business bought with other people's money? | Owner | Phase 5 |
| Q-266 | Which investors would a programme lender treat as passive, and which would have to guarantee? | Lender and counsel, asked by the owner | Phase 7 |
| Q-267 | If a deal dies before closing, who bears the costs already spent: the owner alone, or the investors too? | Owner, with counsel | Phase 7 |
