# 50 — Financial Due Diligence

The diligence engine every workstream shares, and the financial workstream
itself. The others are [51](51-Commercial-Due-Diligence.md) to
[54](54-Legal-Due-Diligence.md); verified earnings are valued in
[49](49-Business-Valuation.md).

## 1. Verdict

- **The engine can show that a deal is bad, never that one is good.** It sees
  only what the seller handed over. The memo says "nothing found in these
  documents" and lists them. Class `ADD`, priority `P1`, Phase 6.
- **One engine, `svc.acq.diligence`, not six agents.** Workstreams differ in
  their questions, not their machinery: a checklist, a deterministic
  reconciler, a model that extracts and drafts, a person who judges.
- **The cheapest disqualifier goes first, and depth follows size.** One
  quality-of-earnings report would cost 19% to 71% of the buyer's whole
  injection in the worked example [E, section 3.2].
- **A material legal, tax or financial finding waits for a qualified
  professional (`OD-13`).** Software cannot clear it.
- **Do not build**: a data room others sign in to, a login to a seller's
  room, one score for all findings, a repair of a statement that does not
  add, or a "diligence complete" mark.

## 2. What exists today

None of the engine: a case-insensitive search of the code, the scripts, the
portal and the infrastructure on 2026-12-30 found no "due diligence", "data
room" or "quality of earnings" [V]. "Working capital" is there once, as a
figure a person types into the deal screen of
[49](49-Business-Valuation.md). `TESTED` means a test exists; none was run
here.

| Thing | Path | State | Use here |
|---|---|---|---|
| A close that admits no unexplained difference | `backend/crates/services/qip-money-engine/src/close.rs` | IMPLEMENTED, TESTED | The rule the reconciler copies: a break blocks. It closes simulated books |
| A listed issuer's debt, cash and maturities | `backend/crates/libs/qip-financial/src/company.rs` | IMPLEMENTED, TESTED | The habit, not the data: a maturity ladder above total debt is refused, not trimmed |
| Hostile-text screening; evidence records; the hash chain | `qip-web-trust`, `qip-evidence`, `qip-events` | IMPLEMENTED, TESTED | A document is untrusted content; a citation per field; a history nobody can edit |
| A reader of a PDF, a scan or a spreadsheet; comparison of books with a bank | — | Absent | Code matches for those formats are tests and unrelated names [V]; "Nothing in code reconciles against a bank" (traceability matrix, `R12-LEDGER-5023`) |
| Work plan, data-room index, finding and question registers | — | Absent | |

## 3. Design

### 3.1 One engine

```mermaid
flowchart TB
    S["Seller, under a confidentiality agreement"] -->|"hands documents to"| O["The owner"]
    O -->|"uploads to one case"| G["svc.sec.guard: class set, hostile text screened, held once by hash"]
    G --> X["svc.data.documents: fields, each with a page"]
    X --> REC["Reconciler: where two documents state one number"]
    REC -->|"verified figures"| VAL["svc.acq.valuation"]
    REC --> DIL["svc.acq.diligence: the work plan and four registers"]
    CHK["Checklist: questions by workstream"] --> DIL
    DIL --> J["The owner judges, asks and visits"]
    DIL -->|"material legal, tax, financial"| PRO["A qualified professional the owner engages"]
    PRO --> J
    J --> PIPE["svc.acq.pipeline: the memo, or a dead case with its reason"]
```

The checklist is versioned data, changed only by review; each question names
the document that answers it. The reader, a model behind `svc.ai.gateway`,
never runs before classification and never closes a finding.

### 3.2 The order of work, and how deep

| # | Question | Answered by | Cost of asking | If the answer is bad |
|---|---|---|---|---|
| 1 | Will the seller hand over filed tax returns and bank statements? | The documents themselves | One request | Dead. A refusal is an answer |
| 2 | Do the bank, the statements and the returns agree? | The same documents | Tokens to read, then arithmetic | Price falls, or dead |
| 3 | Do verified earnings carry the debt after the owner's pay? | [55](55-Acquisition-Financing.md) | Arithmetic | Price falls, or dead |
| 4 | Does one customer's departure break it? | Revenue by customer ([51](51-Commercial-Due-Diligence.md)) | One export | Terms change, or dead |
| 5 | Can the licence, the lease and the main contracts pass to a buyer? | The documents ([54](54-Legal-Due-Diligence.md)) | Reading; counsel for the answer | Dead if one that matters cannot |
| 6 | Does it run while the seller is away? | A visit; who does what ([52](52-Operational-Due-Diligence.md)) | A day or two of the owner's time | A manager's pay enters the model |
| 7 | What else is owed, and what cash must the buyer add on day one? | Lien search, tax status, loan statements; aged balances over twelve months | Public fees [U]; arithmetic | Price falls; the equity need rises |
| 8 | What is worn out? | Asset register; system list ([53](53-Technology-Due-Diligence.md)) | Reading | Required spend enters the price |
| 9 | Does a professional agree? | Quality-of-earnings report, counsel, the lender | The largest cost of the case | The price is reopened, or dead |

The order is a judgement [A]: no published failure rate per question was found
[U], so recorded dead reasons will re-rank it. Questions 1 to 8 are `Diligence`
in [46](46-Business-Acquisition-Engine.md); question 9 is `Confirmatory`.

| Depth | When | Done | Left out, and listed as unknown |
|---|---|---|---|
| Light | Up to a price the owner sets (`Q-231`); the median sale is 350,000 dollars (`R-12`) | Questions 1 to 8; an accountant reads the reconciliation; counsel reads the contract | A full quality-of-earnings report, unless question 2 leaves a difference |
| Standard | Above that, below 3,000,000 dollars | All nine | What a seller of this size never recorded |
| Full | 3,000,000 dollars or more, excluding owner-occupied real estate | All nine; the lending programme requires the report, with a proof of cash (`R-60`) | Nothing without a written reason |

The usual 8,000 to 30,000 dollars for a report (`R-19`) is 2.3% to 8.6% of the
median price and 19% to 71% of the 42,099 dollars injected in the example of
[55](55-Acquisition-Financing.md); at 3,000,000 dollars the dearest is 1.0%
[E]. Type matters too [A]: buying shares buys the company's history, which
deepens questions 5 and 7; buying assets makes assignment the hard question.

### 3.3 Where the numbers meet

**The reader points and code reads.** The rule in force is that a language model
never produces a number a decision depends on (v13.0, invariant I3), and the
code holds it: a model's answer has no numeric kind of field, and a number in
one is refused (`backend/crates/libs/qip-ai/src/language.rs`) [V]. So for each
field the reader returns the page, the line and the characters printed there, as
text. Code finds those characters at that place in the document and takes the
amount from the document, never from the reply. If they are not there, the field
is refused. A scanned page has no text to search, so a character-recognition
step makes some first and marks every field it feeds. A marked amount that does
not tie to a total goes to a person, who reads the page image.

| Check | Compares | An innocent difference would be [A] |
|---|---|---|
| Integrity | Lines against totals; a closing balance against the next opening | None. A statement that does not add is rejected |
| Revenue | Bank deposits, less transfers, loan money, the owner's own money, refunds and collected sales tax; statement revenue; receipts on the return | Timing between the bill and the cash |
| Profit | Statement against return, each difference on its own line | Depreciation; cash or accrual basis |
| Payroll | Payroll reports against the wage expense | Contractors booked elsewhere |
| Debt | Loan statements, the balance sheet, a lien search | A paid loan whose filing was never released |
| Balances | Aged receivables against later deposits; aged payables against supplier statements | A disputed invoice |

Each check ends **ties**, **explained** (with the document), **unexplained**
or **cannot be run**. The last is a finding, never a pass. A forged set can
agree with itself (`F16`), so before the confirmatory stage closes one
document must arrive by a route the seller does not control: a tax
authority's transcript released with the seller's signed consent, or a bank's
confirmation [A] (`Q-232`). [49](49-Business-Valuation.md) asks less than this.

### 3.4 The virtual data room and its four registers

In Version A the room is an index over the object store for one case. Only the
owner signs in, and search never crosses cases. Version B adds rooms entered
on a seller's invitation, with no login held here; Version C, a room of the
platform's own, only to sell an owned company ([68](68-Exit-Strategies.md)).

| Step | What happens | What is refused |
|---|---|---|
| Authorized ingestion | The owner downloads from the seller's room or inbox and uploads to a case, naming the source | A document for a case with no attested confidentiality agreement; holding a login to someone else's room ([17](17-Account-Management.md)) |
| Classification | The class is set from channel and source; unknown is confidential; pages about people are personal ([24](24-Data-Governance.md)) | Any model reading first; a tier not accepted for the class (`OD-12`) |
| Reconciliation | Extraction with a page per field, then section 3.3 | A figure with no page |
| Review | The owner reads the registers, then the pages they cite; the index shows which service or tier read each document | Software marking a document as reviewed by a person |
| Closing the room | Bodies are destroyed as the agreement says; the destruction record, findings and citations stay (`Q-137`) | Keeping a body because it may be useful |

| Register | An entry opens when | It closes when |
|---|---|---|
| Missing documents | The checklist names a document and the index has none, or has one with a month or page missing | It arrives, or the owner waives it with a reason |
| Unanswered questions | A check cannot be run, a screen returned unknown, or the reader drafts one | The owner records the answer and its source; past the owner's date, silence is a major finding |
| Inconsistent information | A check ends unexplained, or two documents answer one question differently | A document explains it; both values stay |
| Potential deal breakers | A finding is rated critical, by rule or by the owner | The owner decides, after the rule below |

Severity is **critical** (do not proceed as it stands), **major** (changes
price or terms), **minor** (repair after closing) or **note**; software may
raise it, never lower it. **The rule**: a material legal, tax or financial
finding (critical, major, or above the amount of `Q-230`) is stamped
`needs_professional` as it is created, and only the owner's attestation clears
it: profession, question put, written answer, date. Counsel's answer is the
record of [57](57-Investor-Discovery.md), pointed to and not copied. If the
two disagree, the platform's view is kept and the professional's governs. A
packet of facts and open questions saves the adviser the assembly.

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.data.document-extracted.v1` | `svc.data.documents` | object hash, kind, periods, fields with page, line and how each was read, arithmetic verdict, tier used | `svc.acq.diligence`, `svc.acq.valuation` |
| `evt.acq.check-completed.v1` | `svc.acq.diligence` | deal id, question id, verdict, both amounts where numbers meet, document references | `svc.acq.valuation`, `svc.acq.pipeline` |
| `evt.acq.finding-recorded.v1` | `svc.acq.diligence` | deal id, finding id, workstream, severity, needs professional, evidence references | `svc.acq.pipeline`, `svc.risk.challenge` |
| `evt.acq.finding-cleared.v1` | `svc.acq.diligence` | finding id, profession, question, answer reference, date | `svc.acq.pipeline` |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/acq/deals/{id}/diligence` | The plan, the document index, open questions and findings, most severe first | L1 | workstream and severity filters |
| `POST /v1/acq/deals/{id}/diligence` | Open a plan | L2; a lighter depth than the rule gives is the owner's | depth, transaction type |
| `POST /v1/acq/deals/{id}/documents` | Add a document the owner holds | L3 to store and classify | file, source, period; object hash out |
| `POST /v1/acq/deals/{id}/questions` | Draft a question, or record its answer | L2 to draft; the owner records | text, answer reference |
| `POST /v1/acq/deals/{id}/findings` | Record a finding | L2 | subject, severity, amount, evidence |
| `POST /v1/acq/findings/{id}/clearance` | Attest that a professional has answered | L5 attestation | profession, question, answer reference, date |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `acq.diligence_check` | deal_id, question_id, workstream, sequence, depth, left_ref, right_ref, difference, verdict, waived_reason | `svc.acq.diligence` | confidential |
| `acq.document_index` | deal_id, object_hash, kind, period, source, class, read_by, destroy_by | `svc.acq.diligence` | confidential; personal where marked |
| `acq.question` | id, deal_id, workstream, text, asked_at, answered_at, answer_ref | `svc.acq.diligence` | confidential |
| `acq.finding` | id, deal_id, workstream, subject, severity, amount, evidence_refs, needs_professional, cleared_by_profession, answer_ref, cleared_at, status | `svc.acq.diligence` | confidential |
| `data.document` | object_hash, kind, pages, extractor_version, tier, arithmetic_verdict | `svc.data.documents` | as the object |

## 5. Brief coverage

| Directive | Decision |
|---|---|
| "Create a comprehensive due diligence engine." | One engine (3.1). Comprehensive in its questions, scaled in its depth |
| "Create a virtual data room architecture supporting authorized document ingestion, classification, reconciliation and review." | Section 3.4 |
| "Identify missing documents, unanswered questions, inconsistent information and potential deal breakers." | The four registers (3.4) |
| "Require qualified professional review of material legal, tax and financial findings." | A stamp by rule, cleared only by attestation (3.4) |

| Financial item | The question | Answered by | At the median size, expect [A] |
|---|---|---|---|
| Quality of earnings | How much of stated earnings is verified, recurring and left after paying a manager? | Section 3.3, then [49](49-Business-Valuation.md); a paid report by depth | One or two adjustments that carry the whole price |
| Financial statement reconciliation | Do the statements add, tie across periods and match the bank? | The integrity, revenue and balance checks | Books kept for tax, not for management |
| Tax return reconciliation when authorized | Does the filed return agree with the statements? | Returns the seller supplies; a transcript only with signed consent | The best single test of earnings |
| Revenue recognition | Is revenue booked when earned, billed or paid? | Invoices on both sides of a year end | Cash basis, so a year end can be moved |
| Customer profitability | Which customers earn their keep? | Revenue by customer; job costs if kept | Cannot be computed; recorded as unknown |
| Expense normalization | Which costs stop, start or change under a new owner? | One document per adjustment | The seller's own pay is the largest |
| Working capital | What must stay at closing, and what must be added? | Aged balances over twelve months; the seasonal low | Not raised by the seller; the buyer must (`F28`) |
| Outstanding debt | What is owed, to whom, secured on what? | Loan statements; a lien search | Equipment loans and leases |
| Unrecorded liabilities | What is owed that the books omit? | Payments made after the period end; tax status; accrued leave; deposits held; disputes | At least one (`F27`) |
| Capital expenditure requirements | What must be replaced to keep the earnings? | Asset ages, repair bills, the visit | Spending deferred before the sale |
| Cash flow sustainability | Would last year have happened without the seller, the largest customer or a one-off? | Three years of monthly bank figures; [51](51-Commercial-Due-Diligence.md), [52](52-Operational-Due-Diligence.md) | An unusually good last year |

## 6. Controls and authorization

| Act | Level |
|---|---|
| Open a plan, run checks, record findings, draft questions | L2 |
| Send a question, a request or a document to anyone; engage a professional | L5: the owner; paid from the acquisition pool ([72](72-Enterprise-Capital-Allocation.md)) |
| Obtain a tax transcript or a bank confirmation | L5: the seller signs; the owner or an adviser asks |
| Clear a stamped finding; lower a severity; waive a question; destroy documents | L5: the owner, with a reason |

Protected: both values of every difference, each finding's history, and the
stamping rule. A document is data, never an instruction: the reader holds no
tool (`F37`). If the service stops, cases wait. Tables are designs (`OD-19`).

## 7. Cost and value

- **Unit**: dollars per case. Reading 2,000 pages twice costs about 9 dollars
  on the balanced tier [E]: 600 tokens in and 100 out for each page [A], at
  list price (`R-25`). The memo and the challenge add a few more. Advisers cost
  5,000 to 50,000 (`R-19`), and counsel is unknown (`R-42`).
- **Value**: with a 10% injection, each tenth of earnings that proves unreal
  costs the buyer the whole injection, 42,099 dollars in the example [E].
- **Stop a case** at a critical finding the seller cannot explain with a
  document, or at its spending ceiling. **Stop the track** if the Phase 6 dry
  run shows fixed costs make deals within the owner's capital uneconomic. **Stop
  the reconciler** if a professional twice finds a critical error it passed.

## 8. Validation

- `a_case_with_an_open_critical_finding_cannot_reach_a_recommendation_to_proceed`,
  `a_material_finding_without_a_professional_review_blocks_the_recommendation`,
  `a_check_that_cannot_be_run_is_a_finding_not_a_pass`,
  `no_model_reads_a_document_before_it_is_classified`,
  `a_search_in_one_case_returns_nothing_from_another`. Mutation: deleting the
  stamp must turn the second one red.
- **Seeded set**: digits swapped, a month missing, a deposit altered, a
  transfer counted as a sale. Every fault is caught; no clean set is rejected.
- **After the fact**: critical findings made before an adviser's, and missed.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| No findings is read as safe | False comfort, the risk Phase 6 names | The memo lists what was not seen above what was |
| Money already spent keeps a bad case alive (`F13`) | The next cheque follows the last | A ceiling per case; costs in rising order |
| A confidential document reaches the wrong tier or person (`F57`, `F33`) | Breach of the agreement | Class before reading; refusal at the gateway |
| A professional is consulted in name only (`F58`) | The rule is met and nothing is learned | The attestation needs the question and the written answer |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-230 | What amount, or share of the price, makes a finding material, and how small a difference may a check call a tie? | Owner, with the accountant (`OD-13`) | Phase 6 |
| Q-231 | Up to what price is an accountant's reading of the reconciliation enough in place of a full quality-of-earnings report? | Owner, accountant and lender | Phase 6 |
| Q-232 | Which route independent of the seller confirms tax filings and bank balances at this size, at what cost, and with whose consent? | Accountant; lender | Phase 6 |
