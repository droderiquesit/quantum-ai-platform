# 44 — Financial Accounting

The books: what they record, how a real dollar is kept apart from a simulated
one, and how a month is closed. What the cash is for is in
[41](41-Capital-Management.md) and
[72](72-Enterprise-Capital-Allocation.md); platform cost by cause is in
[93](93-FinOps.md); the acts behind real entries are in
[43](43-Financial-Execution.md).

## 1. Verdict

- **Three double-entry ledgers exist and none has recorded a real dollar.**
  The first is the posting model in `qip-contracts`, its logic in
  `qip-portfolio` and its single writer `qip-ledgerd`. The second,
  `qip-daily-mandate`, is linked since 2026-12-30: the kernel uses it to serve
  the day's simulated result, and refuses if it disagrees with the book. The
  third, `qip-money-engine`, is linked by nothing [V]. Class `CONSOLIDATE` to
  one, priority `P1`.
- **The money engine is not wired in.** A second general ledger beside the
  first is how two sets of books disagree. Its two good rules move onto the
  one posting model: a close that refuses any unexplained difference, and a
  tax rule that is an error when missing and never a zero. The rest is
  connected as the plan of record says (`BL-023`), and never its ledger.
- **Real and simulated money become different types**, so that adding them
  does not compile. Half of this exists. The ledger can book only a fill it
  has proven to be simulated, and there is no type for a real one [V].
- **A real entry exists only with evidence**: a statement line, or an
  attestation waiting for one. No model can create a real entry, and no job
  can infer one.
- **These are control books and not the legal record.** The owner's
  accountant works in ordinary accounting software. The platform's books must
  agree with it, and when they do not, the platform's are wrong.
- **Do not build**: a tax calculator, invoicing, payroll, depreciation
  schedules, or a general ledger for an owned company.

## 2. What exists today

| Thing | Path | State | Disposition |
|---|---|---|---|
| Posting contract: balanced postings in units, one economic event each | `backend/crates/libs/qip-contracts/src/ledger.rs` | TESTED | `KEEP`: the one model |
| Posting logic for a simulated fill, exact or refused | `backend/crates/libs/qip-portfolio/src/ledger.rs` | TESTED | `KEEP`; the pattern for a real entry |
| Single writer, with a local store and a distributed one behind one port | `backend/crates/apps/qip-ledgerd` (ADR 0100) | TESTED | `KEEP` the store and the port; the lean process hosts them |
| Custody compared with what is booked | `qip-contracts/src/ledger/custody.rs` | TESTED | `KEEP`; the shape of statement matching |
| Money engine: profit centres, cost to edge, close, tax rules | `backend/crates/services/qip-money-engine`, 3,300 lines of source | TESTED, linked by nothing | `CONSOLIDATE`: `close.rs`, `tax.rs` and `cost.rs` post through the one model; its own ledger is not connected |
| Daily mandate's own ledger | `backend/crates/services/qip-daily-mandate/src/ledger.rs` | TESTED; read by the kernel for `GET /pnl` since 2026-12-30 | `KEEP` as a second count that must agree with the book. Never a second record. The quota ends with `OD-20` ([41](41-Capital-Management.md)) |
| Exact attribution (ADR 0007) | `qip-learning-engine` | TESTED | `KEEP` |
| A marker that a fill is simulated | A flag on the fill, set from what the venue adapter says of itself | TESTED | Replaced as a source of truth ([39](39-Paper-Trading.md)) |
| A real account, statement, period, receipt or tax set-aside | — | Absent | Section 3 |

ADR 0113 moves the ledger of record to a distributed database that the
single-host Version A does not need. Version A keeps the same port on its
local store. That needs no change to the ADR while no such database is
deployed, and `OD-19` decides what happens after.

## 3. Design

### 3.1 Two kinds of money

```mermaid
flowchart TB
    subgraph REAL["Real"]
        SL["Statement line, hashed"] --> RE["Real entry"]
        AT["Owner attestation"] --> UN["Real entry, unconfirmed"]
        UN -->|"matched to a line"| RE
    end
    subgraph SIM["Simulated"]
        PF["Proven simulated fill"] --> SE["Simulated entry"]
    end
    RE --> RB["Real books, per entity"]
    SE --> SB["Simulated books, per strategy"]
    RB --> RR["Reports in dollars"]
    SB --> SR["Reports labelled PAPER TRADING"]
    RB -.->|"no conversion exists"| SB
```

An amount carries its kind in its type. The two types have no common
addition, no conversion and no shared table. Stored and transmitted amounts
carry the kind as a field, and a record without one is refused. That matters
most at the edge, where a type is lost: a file, a report, a page on a phone.

| Rule | Reason |
|---|---|
| The only constructor of a real amount takes evidence | An idea about money is not money |
| A page shows one kind, or shows both in separate panels with a label | `F79`, a decision on money that does not exist |
| A comparison across kinds is a ratio or a rate, never a sum | "The strategy made 4%" is meaningful; adding it to a bank balance is not |

### 3.2 The entry

| Field | Rule |
|---|---|
| Entity | The person, the platform's own entity if one exists, or one owned company. Never netted |
| Effective date, and recorded date | When it was true, and when the books learned it |
| Postings | Two or more; debits equal credits exactly in every currency |
| Account and pool | Cash accounts are named by institution and pool, so a pool balance is a query |
| Evidence | The hash of the statement or document. Required for a real entry |
| External reference | Unique per institution. A second entry with the same one is refused |
| Cause | The approval, renewal, deal or obligation behind it, or "unplanned" |
| Correction | A reversing entry. Nothing is edited and nothing is deleted |

### 3.3 The chart of accounts

Few accounts, chosen with the accountant before Phase 10 (`OD-13`):

| Class | Accounts in Version A |
|---|---|
| Assets | Cash, by institution and pool; bills; prepaid balances at providers |
| Liabilities | Tax set-aside; cards; amounts owed to the owner |
| Income | One account per revenue experiment ([71](71-Revenue-Generation.md)); interest |
| Expenses | The FinOps categories of [93](93-FinOps.md); search and diligence costs by deal; adviser fees |
| Equity | Contributions and withdrawals by the owner |

The brief's eight pools are a dimension on cash, not eight balance sheets.
Search costs are kept per deal, so that a failed search shows what it cost
(`F13`, `F14`).

### 3.4 The monthly close

1. **Import** every statement of every account inside the perimeter
   (`Q-41`). A missing statement stops the close.
2. **Match** lines to entries. An exact match closes itself. Everything else
   is listed.
3. **Reconcile the cost ledger**: the sum of cost entries for the month
   equals the expense accounts, to the cent.
4. **Set tax aside.** Each kind of income has a rule row: a rate, its source,
   and who supplied it. A missing rule stops the close. The accountant owns
   the rate, and the platform owns the arithmetic.
5. **Compare** pool balances with the projection of
   [41](41-Capital-Management.md).
6. **Close** only at zero unexplained difference. The owner signs. A closed
   period changes only by an entry in a later one.
7. **Export** the period in a form the accountant can open.

A difference of one cent blocks a close. That rule is already in the money
engine's test, `a_one_unit_break_blocks_the_subledger_close_and_records_a_break_and_incident`,
and it is the reason to keep that module's idea.

### 3.5 Owned companies

A company keeps its own books in its own accounting software, with its own
bookkeeper. The platform reads them, reconciles what it read to that
company's bank, and reports. It never writes to them
([62](62-Portfolio-Company-Operations.md)). Consolidation is a report over
separate entities, produced when an accountant asks for it.

### 3.6 Versions

| Version | Books |
|---|---|
| A | One posting model; the local store; one or two entities; statements from files |
| B | Read-only connections to accounting software and banks, per company, authorized by the owner |
| C | Audited statements by an outside firm; the platform's books are evidence, not the opinion |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.acct.entry-posted.v1` | `svc.acct.ledger` | entry_id, entity, kind, effective_on, cause, evidence_hash, confirmed | `svc.acct.capital`, `svc.risk.enterprise`, `svc.obs.audit` |
| `evt.acct.statement-imported.v1` | `svc.acct.ledger` | statement_id, institution, period, lines, opening, closing, hash | `svc.acct.capital` |
| `evt.acct.reconciliation-break.v1` | `svc.acct.ledger` | break_id, entity, account, amount, age_days | `svc.risk.enterprise`, `svc.ctl.command` |
| `evt.acct.period-closed.v1` | `svc.acct.ledger` | entity, period, closing_digest, signed_by | `svc.ctl.command`, `svc.obs.audit` |

| Path | Purpose | Level | Fields |
|---|---|---|---|
| `GET /v1/acct/entries` | Entries by account, period or cause | L1 | entity, account, from, to; the kind is in every row |
| `POST /v1/acct/entries` | Post an entry with evidence | L3 for a statement match; L5 for a protected act | postings, evidence_hash, external_ref, cause |
| `POST /v1/acct/statements` | Import a statement file | L2 | institution, account, period, file hash |
| `GET /v1/acct/breaks` | Open differences, oldest first | L1 | entity, minimum age |
| `POST /v1/acct/periods/{period}/close` | Close a period | L5: the owner signs | entity, closing_digest |

| Table | Key columns | Owner | Class |
|---|---|---|---|
| `acct.entity` | id, name, kind, base_currency, opened_at | `svc.acct.ledger` | confidential |
| `acct.account` | id, entity, class, institution, pool, currency | `svc.acct.ledger` | confidential |
| `acct.entry` | id, entity, money_kind, effective_on, recorded_at, cause, evidence_hash, external_ref, confirmed, reverses | `svc.acct.ledger` | confidential |
| `acct.posting` | entry_id, account_id, side, amount, currency | `svc.acct.ledger` | confidential |
| `acct.statement` | id, institution, account_id, period, opening, closing, file_hash | `svc.acct.ledger` | confidential |
| `acct.statement_line` | statement_id, line_no, booked_on, amount, external_ref, matched_entry_id | `svc.acct.ledger` | confidential |
| `acct.reconciliation_break` | id, account_id, amount, opened_at, resolved_at, resolution | `svc.acct.ledger` | confidential |
| `acct.tax_rule` | income_kind, rate, basis, source, supplied_by, effective_from | `svc.acct.ledger` | confidential |
| `acct.period_close` | entity, period, closing_digest, signed_at, signature_ref | `svc.acct.ledger` | confidential |

An institution account is stored under a name the owner gives it. The account
number is not stored (`F46`).

## 5. Brief coverage

| The brief's words | Where it is met |
|---|---|
| Maintain double-entry accounting and reconciliation where appropriate. | Sections 3.2 and 3.4. It is appropriate for every real dollar inside the perimeter, and for nothing outside it |
| Financial ledger reconciliation | The monthly close at zero difference |
| Balance verification | Opening and closing balances of each statement against the books |
| Duplicate transaction prevention | Unique external reference per institution; one entry per approval |
| Treasury | Cash by institution and pool, read by [41](41-Capital-Management.md) |
| Taxes where applicable | A set-aside from rules the accountant supplies; never an opinion |

## 6. Controls and authorization

| Act | Level | Note |
|---|---|---|
| Read the books; import a statement | `L1`, `L2` | |
| Post a match between a line and an expected entry | `L3` | Reversible by a reversing entry |
| Post an entry for a protected act | `L5` | Only after an attestation ([43](43-Financial-Execution.md)) |
| Book the first real receipt | `L5` | Opens with `OD-21`. Income that is not booked breaks the fourth of v14.0's locks (section 59.2) |
| Close a period; add an account; change a tax rule | `L5` | The owner; the rate comes from the accountant |
| Edit or delete an entry | Not available | |

The books have one writer. The authority service, the risk plane and the
challenger can read them and cannot post to them. If the chain check fails,
posting stops and allocation stops with it (`F66`).

## 7. Cost and value

- **Cost**: storage and arithmetic, no model calls. Classifying an unmatched
  line may use a small-tier model to suggest an account; a person accepts it.
  The accountant's review of the chart is outside the platform's budget and
  is not priced here (`OD-13`).
- **Value**: every later decision reads these numbers. The allocation rule,
  the runway, the limits and the break-even all inherit any error made here.
- **Stop condition**: two months that will not close. Phase 17 may not start
  ([107](107-Implementation-Roadmap.md)).

## 8. Validation

Run for this review on 2026-12-30 with `cargo test -p qip-money-engine -p
qip-daily-mandate -p qip-portfolio --no-fail-fast`: every result line read
`ok` with 0 failed. That shows the three crates do what their own tests say.
It says nothing about real money, which none of them handles.

New:

- `a_real_amount_and_a_simulated_amount_cannot_be_added`: a compile-fail
  test, which is gate `RG-18`.
- `a_record_without_a_money_kind_is_refused_when_read_back`
- `a_real_entry_without_evidence_cannot_be_constructed`
- `a_second_entry_with_the_same_external_reference_is_refused`
- `a_one_cent_difference_blocks_the_close`
- `a_kind_of_income_with_no_tax_rule_blocks_the_close`
- `a_closed_period_changes_only_by_a_later_entry`
- `replaying_the_journal_produces_the_same_balances`
- Mutations: round the difference before comparing; default a missing tax
  rule to zero; accept a duplicate reference. Each must fail its own test.
- Measure: breaks per close, days to close, share of lines matched without a
  person.

## 9. Risks and open questions

| Risk | Consequence | Mitigation |
|---|---|---|
| Simulated profit is read as income (`F79`) | A decision on money that does not exist | Types, separate panels, a label on every report |
| Books and accountant disagree (`F73`) | Nobody knows which is right | The accountant's record wins; the break is explained in the close |
| Tax is not set aside (`F76`) | A bill with no cash behind it | A missing rule stops the close |
| Personal and business money mix (`F82`) | Liability and tax problems | One entity per entry; a line that fits neither is a break |
| The ledger becomes a product | Months spent on accounting software | Section 1's list of what is not built |

| Q | Question | Who answers | Blocks |
|---|---|---|---|
| Q-89 | Does a legal entity exist for the platform's income and costs, or is everything the owner's own for now? | Owner, with the accountant (`OD-13`) | Phase 8 |
| Q-90 | Which accounting software does the accountant want exports for? | Owner's accountant (`OD-13`) | Phase 10 |
