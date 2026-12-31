# 62 — Portfolio Company Operations

How the platform would serve a business the owner has bought: what it reads,
what it may do, and what stays with people. The first hundred days are in
[61](61-Post-Acquisition-Planning.md), improvement in
[60](60-Business-Transformation.md), several entities in
[67](67-Holding-Company-Management.md).

## 1. Verdict

- **Nothing here is built until a business is owned.** Class `DEFER`, priority
  `PX`, Version B, Phase 18.
- **The brief calls this autonomous. It should not be.** The platform counts,
  compares, reminds and drafts. People decide and act.
- **The first deliverable is one page a week**: cash, covenant headroom, sales
  against plan, what is owed and what is late, each traced to a record.
- **Nothing flows back.** The company keeps its own books, bank, sign-ins and
  bookkeeper. No connection can write; no payment credential enters here. With
  one company, nothing is centralized either.
- **Do not build** an ERP, a CRM, a payroll or human resources system, a data
  warehouse, or a connector for a system the company does not use.

## 2. What exists today

"Portfolio company", "owned company", "QuickBooks", "Xero" and "NetSuite" match
no file in the whole repository outside this folder. "Shopify", "Salesforce"
and "HubSpot" appear only as icon and colour names in two stylesheets [V].
`TESTED` means a test exists; none was run here.

| Thing | Path | State | Use here |
|---|---|---|---|
| A covenant with headroom, which knows an agreed term from an assumed one | `backend/crates/libs/qip-financial/src/credit.rs` | IMPLEMENTED, TESTED | Reused. Its own "watch" state begins at 10% of headroom, while `EL-11` warns at 15%, so the page compares the headroom itself with the limit |
| Eight books, each with its own budget that no other may borrow | `backend/crates/services/qip-money-engine/src/profit_centre.rs` | IMPLEMENTED, TESTED | For paper trading. The pattern for one budget per company |
| Purchasing, inventory and resale | `backend/crates/libs/qip-financial/src/commerce.rs` | IMPLEMENTED, TESTED | Simulated goods only, and built so that no real merchant fits. Not a company's stock |
| A tenant | ADR 0118, accepted; `tenant_foundation.rs` | IMPLEMENTED, TESTED | There the tenant is a folder of cloud projects, not a company |

## 3. Design

### 3.1 One direction

```mermaid
flowchart TB
    subgraph CO["The company, with its own people and tools"]
        BK["Books, kept by its bookkeeper"]
        BANK["Bank"]
        JOB["Job, shop or order system"]
        PAY["Payroll provider"]
    end
    subgraph PL["The platform, one partition per company"]
        READ["Reader: read-only permission, or a file"]
        REC["Reconciler: books against bank"]
        PAGE["svc.ops.company: the weekly page"]
    end
    BK --> READ
    BANK -->|"statements"| READ
    JOB --> READ
    PAY -->|"one total a month, no names"| READ
    READ --> REC
    REC --> PAGE
    PAGE -->|"cash and covenants"| RISK["svc.risk.enterprise"]
    PAGE --> OWN["The owner"]
    OWN -->|"acts in the company's own tools"| BK
```

### 3.2 Eight separations

| Every acquired business should have | How it is held | What proves it |
|---|---|---|
| Separate identity boundaries | Its own domain, sign-ins and password store. Its people are not users of the platform ([19](19-Identity-Architecture.md)) | A credential issued for one company is refused for another |
| Separate financial records | Its own accounting file and bookkeeper ([44](44-Financial-Accounting.md)) | Every figure carries one company and one source |
| Separate data access controls | One connection, one key and one partition per company | A query without a company is an error, not "all" |
| Separate operating budgets | A budget by month that the owner approved; unused money stays in the company | One company's overspend cannot draw on another's |
| Separate financial reporting | Its own page and monthly close, issued before any total | The total refuses while a company is open |
| Separate risk policies | Its own covenants, minimum cash and customer share; the stricter of its limit and the enterprise's applies | A company limit cannot loosen `EL-11` |
| Separate compliance requirements | Its own calendar of licences, filings, insurance and contract notices ([54](54-Legal-Due-Diligence.md)) | Each date names the person who files |
| Independent operational dashboards | Its page works when every other company's feed is down | A test with one feed stopped |

### 3.3 How a system is connected

1. **A file.** The bookkeeper exports it monthly. Enough for the first closes.
2. **A read-only permission** that the company's own administrator grants and
   can withdraw. The scope is read back from the provider, and a wider one
   than asked for is refused.
3. **A prepared file**, such as a list of payments, that a named person checks
   and releases in the company's own bank tool.
4. **Writing** to a company system is not designed here.

Some small-business products may offer no permission that only reads [U]
(`Q-250`). For those the ladder stops at step 1.

### 3.4 Automate, centralize or lead

Asked of each activity, in this order. The first "yes" decides. With none, the
activity stays as it is, in the company.

1. **Can an error hurt a person, break a promise or lose a licence?** A
   qualified person leads. The platform may draft.
2. **Are the steps the same each time, the input typed and the result
   checkable?** Automate, and show the person the exceptions.
3. **Do two companies do it the same way, and is it better done once?** Try it
   for both for two closes ([63](63-Business-Scaling.md)), then decide.

A shared service is a supplier: a written agreement at an outsider's price
([67](67-Holding-Company-Management.md)), and one interface that records who
asked, for which company, what was read and what it cost. A company can leave.

### 3.5 The weekly page

Cash today and its lowest point in the next thirteen weeks; headroom on every
covenant; sales against plan and against last year; money owed for more than
sixty days; the largest customer's share; what is late; the owner's hours. A
feed that is missing reads "unknown", never last week's figure. It is weekly
because the example of [55](55-Acquisition-Financing.md) leaves 1,320 dollars a
month after pay and debt [E]: one late customer can use it up.

### 3.6 Versions

| Version | Scope |
|---|---|
| A | None. This is a design |
| B | One company: files first, then read-only permissions, the weekly page, the covenant record. A second company only after the tests of 63 |
| C | Several companies; the first shared services, each with its agreement |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.ops.company-report-issued.v1` | `svc.ops.company` | company, period, measures with sources, measures unknown | `svc.ctl.command`, `svc.risk.enterprise` |
| `evt.ops.company-off-plan.v1` | `svc.ops.company` | company, measure, plan, actual, quarters under | `svc.ops.transformation`, `svc.acq.screening`, `svc.ctl.command` |
| `evt.ops.connection-changed.v1` | `svc.ops.company` | company, system kind, step, scope seen, granted or withdrawn | `svc.id.accounts`, `svc.obs.audit` |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/ops/companies` | Companies, state, last close | L1 | — |
| `GET /v1/ops/companies/{id}/reports` | The weekly pages | L1 | period |
| `POST /v1/ops/companies/{id}/connections` | Register a permission the company has granted | L4; the grant is the administrator's own act | system kind, step, secret reference |
| `POST /v1/ops/companies/{id}/covenants` | Enter a term from a signed agreement | L2; in force once the owner confirms it against the page | clause, test, threshold, dates |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `ops.company` | id, entity_ref, deal_ref, owned_since, deputy_role, state | `svc.ops.company` | confidential |
| `ops.company_connection` | id, company_id, system_kind, step, scope_seen, granted_at, withdrawn_at, last_read_at, secret_ref | `svc.ops.company` | confidential |
| `ops.company_report` | company_id, period, measure, value, unknown_reason, source_ref, issued_at | `svc.ops.company` | confidential |
| `ops.covenant` | id, company_id, clause_ref, name, kind, threshold, agreed_or_assumed, test_on, observed, headroom | `svc.ops.company` | confidential |
| `ops.activity_decision` | company_id, activity, answer, reason, decided_by, review_on | `svc.ops.company` | confidential |

## 5. Brief coverage

"Design the platform to support the operation and improvement of acquired
businesses through authorized integrations": section 3.3. The sorting below is
a starting position [A]; each company's own is kept in `ops.activity_decision`.

| Function | Automated by the platform | Centralized | Requires qualified human leadership |
|---|---|---|---|
| Executive reporting | The page, with its links | One format | The owner reads and decides |
| Accounting | Matching books to bank; the list of differences | From the second company | The bookkeeper; an accountant for tax and year end |
| Financial planning | Plan against actual | — | The owner |
| Treasury | Cash in thirteen weeks; bills by due date | Never the cash itself | The owner releases every payment |
| Budgeting | Misses, on the day they happen | — | The owner approves the budget |
| Forecasting | A simple method first, scored against actuals | The method | The owner |
| Sales operations | Quotes sent, answered, won; time to reply | — | Whoever sells |
| CRM | Nothing. The job system or a list is enough at first [A] | — | Whoever sells |
| Marketing analytics | Where each new customer came from | From the third | The owner |
| Customer service | Counts of complaints and repeat visits; drafts | — | People the customers know |
| Product management | Margin by product or job type | — | The owner |
| Project management | Promised against actual dates | — | The person running the job |
| Human resources administration | Reminders of dates; no personal files | From the third, by an outside provider | The owner, with employment counsel |
| Procurement | Unit prices over time | Joint quotes from the second | The buyer |
| Vendor management | Renewal and notice dates | From the second | The owner |
| Inventory management | Stock against sales; a reorder list | — | The person who counts it |
| IT operations | Backup and access checks ([53](53-Technology-Due-Diligence.md)) | From the second | An outside provider under contract |
| Software development | Only where the company sells software, by the rules of [76](76-Autonomous-Engineering.md) | — | A qualified engineer reviews |
| Compliance | The calendar and its warnings | The shape, not the duties | The person who signs the filing |
| Business intelligence | Questions over the company's own partition | The tool, never the data | The owner |

"Evaluate integrations with appropriate" systems:

| System | What would be read | Decision |
|---|---|---|
| Accounting systems | Ledger, invoices, balances | First. Everything else must agree with it |
| Banking systems | Statements and balances | Second: files, then a read-only permission. Never one that can pay |
| Payroll systems | One total a month. In a firm of five, a total by role is somebody's pay | A file (`Q-138`) |
| Service management platforms | Jobs promised, done, repeated | Third, where the company has one |
| E-commerce systems | Orders, refunds, fees | Where it sells online |
| CRM platforms | Quotes and their dates | A file, if one is in use |
| ERP platforms | Its ledger, as an accounting system | Unlikely at this size [A] |
| Cloud providers | The monthly bill, backup status | Software companies only |
| Collaboration platforms | Nothing. Mail and chat are personal, and no decision here needs them | Refused |
| Data warehouses | Nothing to read, and none is built ([23](23-Data-Architecture.md)) | Refused |

"Shared services should operate through controlled, auditable interfaces", and
"The platform should identify which activities can be automated, which can be
centralized and which require qualified human leadership": section 3.4.

## 6. Controls and authorization

| Act | Level | What the platform may do |
|---|---|---|
| Read, reconcile, report, warn | L1, L2 | All of it |
| Material employment decisions | L5: the owner, with counsel | Nothing about a named person: no score, no ranking, no suggestion |
| Contracts | L5: the owner | Summarize; list questions |
| Payroll changes | L5: the owner, in the provider's tool | Show the total |
| Financial transfers | L5: a named person, in the bank's tool | Prepare the file |
| Regulatory submissions | L5: the person who signs | Remind, with the document list |

[86](86-Autonomy-Authorization.md) does not list payroll changes or regulatory
submissions among its nineteen. They are held at the same level here.

## 7. Cost and value

This opens Version B, the 1,000 dollar scenario of [93](93-FinOps.md); the
company pays for its own software and bookkeeper. The value is seeing trouble
before the lender does. **Stop**: a plan missed two quarters running stops any
second purchase; a feed wrong twice in a quarter goes back to a monthly file; a
page left unread for a month becomes a monthly one.

## 8. Validation

- `no_connection_to_an_owned_company_holds_a_write_scope`; mutation: widen the
  scope in the fixture, and it must be refused.
- `one_companys_data_is_never_returned_for_another`; mutation: drop the filter.
- `a_missing_feed_reads_as_unknown_and_never_as_last_weeks_figure`,
  `a_forecast_covenant_breach_raises_an_alert`,
  `a_payroll_file_that_holds_names_is_refused`.
- Measure: days to close; figures corrected after issue; owner-hours.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| A "read-only" permission can write | A program changes a company's books | Scope read back at each sign-in, or files only |
| A company's credential leaks (`F46`) | Its records are exposed | One per company; its administrator withdraws it |
| The total hides one failing company | Late rescue | Company pages first, the total last |
| Staff feel watched | Trust goes, and perhaps the law is broken | No mail, chat, location or measure per person |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-250 | Which systems does the company use, and does each offer a permission that only reads? | Owner, with the company's bookkeeper | Phase 18 |
| Q-251 | Which covenants, reports and test dates does the signed loan agreement hold? | Lender and counsel, asked by the owner | Phase 18 |
| Q-252 | What must staff be told, and what may not be read, where the company works? | Counsel | Phase 18 |
