# 52 — Operational Due Diligence

How the work gets done, who holds it together, and what stops when the seller
leaves: the operations and the people. The engine, the registers and the rule
on professionals are in [50](50-Financial-Due-Diligence.md); what is changed
after the purchase is in [60](60-Business-Transformation.md) and
[61](61-Post-Acquisition-Planning.md).

## 1. Verdict

- **In a small business the seller is usually the largest operational risk,
  and the price has to pay for replacing them.** In the worked example, work
  that costs 100,000 dollars a year to replace, not 80,000, takes coverage
  from 1.26x to 0.93x [E, section 3.3]. Class `ADD`, priority `P1`, Phase 6.
- **The answer is on site and not in the documents.** The owner spends a day
  or two watching. The platform prepares the questions and keeps the record.
  It has no way to see a workshop.
- **Owner dependency is four holdings, not one score**: the customers, the
  licences, the knowledge and the credit.
- **A saving that does not name what it breaks is not a saving.**
- **People appear as roles.** No name, no individual's pay and no opinion of
  a person enters a register, a prompt or a memo.
- **Do not build**: process mining, a staff survey, a score or ranking of a
  person, or any model's assessment of an employee.

## 2. What exists today

"Process inventory", "standard operating procedure", "headcount", "org chart"
and "job description" match no file in the whole repository outside this
folder [V]. `TESTED` means a test exists; none was run here.

| Thing | Path | State | Use here |
|---|---|---|---|
| Operational risk of a venue | `backend/crates/libs/qip-risk/src/operational.rs` | IMPLEMENTED, TESTED | Its own text says it is "deliberately not a model of process loss, of fraud, of key-person risk", because nothing measures them. The same honesty applies here |
| Runbooks: what it means, first actions, escalation | `docs/ops/runbooks/` | DOCUMENTED | The shape of a written process |
| Supply links as shares; more than the whole is refused | `backend/crates/services/qip-twin/src/business.rs` | IMPLEMENTED, TESTED | Supplier share |
| A paper inventory ledger | `backend/crates/libs/qip-financial/src/commerce.rs` | IMPLEMENTED, TESTED | Simulated goods and a simulated merchant; not a company's stock |
| Process record; map of who holds what | — | Absent | |

## 3. Design

### 3.1 From a visit to a record

```mermaid
flowchart TB
    DOCS["Payroll totals, supplier invoices, rota, licences, insurance"] --> DRAFT["Reader drafts a process list and the questions it leaves open"]
    DRAFT --> VISIT["The owner visits, watches and asks"]
    VISIT --> PROC["Process records: ten to twenty"]
    PROC --> HOLD["Who alone holds customers, licences, knowledge, credit?"]
    HOLD --> COST["Cost of replacing the seller's work"]
    COST --> FIN["svc.acq.financing: coverage with that pay"]
    HOLD --> TERMS["Transition terms, for counsel"]
    PROC --> EXP["Expenses line by line, with what each cut breaks"]
    PROC --> AUTO["Automation candidates for the improvement plan"]
    EXP --> FND["Findings in svc.acq.diligence"]
    FIN --> FND
    TERMS --> FND
```

A process record holds: its name, what starts it, the role that does it, how
often and how long, the system it uses, whether it is written down, the usual
error, and what stops when it stops. Ten to twenty records cover a small
business [A]. The same records feed the plan of
[61](61-Post-Acquisition-Planning.md) and the automation decisions of
[62](62-Portfolio-Company-Operations.md), so the work is done once.

### 3.2 Can the company operate without the original owner?

| What the seller may hold alone | How it is seen | If only the seller holds it | What can be arranged before closing |
|---|---|---|---|
| The customers | Who answers when the five largest call | Revenue leaves with the seller ([51](51-Commercial-Due-Diligence.md) section 3.2) | Introductions; part of the price deferred |
| The licences | The name on the trade licence, certificate or bond | The work may be unlawful on day one [A] | A qualified employee, or a term through counsel ([54](54-Legal-Due-Diligence.md)) |
| The knowledge | The last five exceptions: who solved them, and who writes the quotes | Errors, stoppages, wrong prices | Written processes; a paid transition with dates |
| The credit | Whose personal guarantee stands behind the supplier accounts, the lease and the fuel cards | Terms end at closing and cash is needed on day one | New terms agreed first; the need added to question 7 of [50](50-Financial-Due-Diligence.md) |

The test is a fact, not an opinion: the seller's last two weeks away. What
waited, who rang, what went wrong. A seller who has not been away has
answered the question.

### 3.3 What a replacement costs the deal

From the example of [55](55-Acquisition-Financing.md), at a 10% illustrative
rate [E]:

| Yearly cost of replacing the seller's work | Coverage | Against the 1.25x floor (`R-58`) |
|---|---|---|
| 60,000 dollars | 1.60x | Passes |
| 80,000 dollars | 1.26x | Passes with 816 dollars a year to spare, about half a week of that pay, and fails once the programme's own fee is counted (55, table 7) |
| 90,000 dollars | 1.10x | Fails |
| 100,000 dollars | 0.93x | Fails; what is left does not cover the debt |

If the buyer will not do the seller's job, a hired manager's full cost is in
the model from the first screen, not discovered afterwards (`OD-05`). Two
people are often needed to replace one owner [A], and an unpaid spouse or
relative at work counts as a replacement cost too.

### 3.4 Can expenses be reduced?

| Line | What a cut breaks | Counted as a saving only when |
|---|---|---|
| The seller's own extras | Nothing, if they were extras; a relative on the payroll may do real work | A document shows it, and someone else is named for the work ([49](49-Business-Valuation.md)) |
| Wages | Service, goodwill and the people who hold the knowledge | Never here. A staff reduction is a decision of an employer after closing, and protected |
| Suppliers | Quality, credit terms, speed | Another supplier has quoted for the same goods in writing |
| Insurance | Cover, and possibly a lender's condition [A] | Never by lowering cover |
| Software and subscriptions | The process that runs on it | Its own records show nobody uses it |
| Premises | Walk-in trade; permits | The lease allows it |
| Repairs | The machine | Never. A skipped repair is a cost with a later date |

A saving that passes goes to [60](60-Business-Transformation.md) as an
initiative with a baseline. It does not raise the price the platform supports.

### 3.5 By Version

Version A is a checklist, the visit and the two tables below. Version B turns
the same records into the first process register of an owned company. Version
C keeps one register per company and compares them. No step needs new
software before a real case reaches this stage.

## 4. Contracts

Findings and questions use the records of [50](50-Financial-Due-Diligence.md).
No event is added. In a small business one role is often one person, so the
second table is treated as personal data whenever that is true.

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/acq/deals/{id}/processes` | The process records and who holds what | L1 | role filter |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `acq.process_record` | id, deal_id, name, starts_on, role, frequency, minutes, system, written, usual_error, stops_what | `svc.acq.diligence` | confidential |
| `acq.role_dependency` | deal_id, role, holding, sole_holder, replacement_cost, evidence_ref | `svc.acq.diligence` | confidential; personal where one role is one person |

## 5. Brief coverage

What to expect at the median size is [A].

| Operational item | The question | Evidence | At the median size, expect |
|---|---|---|---|
| Business processes | What are the ten to twenty things this business does? | The visit; process records | Nothing written down |
| Staffing | How many, in which roles, on what terms, and who is hard to replace? | Payroll totals; the rota | A handful of people, some long-serving |
| Management structure | Who decides when the seller is absent? | The last two weeks away | Nobody |
| Owner dependency | Which of the four holdings are the seller's alone? | Section 3.2 | Two or more |
| Vendor concentration | Which supplier could stop the work? | Supplier invoices by share of spend | One or two, on personal terms |
| Operating expenses | Which lines are needed, extra, or missing? | Section 3.4; the ledger | A missing line: work nobody was paid for |
| Supply chain | How long do inputs take, and what is the second source? | Orders against receipts for a year | No second source, and no record of delays |
| Operational bottlenecks | What limits output today: people, equipment, space or orders? | Watching one full day | The seller |
| Service delivery | How often is work late, redone or refunded? | Refunds, warranty visits, credit notes | No measure; refunds are the nearest |
| Business continuity | What happens after a fire, a theft or a long illness? | Insurance policies; backups; keys | Under-insured (`F81`), one set of keys |

| Human capital item | The question | Evidence | At the median size, expect |
|---|---|---|---|
| Employee retention | Who left in three years, from which roles, and why? | Payroll totals by month; the seller | Stable until the sale is known (`F25`) |
| Key person dependencies | Which role, other than the seller's, could stop the business? | The four holdings, asked of each role | One, often on unrecorded promises |
| Management capability | Could anyone here run it for a month? | What was delegated, with dates | Untested. The finding is "untested", not "weak" |
| Compensation structure | What is paid, promised or owed in total? | Payroll reports; leave balances; the seller's statement of promises | Promises nobody wrote down |
| Organizational culture | What do people here do that is not in their job, and would they do it for a stranger? | The visit; turnover | Loyalty to the seller. Recorded as an observation, never as a score |
| Succession requirements | Who takes each critical role, and by when? | The role map | No successor for the seller's own role |
| Training requirements | What must the buyer learn, and what must staff learn, before the seller goes? | Process records marked "seller only" | Weeks of shadowing, which is why the transition needs dates |

## 6. Controls and authorization

| Act | Level |
|---|---|
| Prepare the visit; record what the owner saw | L2 |
| Visit, speak with staff, call a supplier | L5: the owner, with the seller's consent (`Q-237`) |
| Tell an employee anything about their job after a sale | L5, on counsel's advice |
| Decide pay, a role, a hire or a dismissal | L5: material employment decisions are on the protected list ([86](86-Autonomy-Authorization.md)) |
| Score, rank or profile a person | Never |

Payroll enters as one total a month, split by role only where a role holds
three people or more [A]; with fewer, the split is somebody's pay. A file with
names is personal at intake, reduced to those totals, and deleted on the
schedule of [24](24-Data-Governance.md). Insurance is read by a broker the
owner engages, not judged by a model (`Q-238`).

## 7. Cost and value

- **Cost**: the owner's one or two days on site and the travel; a broker's
  review, price unknown [U]; little model spend.
- **Value**: section 3.3. Finding out who does the seller's work, before the
  price is agreed, decides whether the deal passes at all.
- **Stop the case** when the business cannot lawfully run without the seller's
  own licence and the seller will not stay; when coverage fails at a
  replacement's pay and the owner will not do the job; or when the seller
  refuses any transition.

## 8. Validation

- `replacement_pay_enters_coverage_before_any_saving_does`,
  `a_licence_held_only_by_the_seller_is_a_critical_finding`,
  `a_saving_without_a_named_consequence_is_not_counted`,
  `no_register_holds_the_name_or_the_pay_of_one_employee`.
- Mutation: a planted payroll file with one named row must be refused by the
  register. If the reduction to totals is skipped, the test fails.
- After a purchase: processes found in the first thirty days that the record
  had missed. More than one in five [A] means the visit was too short.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| Staff learn of the sale early | The people being counted on leave (`F25`) | Visits arranged with the seller; no contact without consent |
| The seller performs for the visit | A false picture | A second, ordinary day; the refunds and the rota as a check |
| The seller breaks the transition promise (`F26`) | Knowledge and customers are lost | Terms through counsel; part of the price deferred |
| The owner underrates the seller's hours | The replacement cost is too low | Hours are logged for a normal week, and the model shows two rows, not one |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-236 | What does a person who can replace the seller cost in the target's trade and area, and which source is trusted for it? | Research, from official wage statistics; a recruiter's quote | Phase 6 |
| Q-237 | Which staff may be spoken to before signing, by whom, and what may they be told? | Owner, with counsel; the seller | Phase 6 |
| Q-238 | Which insurance do the lender and the trade require, and who reviews it for a deal of this size? | An insurance broker; the lender | Phase 6 |
