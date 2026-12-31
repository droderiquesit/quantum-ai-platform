# 53 — Technology Due Diligence

What the target runs on, who controls it, and what must be spent to keep it
running. The engine, the registers and the rule on professionals are in
[50](50-Financial-Due-Diligence.md); the platform's own technology choices are
in [100](100-Technology-Selection.md) and its own security in
[89](89-Security-Architecture.md).

## 1. Verdict

- **For most targets this is an hour's work around one hard question: in whose
  name are the accounts?** The domain, the mail, the phone numbers and the
  accounting file of a small business are often the seller's own [A]. A buyer
  without them cannot reach a customer on day one. Class `ADD`, priority `P1`,
  Phase 6.
- **Two tracks, and they do not mix.** A business that uses technology gets a
  checklist. A business that sells its own software gets an engineer the owner
  engages, because a program nobody has built from source is a claim.
- **Nothing of the target's is touched.** No login, no scan, no probe, by
  anyone acting for the platform. Testing a system one does not own can be an
  offence [A].
- **What must be replaced to keep the earnings lowers the price. What might
  improve them does not raise it.** In the worked example each 1,000 dollars
  of yearly cost the seller has avoided takes about 5,600 dollars off the
  price the debt can support [E, section 3.3].
- **Do not build**: a scanner of other people's systems, a code-quality score,
  or a technology rating of a business.

## 2. What exists today

"Technical debt", "end of life", "domain registrar", "penetration test" and
"software licence" match no file in the whole repository outside this folder
[V]. The gates below guard this platform's own code; they are a habit to
copy, not a tool that reads a target's.

| Thing | Path | State | Use here |
|---|---|---|---|
| Search for committed credentials | `scripts/check-secrets.sh` | IMPLEMENTED | The first question to ask of any code: does it contain keys? |
| Every dependency on a reasoned list | `scripts/check-dependencies.sh`, `scripts/dependency-allowlist.txt` | IMPLEMENTED | Reads this repository's lockfile only |
| Known faults, licences and a bill of materials | `Makefile` targets `audit`, `deny`, `sbom`; `backend/deny.toml` | IMPLEMENTED | Rust only; a target will usually be written in something else [A] |
| A sandbox for running code that is not trusted | — | Absent | Proposed for research only ([33](33-Scientific-Discovery.md), `OD-17`) |
| Inventory of a company's systems and accounts | — | Absent | |

## 3. Design

### 3.1 Two tracks

```mermaid
flowchart TB
    Q1{"Do customers pay for software this business wrote?"}
    Q1 -->|"no: a user of technology"| KEYS["In whose name is each account?"]
    Q1 -->|"yes: a seller of software"| AUTH["Who wrote it, and did each author assign it?"]
    KEYS --> BACK["Has a backup been opened, not described?"]
    BACK --> AGE["What must be replaced within two years?"]
    AUTH --> BUILD["Can a stranger build and run it from source?"]
    BUILD --> PARTS["What is inside it, under which licences?"]
    PARTS --> RUN["What does one customer cost to serve?"]
    RUN --> KEYS
    AGE --> COST{"Needed to keep the earnings?"}
    COST -->|"yes"| PRICE["Required spend: lowers the price"]
    COST -->|"no"| IDEA["Improvement: counted at zero, document 60"]
    AUTH -->|"no assignment"| CRIT["Critical finding, for counsel"]
```

### 3.2 In whose name are the accounts?

| Account | If it stays with the seller | Settled before closing |
|---|---|---|
| Domain name | The site and all mail can stop | Moved to an account the company owns |
| Mail and shared files | Customers' messages reach the seller | An administrator role for the company, not a person |
| Phone numbers, map and directory listings | Calls and leads go elsewhere | Written transfer with each provider |
| Accounting file | No books on day one, and no history | Ownership of the subscription and a full export |
| Card processing and online store | Money stops arriving. A processor may want a new account for a new owner [A] | The application, made in time |
| Job, booking or till system | Open orders are lost | Contract assignable, or a tested export |
| Programs licensed to a person | They stop | New licences, priced |

No password passes through the data room. One that appears in a document is
redacted at intake, reported to the owner and treated as leaked
([24](24-Data-Governance.md), `F46`). At closing, access moves from person to
company, into the company's own password store. The platform never holds it.

### 3.3 Required spend is not improvement

One question separates them: if nothing is done, do the earnings fall within
two years? If yes, the cost is required and enters the price. If no, it is an
idea and goes to [60](60-Business-Transformation.md).

The arithmetic, from the table in [49](49-Business-Valuation.md) section 3.3
[E]: verified earnings of 155,921 dollars support 425,558, and 140,329 support
338,160. The difference is 87,398 dollars of price for 15,592 of earnings, or
5.6 to one. So a system the seller stopped paying for, which costs 5,000
dollars a year to put right, takes about 28,000 dollars off the price the debt
can support. The 5,000 is an illustration, not an estimate of any system.
One-off replacements are added to the cash needed at closing instead.

### 3.4 When the software is the product

| Question | Evidence | Who judges |
|---|---|---|
| Did every author assign the work to the company? | A signed assignment for each author named in the history | Counsel ([54](54-Legal-Due-Diligence.md)) |
| Does it build and run from source, on a clean machine, by a stranger? | A build the reviewer did | The engineer the owner engages (`Q-239`) |
| What is it made of? | A bill of materials with licences and known faults, made from a copy, after written permission | The same engineer |
| What does a customer cost to serve? | Cloud and support invoices against customers by month | Arithmetic |
| What breaks, how often, and who repairs it? | Support tickets and incident notes by month | Reading |

Code from a seller is untrusted. It is never run on a machine that can reach
the owner's accounts or this platform. It is also confidential, so which model
tier may read it is the same question as for any document (`OD-12`, `Q-240`),
and what a model says about it is a list of questions for the engineer, not a
finding.

### 3.5 By Version

Version A: the checklist for users of technology, and an engaged engineer for
sellers of it. Version B: a bill of materials made in an isolated sandbox,
only if a software purchase is live and `OD-17` has been accepted for that
use. Version C: nothing more until a second software company is owned.

## 4. Contracts

Findings and questions use the records of [50](50-Financial-Due-Diligence.md).
No event is added. The table has no credential column, on purpose.

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/acq/deals/{id}/systems` | The target's systems, holders and required spend | L1 | kind filter |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `acq.system_record` | id, deal_id, kind, purpose, account_holder, monthly_cost, supported_until, restore_tested_at, required_spend, evidence_ref | `svc.acq.diligence` | confidential |

## 5. Brief coverage

| Item | A business that uses technology | A business that sells software | Evidence |
|---|---|---|---|
| Software architecture | Not asked | Can a new engineer explain it after a week, and change it without the author? | The reviewer's build and one small change |
| Infrastructure | Computers, network, tills and phones: age and who mends them | Where it runs, what one failure stops, what is set up by hand | System list; invoices |
| Cloud expenses | Subscriptions paid monthly, including those on the seller's card | Cost per customer, and its slope as customers grow | Twelve invoices |
| Technical debt | Systems no longer supported, priced as required spend | Work needed only to stand still, priced the same way | `supported_until`; the reviewer's list |
| Software licensing | Is each program paid for, and in the company's name? | Do the licences of its parts allow it to be sold this way? | Licence records; the bill of materials |
| Intellectual property ownership | Name, logo, site and photographs | Every author's assignment. A gap is critical | Documents, then counsel ([54](54-Legal-Due-Diligence.md)) |
| Data quality | Are customers, stock and jobs recorded once and correctly? | The same, plus what users were promised about their data | A sample of fifty records against paper [A] |
| Existing integrations | What is typed twice, and what breaks if a system changes? | Which outside service could end the product by changing its terms | The process records of [52](52-Operational-Due-Diligence.md) |
| Operational resilience | Has a backup been restored, with a date? | The same, plus the longest outage in a year | A restore the seller performs and shows |
| Security governance | Shared passwords, former staff with access, payment fraud | Known faults, who can reach customer data, past incidents | Seller's answers in writing; no testing by the buyer |
| Technology modernization requirements | Only what the earnings need within two years (3.3) | The same | Required spend, with a quote |

## 6. Controls and authorization

| Act | Level |
|---|---|
| Fill the system list from what the seller supplied | L2 |
| Ask the seller for an export, a restore or a copy of the code | L5: the owner sends it |
| Read a copy of the code with a model | L2, at a tier accepted for the class, if the agreement allows it |
| Run a tool over a copy | L2 in an isolated machine, with the seller's permission on file |
| Log in to, scan or probe any system of the target | Never |
| Receive, store or pass on a password | Never |

If the owner is offered a login "to have a look", the answer is no: whatever
goes wrong afterwards happened while a stranger had access.

## 7. Cost and value

- **Cost, first track**: an hour or two of the owner's time and a few
  questions. No paid review. **Second track**: an engineer's days, price
  unknown [U].
- **Value**: section 3.3 for what the seller stopped paying for; section 3.2
  for not losing the mail, the phones or the books on day one.
- **Stop the case** when the seller cannot show who controls the domain and
  the accounting file, or, for a software business, when an author cannot be
  found or will not assign, or when nobody but the author can build it.
- **Stop the review** when it starts to list things the business could do
  better. That is another document.

## 8. Validation

- `no_system_record_holds_a_credential`,
  `a_backup_that_was_never_restored_is_recorded_as_unknown`,
  `required_spend_lowers_the_supportable_price_and_an_improvement_changes_nothing`,
  `no_tool_reads_a_targets_code_without_a_recorded_permission`.
- Mutation: a planted improvement entered as negative cost must leave the
  supportable price unchanged. If it moves, the separation is broken.
- After a purchase: accounts that turned out to be in the seller's name after
  closing. The target is none.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| The seller forgets an account in their own name | Something stops weeks later | The list is built from twelve months of card statements, not from memory |
| Required spend is presented as an opportunity | The buyer pays for the seller's neglect | The two-year question, asked of each item |
| Code from a seller does harm when run | The owner's accounts are exposed | An isolated machine with no credentials |
| A clean review of software is read as a sound business | The product works and nobody buys it | [51](51-Commercial-Due-Diligence.md) decides first |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-239 | Who reviews the code of a software business, at what price, and how independent of the seller? | Owner (`OD-13`) | Phase 6 |
| Q-240 | Does a usual confidentiality agreement let a model read source code, and at which tier? | Counsel (`OD-12`) | Phase 6 |
