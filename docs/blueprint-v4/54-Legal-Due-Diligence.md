# 54 — Legal Due Diligence

What a buyer would take on in law, and what might not pass to them. The data
room, the registers and the rule on professionals are in
[50](50-Financial-Due-Diligence.md); the choice between buying assets and
buying the company is in [58](58-Transaction-Structuring.md); the platform's
own legal duties are in [90](90-Compliance-Governance.md).

## 1. Verdict

- **The platform finds, quotes and asks. Counsel concludes.** No output of
  this workstream is legal advice, and none states whether something is
  lawful, enforceable or acceptable. A material finding stays open until
  counsel has answered in writing (`OD-13`). Class `ADD`, priority `P1`,
  Phase 6.
- **Three documents decide most small deals: the lease, the licence and the
  largest contract** [A]. If one of them cannot pass to the buyer, there may
  be nothing to buy. They are read first.
- **Public records come before the seller's documents.** They are the
  cheapest evidence the seller did not prepare.
- **What counsel costs is unknown (`R-42`) and is the largest gap in the
  budget of a small deal.** A good packet saves hours of assembly. It does
  not replace the adviser.
- **Do not build**: a contract-risk score, a classifier that calls a clause
  standard, a legal question-answering agent, or a generator of agreements.

## 2. What exists today

"Change of control", "assignment clause", "lien search", "non-compete" and
"employment agreement" match no file in the whole repository outside this
folder [V]. "Obligation" is common there, and means settlement and capital
calls, not duties under a contract. `TESTED` means a test exists; none was
run here.

| Thing | Path | State | Use here |
|---|---|---|---|
| A register of who may do what, where, until when | `backend/crates/libs/qip-compliance/src/eligibility.rs` | IMPLEMENTED, TESTED | Its rule is copied: a subject with no record is ineligible, not presumed fine. It covers venues, products, strategies, entities and jurisdictions |
| Licence records that quote the clause they rely on | ADR 0157 | DOCUMENTED | The habit of quoting, with the date read |
| Personal data screened at the source; removal on request | `backend/crates/services/qip-web-trust/src/personal_data.rs`, `takedown.rs` | IMPLEMENTED, TESTED | A target's people are not a dataset |
| A clause reader; a register of a target's contracts; searches of courts, liens or permits | — | Absent | |

## 3. Design

### 3.1 Public records first

```mermaid
%%{init: {"sequence": {"wrap": true, "width": 130, "actorMargin": 30}}}%%
sequenceDiagram
    participant PUB as Public registers
    participant OWN as The owner
    participant DIL as svc.acq.diligence
    participant CNS as Counsel
    OWN->>PUB: search the company, its liens and its licences
    PUB-->>OWN: results, saved with the date
    OWN->>DIL: upload the results and the seller's contracts
    DIL->>DIL: quote each clause on transfer, term, guarantee and penalty
    DIL-->>OWN: the three deciding documents, then the open questions
    OWN->>CNS: the packet, sent by the owner
    CNS-->>OWN: a written answer
    OWN->>DIL: attest the answer
    DIL-->>OWN: the finding is cleared, or the case ends
```

| Record | What it settles | Cost |
|---|---|---|
| Entity registration | The company exists, is in good standing, and who may sign for it | Registry fee [U] |
| Lien filings | Who already has a claim on the assets | Filing-office fee [U] |
| Professional or trade licence | In whose name it stands, until when, with what complaints | Free to read [A] |
| Court dockets and judgments | Open and past cases | Court fee [U] |
| Permits, inspections and enforcement | Whether the site may do what it does | Varies [U] |

In Version A the owner runs these by hand for a live case. Software reads a
register only after its terms are in a licence record, and for courts, permits
and enforcement not before Version B ([14](14-Global-Data-Intelligence.md)
section 3.4, `Q-242`). A search that was not run is listed as not run.

### 3.2 The three documents that decide

| Document | The questions | If the answer is bad |
|---|---|---|
| The lease | May it pass to the buyer? For how long, at what rent, and with whose personal guarantee? | No site, or a guarantee the owner did not plan for (`OD-02`) |
| The licence | Does it belong to the company or to a person? Can the buyer hold one, and how long does that take? | No lawful work on day one ([52](52-Operational-Due-Diligence.md) section 3.2) |
| The largest contract | Does a sale end it? May the customer leave on notice? | The loss worked out in [51](51-Commercial-Due-Diligence.md) section 3.2 |

What is bought changes the question. With assets it is "can this be
assigned?". With the company it is "does a change of owner end it?" [A]. A
clause that blocks one route may allow the other, which is why these three are
read before the structure is chosen.

### 3.3 The clause register

The reader copies out every clause that a sale could touch: assignment, change
of owner, term and renewal, notice, exclusivity, personal guarantee, penalty,
and anything owed on a date. Each entry holds the quotation, the page, who
owes what to whom, what triggers it, and whether it passes to the buyer. That
last field starts at "unknown", and only an attested answer from counsel
changes it.

The register has three readers. Counsel starts from it. The day-one list of
[61](61-Post-Acquisition-Planning.md) takes its consents and notices from it.
Dated money duties that survive the closing move to the obligation calendar of
[41](41-Capital-Management.md), so nothing owed is remembered in two places.

Missing a clause is worse than flagging one too many: a false alarm costs
counsel a minute, and a missed assignment clause can cost the lease. The
reader is tuned that way and measured that way (section 8).

### 3.4 What counsel is asked

One packet, in this order: the three documents with their quotations; public
records that contradict the seller; claims, taxes and duties that could follow
the business; everything else, as a list. Counsel is asked to name what does
**not** need an opinion, because paying for certainty on a small point is how
a small deal becomes too expensive to do. `Q-269` and `Q-270` of
[58](58-Transaction-Structuring.md), on what follows the assets and on tax, go
in the same packet.

### 3.5 By Version

| Version | What runs |
|---|---|
| A | Searches by hand; the clause register; the packet; counsel engaged before an offer (`F87`) |
| B | Admitted registers read by software; an owned company's register continues as its calendar of renewals |
| C | Other jurisdictions, each with its own counsel and its own sources |

## 4. Contracts

Findings, questions and the clearing of a finding use the records of
[50](50-Financial-Due-Diligence.md); counsel's answer uses the record of
[57](57-Investor-Discovery.md). No event is added.

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/acq/deals/{id}/clauses` | The clause register, each with its quotation | L1 | kind; those a sale could end first |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `acq.contract_clause` | id, deal_id, document_ref, page, kind, quotation, owed_by, owed_to, trigger, due_on, passes_to_buyer, answer_ref | `svc.acq.diligence` | confidential |

## 5. Brief coverage

| Item | The platform reads | Compared with | The question for counsel |
|---|---|---|---|
| Corporate ownership | The owners, who may sign, any pledge | The entity registry | Who can lawfully sell, and who else must sign? |
| Contracts | Each contract's term, notice, payment terms and penalties | The ledger: a large payment with no contract is a finding | Which bind the buyer, and which must be signed again? |
| Change-of-control provisions | Every clause triggered by a new owner or an assignment, quoted | The structure under study ([58](58-Transaction-Structuring.md)) | Does this purchase trigger it, and whose consent is needed? |
| Litigation | Claims the seller lists; lawyers' letters; insurance claims | Court dockets and judgments | What is the exposure, and does it follow what is bought? |
| Regulatory obligations | Permits, inspections and filings, with their dates | Permit and enforcement records | What must be filed or renewed when the owner changes? |
| Licensing | The licence, the name on it, its expiry | The licensing body's register | Does the buyer need their own, and from when (`Q-243`)? |
| Employment obligations | Agreements, leave owed, contractors and benefit plans, by role and in total | Payroll totals ([52](52-Operational-Due-Diligence.md)) | Are the contractors contractors, and what is due at closing? |
| Intellectual property | Names, domains, software assignments | Trademark and patent registers; [53](53-Technology-Due-Diligence.md) | Does the company own each right, and does it pass? |
| Environmental obligations | Fuel, chemicals, waste, past uses of the site | Permit and inspection records | Is a site assessment needed before the lease or the land is taken on? |
| Data protection requirements | What personal data the business holds, and what it promised about it | Its published privacy notice | May the customer list pass to a buyer, and with what notice? |

At the median size [A], most of these are short. Litigation, patents and
environmental duties are usually empty, except in trades that hold land, fuel
or chemicals. "Usually empty" is not a reason to skip the search.

## 6. Controls and authorization

| Act | Level |
|---|---|
| Read a public register whose terms are recorded | L1 |
| Copy out clauses; draft questions; assemble the packet | L2 |
| Send anything to counsel; engage counsel | L5: the owner |
| Ask a landlord, a licensing body or an agency about the target | L5: the owner, with the seller's consent, because the question reveals the sale |
| Sign a letter of intent or an agreement | L5, protected ([86](86-Autonomy-Authorization.md)) |
| State a legal conclusion | Never, by any service or model |

Searches are made on the company. A court record about a natural person is
read by the owner and is not stored ([24](24-Data-Governance.md)). If counsel
and the platform's reading differ, counsel's stands.

## 7. Cost and value

- **Cost**: registry and court fees, tokens for the contracts, and counsel,
  whose price is a quote the owner must obtain (`Q-241`).
- **Value**: one reading of a lease can end a case before the first paid
  hour. How often it does is unknown [U].
- **Stop the case** when one of the three documents cannot pass and no term
  repairs it; when the owner could not lawfully hold the licence, which is
  the first screen of [46](46-Business-Acquisition-Engine.md); or when a claim
  exists that the seller will not keep.
- **Stop the workstream** if counsel's quote for the smallest sensible scope
  is more than the deal can bear. That is the same finding as the fixed-cost
  stop of Phase 6.

## 8. Validation

- `a_clause_without_a_quotation_and_a_page_is_refused`,
  `a_transfer_nobody_has_answered_is_shown_as_unknown`,
  `a_search_that_was_not_run_is_listed_as_not_run`,
  `the_legal_part_of_a_memo_holds_only_quotations_records_questions_and_attested_answers`.
- Mutation: defaulting `passes_to_buyer` to yes must turn the second test red.
- **Reader test**: public agreements filed with the securities regulator (read
  within `R-23`), into which clauses that block a transfer are planted. Every
  planted clause is found. False alarms are counted and shown, not hidden.
- After a purchase: consents and notices discovered after closing that the
  register had missed. The target is none.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| A fluent summary is taken for advice | The owner acts on a guess | Quotations and questions only; the label on every page |
| An undisclosed debt follows the business (`F27`) | The buyer pays it | Lien and court searches; holdback ([58](58-Transaction-Structuring.md)) |
| The trade needs a licence the owner lacks (`F78`) | No lawful operation | Asked at the first screen, confirmed here |
| Counsel is free only after the deadline (`F87`) | The offer is made without advice | Counsel is engaged before the offer |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-241 | Which counsel handles small-business purchases as ordinary work in the target's state, and will they quote a fixed fee per stage? | Owner (`OD-13`) | Phase 6 |
| Q-242 | Which registers of the first state may software read, under what terms and at what fee? | Research, as licence records | Phase 6 |
| Q-243 | Does the chosen trade require the buyer to hold a personal licence, and how long does it take to obtain? | The licensing body; counsel | Phase 3 |
