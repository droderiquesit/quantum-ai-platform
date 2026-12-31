# 90 — Compliance and Governance

What the owner may do, who said so and until when, and how the platform's own
rules are kept. **This is not legal advice.** Statements of law here are general
knowledge [A] unless a reference is cited, and each row ends at a professional.
Challenge is in [85](85-Independent-Challenge.md), authorization in
[86](86-Autonomy-Authorization.md), data licences in
[24](24-Data-Governance.md).

## 1. Verdict

- **No finding, no activity.** One short register says which activities are
  permitted, where, by whose answer and until when. It is the source of limit
  `EL-14` ([42](42-Financial-Risk.md)). The mechanism exists: `qip-compliance`
  already refuses a venue or strategy that has no dated permission [V]. It
  needs one more kind of subject. Class `IMPROVE`, priority `P1`, Phase 2.
- **Version A keeps to what needs no licence**: research for the owner,
  simulated trades, and buying a business for the owner's own account.
  Whatever involves another person's money or a fee for advice stays shut.
- **One breach exists today and is larger than recorded.** The purchased
  templates are public. Removing `vendor/templates` would not end it, because
  the landing site is itself one of the three packages (section 3.3). `P0`.
- **Buy advice late, in one batch, with the questions written first.**
- **The rulebook is too long for the one person it binds**: 337 decision
  records, 76 of them never accepted, and 1,584 register rows
  ([02](02-Existing-Architecture-Audit.md)). The scope stays; what is missing is
  one page that says which rule is in force. `CONSOLIDATE`, `P1`.
- **Do not build** a law database, a feed of regulatory news, a policy library
  or a certification programme.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| A register of legal permission that fails closed | `qip-compliance`, `eligibility.rs` | TESTED | A record needs a place, a named grantor and an end date. Kinds: venue, product, entity, jurisdiction, strategy. No kind for an activity [V] |
| The kernel's use of it | `qip-kernel`, `central/factory.rs` | TESTED | Asked before a strategy is promoted, but only if a register was installed. With none, the question is skipped [V] |
| Six controls and a report that lists its own caveats | `qip-compliance`, `plane.rs` | TESTED | Written for the trading side |
| A licence check before a source is read | ADR 0157, `qip-data-finder` | TESTED | "Unknown" is refused |
| A risk file for each model, with limits of use | `qip-compliance`, `model_risk.rs` | TESTED | For models on the trading path |
| Terms, privacy and risk pages | `frontend/landing/app/legal`, and again in the portal | DOCUMENTED | Marked "Not yet reviewed by counsel and not in effect". Governing law is "to be determined" [V] |
| A record of counsel's answers | [57](57-Investor-Discovery.md) | Designed only | Reused here |
| A list of what the owner may and may not do | — | Absent | A search for adviser, broker, securities and privacy law outside this folder finds one line of an old blueprint and one sentence on the company page [V] |

## 3. Design

### 3.1 How a finding opens an activity

```mermaid
flowchart TB
    REQ["A request names its activity and place"] --> F{"A finding for this activity, in this place?"}
    F -->|"none"| U["Unknown: refused"]
    F -->|"expired or withdrawn"| U
    F -->|"refused"| R["Refused, with the reason"]
    F -->|"permitted"| C{"Conditions met?"}
    C -->|"no"| R
    C -->|"yes"| K["Authority kernel: level, limits, signature"]
    U --> Q["A question is drafted for a professional"]
    Q --> P["Counsel, accountant or the published rule, read by the owner"]
    P --> S["The owner signs the finding, with an end date"]
    S --> F
```

1. Four verdicts: permitted, permitted with conditions, refused, unknown.
   Unknown behaves as refused, and so does a missing register.
2. A finding comes from counsel, an accountant, or a rule or contract the owner
   has read. A model may draft the question. It may not give the answer, and
   neither may this document.
3. One finding covers one activity in one place. It ends after a year at most,
   and earlier if the law, the place or the activity changes.
4. Permission is a signature by the owner. Any principal may withdraw one.

### 3.2 The first rows

| Activity | Why the law may care | Verdict now | Who answers |
|---|---|---|---|
| Research and simulated trading for the owner alone | No customer, no advice to anyone, no custody | Permitted on the owner's own reading [A] | Owner, dated |
| Trading the owner's own money by hand on this research | Tax; the broker's terms | Shut by `OD-08`, not by law | Accountant |
| Selling forecasts or a research letter | Investment advice. An impersonal, disinterested, regular publication is excluded (`R-35`) | Unknown | Counsel, before the first paid issue |
| Advice fitted to one person, or running another person's money or a fund | Adviser and fund rules | Refused | Not asked in Version A |
| A fee for introducing a buyer, an investor or a lender | Securities and loan brokerage; some states license business brokers | Refused | Counsel, only if [71](71-Revenue-Generation.md) proposes it |
| Raising money from other people | Securities offering; personal liability | Refused until `OD-14` | Counsel ([57](57-Investor-Discovery.md)) |
| Borrowing to buy a business | True statements to a lender; programme eligibility (`R-62` to `R-64`) | Unknown | Lender, counsel |
| Buying a business in a licensed trade | The licence may not pass to a buyer | Unknown, for each target | The licensing body ([54](54-Legal-Due-Diligence.md)) |
| Splitting the price of an asset purchase | Both sides report it (`R-38`) | Unknown, for each deal | Accountant |
| Employing people in an owned company | Wages, payroll tax, dismissal, contractor status | The owner acts; the platform never does ([62](62-Portfolio-Company-Operations.md)) | Employment counsel, a payroll provider |
| Holding data about sellers, staff or customers | Privacy law follows the person's place | Refused until `Q-138` is answered | Counsel |
| Writing to brokers and business owners | Rules on commercial messages; agreements not to make contact | Permitted when the owner writes each one. Bulk sending refused | Counsel, if that changes |
| Income, sales and payroll taxes | Filing dates and penalties | The platform prepares figures and never files | Accountant (`Q-45`) |
| Reporting who owns a company | The federal duty ended for companies formed in the United States (`R-37`). States, banks and lenders still ask | For each entity | Accountant |
| Forecasting contests | Each contest's rules (`R-34`) | Unknown | Owner, from the rules |
| Publishing this repository | Copyright and licence (`R-39`) | **In breach** | Owner (`OD-10`) |

Data sources are not here. Each has its own licence record
([24](24-Data-Governance.md)), and marketplace terms are `OD-15`.

### 3.3 The breach

The marketplace's licence forbids redistributing an item with its source files,
changed or not, even for free (`R-39`). What the public tree holds [V]:

| Where | What | Counted in `OD-10`? |
|---|---|---|
| `vendor/templates` | 971 files of three packages | Yes |
| `frontend/landing` | Its README calls its visual system "the licensed Fortradex template". 265 tracked style, image and font files | **No** |
| `frontend/portal` | Markup, tokens and a style layer adopted from a second package (ADR 0015) | **No** |

So "take the packages out of the tree", one of the two remedies in `RG-10`, is
not enough by itself. Making the repository private ends the distribution the
same day. The past stays in copies nobody can recall. Order: private, then
replace what is published, then a licence file for the owner's own code
(`Q-290`). The manifest already says Apache-2.0 with no licence file beside it
[V]. Whether that has granted something is a question for counsel [U].

### 3.4 Records: the duty to keep against the duty to delete

| Record | Kept for | Deletion |
|---|---|---|
| The event chain, approvals, findings, challenges | The life of the platform | Never. It holds identifiers and hashes, not documents |
| Books and tax support | What the accountant says; seven years until then [A] | By rule |
| Documents under a confidentiality agreement | What the agreement says (`Q-137`) | Deleted and certified; the hash stays |
| Personal data | As long as its purpose (`Q-138`) | On request or when the purpose ends |
| Legal pages | One copy; none in force until there is a visitor to bind | `CONSOLIDATE` the two sets |

**Nothing that may have to be deleted enters a store that cannot delete.** The
existing Terraform can create an archive locked for seven years
([87](87-Cloud-Infrastructure.md)). In Version A that switch stays off.

### 3.5 Governance of the use of AI

| Rule | What holds it |
|---|---|
| A person answers for every act with an effect outside | The signature ([86](86-Autonomy-Authorization.md)) |
| No model decides about a named person: hiring, dismissal, credit, price | No class of act exists for it |
| Nobody outside is misled about who is speaking | The owner reads and sends. No invented person, no synthetic voice, no message under another name |
| Each model in use has a record: purpose, data classes, accepted terms, evaluation, end date | [31](31-Model-Routing.md), and the existing risk file |
| A model's claim is checked by something that is not the same model | [85](85-Independent-Challenge.md) |
| Confidential material trains nothing | Reader policy and `OD-12`; vendor terms (`R-27`) |
| Rules written for AI are read before the platform serves or employs anyone | A row marked unknown. None was read for this review [U] |

### 3.6 Governance of the platform's own rules

| Instrument | Today | Change |
|---|---|---|
| Direction | Settled on 2026-12-30: v14.0 governs, with its whole scope ([register](decision-register.md)) | Two older texts still say otherwise (`Q-04`). Amend them |
| Decision records | 337, of which 76 proposed | A proposal not accepted in 90 days lapses. It can be proposed again |
| The register | 1,584 rows, none deployed | Every row stays. A row's state comes from evidence, and nobody types one in |
| The owner as a board | Nothing regular | Once a quarter, one page: decisions made, exceptions granted, findings about to end, controls that failed, money |

| Version | Added |
|---|---|
| A | The register, its first sixteen rows, the quarterly page |
| B | An accountant and counsel who receive exports; a calendar of duties for each entity ([67](67-Holding-Company-Management.md)) |
| C | A board pack, an outside auditor, and duties split between people and not only between principals. Entered when a lender, an investor or a law asks |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.gov.finding-recorded.v1` | `svc.sec.policy` | finding id, activity, place, verdict, conditions, end date, approval id | `svc.sec.authority`, `svc.obs.audit` |
| `evt.gov.finding-expiring.v1` | `svc.sec.policy` | finding id, activity, days left, what stops when it ends | the approvals inbox |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/gov/findings` | The register, with ages and end dates | L1 | activity and place filters |
| `POST /v1/gov/findings` | Record a finding, or withdraw one | L5 to permit; L3 to withdraw | activity, place, verdict, conditions, basis, end date |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `gov.activity_finding` | id, activity, place, verdict, conditions, given_by_role, counsel_review_id, basis_ref, granted_at, expires_at, withdrawn_at | `svc.sec.policy` | confidential |

Counsel's document lives in the counsel record of
[57](57-Investor-Discovery.md). The finding points to it. No adviser's name
or account number is stored in the repository.

## 5. Brief coverage

This document has no list of its own in the brief. From section 40 it holds
part of three items; the rest is in [89](89-Security-Architecture.md).

| Item | Part held here |
|---|---|
| Policy enforcement | The legal half: `EL-14` |
| Data classification | How long each class is kept (section 3.4) |
| Audit logging | What an outside auditor could be given |

## 6. Controls and authorization

A finding never authorizes an act. It removes one refusal, and the level, the
limit and the signature still apply. Permission is `L5`. Withdrawal is `L3` and
takes effect at once. Work that depends on an expired finding stops on that
day and does not wait for a meeting. Engaging any adviser is a spending
decision and `L5`.

## 7. Cost and value

The software is one enumeration value, one table and a page. The real cost is
advice, and its price is unknown (`R-42`). Two rules keep it down: ask only
when a door is about to open, and hand over the facts and the questions in
writing. Value: one unregistered activity or one personal liability could cost
more than everything the platform has earned, which is nothing so far [E]. Stop
condition: a row no request has touched for a year is not renewed.

## 8. Validation

`each_of_the_five_subject_kinds_carries_a_record_and_an_absent_one_refuses` and
its three neighbours exist in `qip-compliance/tests/eligibility.rs` [V]; they
were read and not run here. Nothing in section 3 has been built. To add:

- `an_activity_without_a_finding_is_refused`
- `a_process_with_no_register_installed_refuses_to_start`
- `a_finding_for_one_place_does_not_cover_another`
- `work_stops_on_the_day_a_finding_expires`
- `no_service_principal_can_record_a_permission`
- `a_deleted_document_leaves_the_chain_verifiable`
- `nothing_with_a_deletion_duty_enters_a_locked_store`

Mutation for the first: make the default "permitted" and see it fail.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| A finding is read as a guarantee (`F78`) | False comfort | It names who answered, on what facts and until when |
| The law changes between reviews (`F77`) | An expired basis | One year at most; the adviser is asked what would change the answer |
| The register becomes paperwork | Nobody reads it | Sixteen rows; the request path reads it every time |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-361 | Which three questions go to counsel first? The proposal: selling a research letter; what may be stored about sellers and staff; what the Apache-2.0 line in a public manifest has granted | Owner, then counsel | `EL-14`, Phase 8 |
| Q-362 | In whose name were the three template packages bought, and which published files still come from them? | Owner, from the purchase record | `OD-10` |
| Q-363 | How long must books, tax support and deal files be kept in the owner's place? | Accountant (`OD-13`) | Phase 2 |
