# 103 — API Contracts

The conventions every path follows, how a request is authorized, how a
refusal is expressed, and the index of every path this set declares.
Each path is declared once, in the capability document that owns it; the
index below is generated from those rows. Events are in
[104](104-Event-Schemas.md), tables in [105](105-Database-Design.md).

## 1. Verdict

- **One API, served by the one process, under `/v1/<schema>/`.** The
  path's first segment is the schema that owns the state, which is also
  the plane that owns the service. Class `ADD` for the new domains,
  `KEEP` for the existing conventions; priority `P1`.
- **The existing refusal model is kept.** Five status codes mean five
  different things a caller can do, and the repository already learned
  why: a storage failure once answered as a conflict and an operator
  re-authenticated against a full disk [V].
- **Every changing call carries an idempotency key and a level.** A path
  that changes money, authority or anything outside the platform does
  not perform the act: it files a request with the authority kernel.
- **No path performs an outside act.** There is no "send", "submit",
  "sign", "pay" or "place order" path in this set. The nearest are
  "draft" and "record what the owner reports".
- **What should not be built:** a public API, a second protocol, a
  gateway product, generated client libraries. One browser client reads
  this.

## 2. What exists today

| Thing | Path | State |
|---|---|---|
| A hand-written HTTP/1.1 server and router | `backend/crates/libs/qip-transport`, `backend/crates/apps/qip-api/src/routes.rs` | IMPLEMENTED, TESTED |
| Refusal status by error class: 400, 404, 409, 500, 503 | `refusal_status` in `backend/crates/apps/qip-api/src/registration_views.rs` | IMPLEMENTED, TESTED |
| Refusal body `{"error": "<what to do instead>"}` | `refusal` in the same file | IMPLEMENTED |
| 401, 403 and 429 for identity, role and rate | `backend/crates/apps/qip-api/src/console.rs`, `routes.rs` | IMPLEMENTED |
| An inventory of existing paths | `docs/api-service-inventory.md`, `backend/crates/apps/qip-api/src/openapi.rs` | DOCUMENTED |
| Paths for accounts, acquisitions, capital pools, costs, authority | — | Absent |

## 3. Design

### 3.1 One request

```mermaid
%%{init: {"sequence": {"wrap": true, "width": 130, "actorMargin": 30}}}%%
sequenceDiagram
    participant U as Owner or agent
    participant A as API
    participant P as svc.id.principals
    participant K as svc.sec.authority
    participant S as Owning service
    participant DB as PostgreSQL
    U->>A: METHOD /v1/schema/... with identity and idempotency key
    A->>P: who is this, and in what role
    P-->>A: principal, or 401
    A->>K: may this principal do this at its level
    alt allowed at L1 to L3
        K-->>A: allowed
        A->>S: perform
        S->>DB: state and event in one transaction
        S-->>A: result
        A-->>U: 200 or 201
    else needs approval, L4 or L5
        K-->>A: filed as an action request
        A-->>U: 202 with the request identifier
    else refused
        K-->>A: denied, with the rule
        A-->>U: 403 or 409 with what to do instead
    end
```

### 3.2 Conventions

| Subject | Rule |
|---|---|
| Path | `METHOD /v1/<schema>/<resource>`; nouns, plural; identifiers in braces |
| Version | `/v1` in the path; a breaking change is `/v2` beside it for one release |
| Identity | Every call names a principal; there is no anonymous path except health |
| Level | Each path's row states the lowest level that may call it; the kernel enforces it, not the handler |
| Idempotency | Every `POST`, `PUT`, `PATCH`, `DELETE` carries a key; the same key with the same body returns the first result; with a different body it is refused |
| Time | Timestamps in UTC; every record returns both the time it was true and the time it was recorded |
| Money | A decimal string and a currency, with `real` or `simulated` stated; never a float (`BP4-D14`) |
| Lists | Cursor paging; a stated maximum page; stable order |
| Classification | A response never includes a field above the caller's clearance; the field is omitted and named in `withheld` |
| Evidence | Any figure in a response can be followed to its source through a `provenance` link |
| Long work | Returns 202 and a case identifier; progress is read, never pushed by callback |
| Outside content | Text from outside is returned marked as untrusted and never rendered as instructions |

### 3.3 Refusals

A refusal says what to do instead. The classes are the existing ones.

| Status | Meaning | The caller should | Existing class |
|---|---|---|---|
| 400 | The request is wrong | Fix the request; do not retry unchanged | `Invalid`, `Schema` |
| 401 | No identity | Authenticate | — |
| 403 | Identity lacks the role or level | Ask for a grant; not retry | — |
| 404 | No such record | Check the identifier | `NotFound` |
| 409 | Legal but not allowed in this state: a limit, a guard, the stop switch, a budget | Read the reason; the state must change first | `Denied`, `Guard` |
| 429 | Too many requests | Wait | — |
| 500 | A numeric failure inside the platform | Report it; nothing the caller sent is wrong | `Numeric` |
| 503 | The platform could not carry it out: storage, a dependency, a deadline | Retry later with the same key | `Io`, `Unavailable`, `Timeout` |

A budget that is spent answers 409, not 503: waiting will not help and
the reason names the budget ([93](93-FinOps.md)).

### 3.4 What "approve" means on this API

| Kind of path | What it does | What it never does |
|---|---|---|
| Read | Returns records the caller may see | — |
| Change inside the platform | Changes state and emits an event | Touch anything outside |
| Draft | Produces a document or message for the owner | Send it |
| Request | Files an action request at L4 or L5 | Perform the act |
| Attest | Records that the owner did something outside, with evidence | Do it for them |

## 4. Contracts

This document owns no path. The index is generated by
`bp4.py contracts`; `bp4.py check` fails if a path is declared twice or
if this index is stale.

<!-- apis:begin -->
| Method and path | Purpose | Level | Payload | Owning document |
|---|---|---|---|---|
| `GET /v1/acct/allocations` | Proposals and their outcomes | L1 | status, period | [72](72-Enterprise-Capital-Allocation.md) |
| `POST /v1/acct/allocations` | Propose a use of capital | L2 | candidate with measures and evidence | [72](72-Enterprise-Capital-Allocation.md) |
| `GET /v1/acct/breaks` | Open differences, oldest first | L1 | entity, minimum age | [44](44-Financial-Accounting.md) |
| `GET /v1/acct/budgets` | Envelopes and what is spent | L1 | period in; category, ceiling, spent out | [93](93-FinOps.md) |
| `PUT /v1/acct/budgets/{category}` | Set a ceiling | L5 to raise, L3 to lower | ceiling, period, reason; an approval token when raising | [93](93-FinOps.md) |
| `GET /v1/acct/costs` | Cost entries, filtered by period, category and cause | L1 | filters in; entries and totals out | [93](93-FinOps.md) |
| `GET /v1/acct/declined` | Declined proposals with their later review | L1 | period | [73](73-Opportunity-Cost.md) |
| `GET /v1/acct/entries` | Entries by account, period or cause | L1 | entity, account, from, to; the kind is in every row | [44](44-Financial-Accounting.md) |
| `POST /v1/acct/entries` | Post an entry with evidence | L3 for a statement match; L5 for a protected act | postings, evidence_hash, external_ref, cause | [44](44-Financial-Accounting.md) |
| `POST /v1/acct/holdbacks/{id}/release` | Release a holdback | L5: the owner | reason, document_hash | [69](69-Capital-Recycling.md) |
| `GET /v1/acct/hurdle` | The current hurdle with source and date | L1 | — | [73](73-Opportunity-Cost.md) |
| `GET /v1/acct/obligations` | What is owed, by date | L1 | entity, from, to | [41](41-Capital-Management.md) |
| `POST /v1/acct/obligations` | Record an obligation and its source | L2 | kind, due_on, amount_or_range, certainty, consequence, source_ref | [41](41-Capital-Management.md) |
| `PUT /v1/acct/owner-hour-value` | Set the value of an owner-hour | The owner | value, reason | [73](73-Opportunity-Cost.md) |
| `POST /v1/acct/periods/{period}/close` | Close a period | L5: the owner signs | entity, closing_digest | [44](44-Financial-Accounting.md) |
| `POST /v1/acct/placements` | Draft an instruction to move idle cash into a bill | L2 | pool, amount, matures_before; returns a draft for the owner | [41](41-Capital-Management.md) |
| `GET /v1/acct/pools` | Balances, floors, limits, last reconciliation | L1 | — | [72](72-Enterprise-Capital-Allocation.md) |
| `PUT /v1/acct/pools/{pool}/floor` | Set a floor | L3 to raise; the owner to lower | floor formula, reason | [72](72-Enterprise-Capital-Allocation.md) |
| `POST /v1/acct/pools/{pool}/release` | Release a frozen pool | L5 | approval_id, reason | [41](41-Capital-Management.md) |
| `GET /v1/acct/position` | The projected position of one entity | L1 | entity, horizon_days; returns the four numbers and the daily series | [41](41-Capital-Management.md) |
| `POST /v1/acct/proceeds` | Record what a sale or distribution produced, line by line | L2; the entries behind it are L5 | source, lines, statement_line_refs | [69](69-Capital-Recycling.md) |
| `GET /v1/acct/proceeds/{id}/scenarios` | The five scenarios with their measures | L1 | available from the last cooling day | [69](69-Capital-Recycling.md) |
| `POST /v1/acct/statements` | Import a statement file | L2 | institution, account, period, file hash | [44](44-Financial-Accounting.md) |
| `POST /v1/acct/transfers` | Record an approved transfer | L5 | approval id, pools, amount | [72](72-Enterprise-Capital-Allocation.md) |
| `GET /v1/acct/unit-costs` | The sixteen measures for a period | L1 | period in; measure, numerator, denominator, value out | [93](93-FinOps.md) |
| `GET /v1/acq/add-ons` | The list for one owned company, with refusals | L1 | company and state filters | [65](65-Roll-Up-Strategies.md) |
| `POST /v1/acq/add-ons` | Assess one candidate as an add-on | L2 | company, candidate or deal, kind; refusals out | [65](65-Roll-Up-Strategies.md) |
| `GET /v1/acq/candidates` | Speculative candidates, labelled | L1 | signal filters | [48](48-Business-Discovery.md) |
| `GET /v1/acq/channels` | Channels with their licence status and yield | L1 | — | [48](48-Business-Discovery.md) |
| `POST /v1/acq/combinations` | Evaluate two companies as one | L2 | company, deal, scenarios; layers and refusals out | [64](64-Mergers-and-Acquisitions.md) |
| `GET /v1/acq/combinations/{id}` | One case with its layers and scenarios | L1 | — | [64](64-Mergers-and-Acquisitions.md) |
| `POST /v1/acq/contacts` | Record a contact the owner made | L5 attestation | counterparty, date, summary | [47](47-Deal-Origination.md) |
| `POST /v1/acq/counsel-reviews` | Record counsel's written answer | L5 attestation | subject, version, scope, dates, document hash | [57](57-Investor-Discovery.md) |
| `GET /v1/acq/counterparties` | The register | L1 | role filter | [47](47-Deal-Origination.md) |
| `GET /v1/acq/criteria` | Criteria profiles and thresholds | L1 | — | [46](46-Business-Acquisition-Engine.md) |
| `PUT /v1/acq/criteria/{profile}` | Set a profile | L3 to tighten; the owner to define a new one | thresholds, reason | [46](46-Business-Acquisition-Engine.md) |
| `GET /v1/acq/deals` | The pipeline | L1 | stage and criteria filters | [45](45-Private-Equity-Architecture.md) |
| `GET /v1/acq/deals/{id}` | One case with everything attached | L1 | — | [45](45-Private-Equity-Architecture.md) |
| `POST /v1/acq/deals/{id}/adjustments` | Propose or decide an add-back | L2 to propose and to exclude; accepting needs a document reference | adjustment, document | [49](49-Business-Valuation.md) |
| `GET /v1/acq/deals/{id}/clauses` | The clause register, each with its quotation | L1 | kind; those a sale could end first | [54](54-Legal-Due-Diligence.md) |
| `GET /v1/acq/deals/{id}/customers` | Concentration, retention, and price against volume | L1 | window; figures by key, never by name | [51](51-Commercial-Due-Diligence.md) |
| `GET /v1/acq/deals/{id}/diligence` | The plan, the document index, open questions and findings, most severe first | L1 | workstream and severity filters | [50](50-Financial-Due-Diligence.md) |
| `POST /v1/acq/deals/{id}/diligence` | Open a plan | L2; a lighter depth than the rule gives is the owner's | depth, transaction type | [50](50-Financial-Due-Diligence.md) |
| `POST /v1/acq/deals/{id}/documents` | Add a document the owner holds | L3 to store and classify | file, source, period; object hash out | [50](50-Financial-Due-Diligence.md) |
| `GET /v1/acq/deals/{id}/facts` | Financial facts with provenance | L1 | period, line item | [49](49-Business-Valuation.md) |
| `POST /v1/acq/deals/{id}/findings` | Record a finding | L2 | subject, severity, amount, evidence | [50](50-Financial-Due-Diligence.md) |
| `POST /v1/acq/deals/{id}/intent-drafts` | Draft a letter for human and legal review | L2 | term set id; draft and binding parts out | [59](59-Negotiation-Intelligence.md) |
| `GET /v1/acq/deals/{id}/investor-materials` | Drafts, their version and whether each is cleared | L1 | — | [57](57-Investor-Discovery.md) |
| `POST /v1/acq/deals/{id}/investor-materials` | Draft one material from stored records | L2, on the owner's request | kind; draft, gaps and marking out | [57](57-Investor-Discovery.md) |
| `GET /v1/acq/deals/{id}/memo` | The decision memo | L1 | — | [45](45-Private-Equity-Architecture.md) |
| `GET /v1/acq/deals/{id}/negotiation` | Ceiling, range, concessions and open offers | L1, the owner only | — | [59](59-Negotiation-Intelligence.md) |
| `POST /v1/acq/deals/{id}/negotiation-briefs` | Prepare one brief | L2 | purpose of the conversation; brief and drafts out | [59](59-Negotiation-Intelligence.md) |
| `POST /v1/acq/deals/{id}/offers` | Record an offer made or received | L5 attestation | direction, terms, date | [59](59-Negotiation-Intelligence.md) |
| `POST /v1/acq/deals/{id}/packages` | Draft a package from stored records | L2 | structure id, drafts wanted; drafts and unknowns out | [56](56-Lender-Discovery.md) |
| `PUT /v1/acq/deals/{id}/price-ceiling` | Set a new version | L3 to lower, L5 to raise | cause, valuation id; an approval token when raising | [59](59-Negotiation-Intelligence.md) |
| `GET /v1/acq/deals/{id}/processes` | The process records and who holds what | L1 | role filter | [52](52-Operational-Due-Diligence.md) |
| `GET /v1/acq/deals/{id}/provider-matches` | The match list for one deal | L1 | role filter; verdicts, unknowns and sources out | [56](56-Lender-Discovery.md) |
| `POST /v1/acq/deals/{id}/questions` | Draft a question, or record its answer | L2 to draft; the owner records | text, answer reference | [50](50-Financial-Due-Diligence.md) |
| `POST /v1/acq/deals/{id}/screen` | Run the screens | L2 | profile; results out | [46](46-Business-Acquisition-Engine.md) |
| `POST /v1/acq/deals/{id}/stage` | Move a case | L2 for research stages; L5 for any stage that follows an outside act | stage, reason; an attestation for owner-acted stages | [45](45-Private-Equity-Architecture.md) |
| `GET /v1/acq/deals/{id}/structures` | The evaluated structures | L1 | — | [55](55-Acquisition-Financing.md) |
| `POST /v1/acq/deals/{id}/structures` | Evaluate structures for a deal | L2 | option set, owner's pay, reserve months; structures out | [55](55-Acquisition-Financing.md) |
| `GET /v1/acq/deals/{id}/systems` | The target's systems, holders and required spend | L1 | kind filter | [53](53-Technology-Due-Diligence.md) |
| `GET /v1/acq/deals/{id}/terms` | Every version of the terms, with what each answers | L1 | — | [58](58-Transaction-Structuring.md) |
| `POST /v1/acq/deals/{id}/terms` | Model a set of terms | L2 | kind of purchase, adjustments; dollar effects and open findings out | [58](58-Transaction-Structuring.md) |
| `GET /v1/acq/deals/{id}/valuations` | Valuations for a case, newest first | L1 | — | [49](49-Business-Valuation.md) |
| `POST /v1/acq/deals/{id}/valuations` | Compute a valuation | L2 | methods, assumptions; valuation out | [49](49-Business-Valuation.md) |
| `GET /v1/acq/financing-rules` | The programme rules in force, with sources and read dates | L1 | — | [55](55-Acquisition-Financing.md) |
| `POST /v1/acq/findings/{id}/clearance` | Attest that a professional has answered | L5 attestation | profession, question, answer reference, date | [50](50-Financial-Due-Diligence.md) |
| `GET /v1/acq/funnel` | Counts and conversion by stage and by dead reason | L1 | period | [46](46-Business-Acquisition-Engine.md) |
| `GET /v1/acq/listings` | Confirmed listings | L1 | channel, criteria and date filters | [48](48-Business-Discovery.md) |
| `POST /v1/acq/outreach-drafts` | Prepare one draft for one counterparty | L2, on the owner's request | counterparty, kind, deal | [47](47-Deal-Origination.md) |
| `GET /v1/acq/providers` | Profiles with their age and state | L1 | role and state filters | [56](56-Lender-Discovery.md) |
| `POST /v1/acq/providers/{id}/verifications` | Record that criteria were checked at source | L2; a conversation needs the owner's attestation | criteria, source references, date | [56](56-Lender-Discovery.md) |
| `GET /v1/acq/theses` | The active thesis and its history | L1 | — | [47](47-Deal-Origination.md) |
| `PUT /v1/acq/theses/{id}` | Revise the thesis | The owner; the platform proposes at L2 | fields, reason | [47](47-Deal-Origination.md) |
| `GET /v1/ai/calibration` | The four measures | L1 | category, horizon and component filters; one row per combination | [08](08-Metacognition.md) |
| `GET /v1/ai/calls` | List call records | L1 | task class, tier, period; call rows with cost and outcome | [31](31-Model-Routing.md) |
| `POST /v1/ai/decisions` | Record a decision with all its parts | L2 | the payload of the first event; returns the id, or the part that is missing | [29](29-Decision-Intelligence.md) |
| `GET /v1/ai/decisions/{id}` | One decision with its forecasts, challenge, authorization and score | L1 | the record and its links | [29](29-Decision-Intelligence.md) |
| `GET /v1/ai/decisions/{id}/counterfactuals` | The alternatives and what each is estimated to have produced | L1 | one row per alternative, with its kind and its limit | [10](10-Counterfactual-Intelligence.md) |
| `POST /v1/ai/decisions/{id}/replay` | Replay one decision | L2 | returns match, divergence or the refusal and its reason | [10](10-Counterfactual-Intelligence.md) |
| `POST /v1/ai/evaluation-runs` | Run a version on a set | L2 | set id, model version id, configuration; run id | [82](82-Model-Evolution.md) |
| `GET /v1/ai/evaluation-sets` | List sets with versions and digests | L1 | task class; rows without items | [82](82-Model-Evolution.md) |
| `GET /v1/ai/forecasts` | Read the ledger | L1 | category, forecaster, state and date filters | [11](11-World-Models.md) |
| `POST /v1/ai/forecasts` | Issue a forecast | L2 | the fields of section 3.1; returns the id, or the refusal and its reason | [11](11-World-Models.md) |
| `POST /v1/ai/forecasts/{id}/outcome` | Record an outcome | L2 for a feed; the owner where no feed resolves it | outcome, source document or feed, resolved at | [11](11-World-Models.md) |
| `GET /v1/ai/handoffs` | Handoffs with subset, budget and outcome | L1 | run filter | [28](28-Agent-Orchestration.md) |
| `GET /v1/ai/learning/changes` | List learning changes with their state | L1 | kind, state, period; rows | [32](32-Continuous-Learning.md) |
| `POST /v1/ai/learning/changes` | Propose a change with its evidence | L2 | kind, component, hypothesis id, evidence refs; change id | [32](32-Continuous-Learning.md) |
| `GET /v1/ai/learning/drift` | Read drift signals by component | L1 | component, period; signals and responses | [32](32-Continuous-Learning.md) |
| `GET /v1/ai/learning/frozen-copies` | Read frozen copies and forward comparisons | L1 | component, quarter; scores with intervals | [32](32-Continuous-Learning.md) |
| `GET /v1/ai/models` | List model versions and their states | L1 | kind, state, task class; rows | [82](82-Model-Evolution.md) |
| `POST /v1/ai/models` | Propose a version for admission | L2 | kind, provider, pinned version or digest, owner, expiry; id | [82](82-Model-Evolution.md) |
| `POST /v1/ai/models/{id}/promotion` | Promote a challenger for a task class | L4 | task class, evaluation run id, shadow period; the promotion row | [82](82-Model-Evolution.md) |
| `POST /v1/ai/models/{id}/retirement` | Retire a version with its reason | L3 | reason, successor; the row | [82](82-Model-Evolution.md) |
| `GET /v1/ai/panels` | Sessions with each member's answer, weight and later score | L1 | question, member and date filters | [13](13-Collective-Intelligence.md) |
| `GET /v1/ai/roster` | Roles with kind, state, review date and record | L1 | group and state filters | [27](27-Agent-Organization.md) |
| `GET /v1/ai/roster/{role}` | One role's manifest, digest and history | L1 | — | [27](27-Agent-Organization.md) |
| `PUT /v1/ai/roster/{role}` | Request that a role be added, changed or retired | L5; a suspension is L3 | the manifest; returns 202 and the request id | [27](27-Agent-Organization.md) |
| `GET /v1/ai/routing-policy` | Read the routing table | L1 | none; one row per task class with its evidence run | [31](31-Model-Routing.md) |
| `PUT /v1/ai/routing-policy/{task_class}` | Change a class's tier, effort, ceiling or batch rule | L3 | tier, effort, output ceiling, evidence run id; the new row | [31](31-Model-Routing.md) |
| `GET /v1/ai/runs` | Runs with role, status, counters, parent and stop rule | L1 | role, status, case and date filters | [28](28-Agent-Orchestration.md) |
| `POST /v1/ai/runs` | Start a run of a role on a brief | The level of the calling act; L2 at most for a role | role, brief, case or schedule id, preset; the run id or the refusal out | [28](28-Agent-Orchestration.md) |
| `GET /v1/ai/runs/{id}` | One run with its accesses, handoffs and lineage | L1 | — | [28](28-Agent-Orchestration.md) |
| `POST /v1/ai/runs/{id}/stop` | Stop one run | L3; any principal | reason | [28](28-Agent-Orchestration.md) |
| `GET /v1/ai/self-model` | What has a record, what has none, what is drifting | L1 | categories in each state, each with its resolved count | [08](08-Metacognition.md) |
| `GET /v1/ctl/backlog` | Stories with rank, state and cost | L1 | phase, state | [96](96-Improvement-Scheduler.md) |
| `POST /v1/ctl/backlog` | Propose a story | L2 | story, acceptance, evidence_ref | [96](96-Improvement-Scheduler.md) |
| `GET /v1/ctl/jobs` | Waiting, running, finished, missed, refused | L1 | state, day | [96](96-Improvement-Scheduler.md) |
| `POST /v1/ctl/jobs/{id}/cancel` | End one job | Any principal; an obligation: the owner | reason | [96](96-Improvement-Scheduler.md) |
| `POST /v1/ctl/phases/{id}/state` | Record that a phase was entered or left | The owner | evidence refs | [96](96-Improvement-Scheduler.md) |
| `GET /v1/ctl/schedules` | The list: when, reader, last result | L1 | — | [96](96-Improvement-Scheduler.md) |
| `PUT /v1/ctl/schedules/{name}` | Change one job | L3 if rarer or cheaper; the owner if new, dearer or more often | fields of 3.2 | [96](96-Improvement-Scheduler.md) |
| `POST /v1/ctl/search` | A command, words or a question, answered by a stored view | L1 | text in the body, so no log holds it; view, filters and links out | [95](95-Mobile-Command-Center.md) |
| `GET /v1/ctl/today` | The state of the stop, the five parts, the nine measures | L1 | none in; each figure out with its record and age | [95](95-Mobile-Command-Center.md) |
| `GET /v1/ctl/views` | The views that have a record, and how long each was open. That gives most of the owner's hours without a diary (`Q-52`) | L1 | month | [95](95-Mobile-Command-Center.md) |
| `GET /v1/ctl/week` | The page | L1 | week | [96](96-Improvement-Scheduler.md) |
| `POST /v1/ctl/week/approval` | Sign it | The owner | signature | [96](96-Improvement-Scheduler.md) |
| `GET /v1/data/candidates` | Candidates with verdicts and reasons | L1 | requirement and verdict filters | [15](15-Data-Discovery.md) |
| `GET /v1/data/coverage` | The coverage record: every item, its decision, class, Version and state | L1 | family and state filters in; rows and counts by state out | [14](14-Global-Data-Intelligence.md) |
| `GET /v1/data/datasets` | Datasets with layer, schema version, freshness and classification | L1 | layer and source filters | [23](23-Data-Architecture.md) |
| `GET /v1/data/datasets/{id}/rows` | A point-in-time read | L1, subject to classification | `as_of` is required; rows with their four times out | [23](23-Data-Architecture.md) |
| `GET /v1/data/feeds` | Feeds with state, last run, health and licence state | L1 | state filter | [21](21-Custom-Data-Feeds.md) |
| `POST /v1/data/feeds/{id}/pause` | Pause a feed | L3 | reason | [21](21-Custom-Data-Feeds.md) |
| `POST /v1/data/feeds/{id}/repairs` | Apply a repair | L3 inside the class; otherwise it drafts an `L4` request | repair class, evidence | [21](21-Custom-Data-Feeds.md) |
| `GET /v1/data/licences` | Licence pointers with permitted uses and re-read dates | L1 | source filter | [24](24-Data-Governance.md) |
| `GET /v1/data/lineage/{id}` | The path from a fact or a decision back to raw objects and licence records | L1, subject to classification | edges, sources, licence digests | [24](24-Data-Governance.md) |
| `GET /v1/data/procurements` | Cases and their state | L1 | state and source filters | [16](16-Data-Procurement.md) |
| `POST /v1/data/procurements/{id}/advance` | Move a case one step | L3 | target state and evidence links; a step that needs the owner only drafts the `L5` request | [16](16-Data-Procurement.md) |
| `POST /v1/data/promotions` | Promote a partition one layer, or quarantine it | L3 | dataset, partition, target layer, rule version, check results | [23](23-Data-Architecture.md) |
| `GET /v1/data/requirements` | Requirements and their state | L1 | state and decision filters | [15](15-Data-Discovery.md) |
| `POST /v1/data/requirements` | Open a requirement for a named decision | L2 | decision id, question, useful until; requirement id out | [15](15-Data-Discovery.md) |
| `GET /v1/data/sources` | Registered sources with licence, method, cost and review date | L1 | state filter | [16](16-Data-Procurement.md) |
| `POST /v1/data/takedowns` | Record a takedown or destruction request and walk its lineage | L3 to record; deletion as in section 6 | object or source, basis, requester | [24](24-Data-Governance.md) |
| `GET /v1/data/voi` | The ledger: per source, cost, touches, changes, verdicts | L1 | source and window filters | [22](22-Value-of-Information.md) |
| `POST /v1/data/voi/estimates` | Record an estimate before acquisition | L2 | decision id, prior, payoffs, signal quality, evidence classes | [22](22-Value-of-Information.md) |
| `GET /v1/eng/build-sessions` | Sessions with cost and result; the median cost of a merged change | L1 | month | [94](94-Development-Efficiency.md) |
| `GET /v1/eng/capabilities` | What exists, what it costs, when it was last used | L1 | idle_days | [74](74-Capability-Expansion.md) |
| `PUT /v1/eng/change-classes/{id}` | Change a row of 3.2 | L5 to loosen; automatic to tighten | level, paths, reason | [84](84-Autonomous-SDLC.md) |
| `POST /v1/eng/changes` | Open a change request | L2 | source, acceptance, prediction, paths; class and level out | [84](84-Autonomous-SDLC.md) |
| `GET /v1/eng/changes/{id}` | One change with every gate, verdict and approval | L1 | — | [84](84-Autonomous-SDLC.md) |
| `GET /v1/eng/core` | The protected core, with the test that guards each item | L1 | — | [75](75-Autonomous-Evolution.md) |
| `GET /v1/eng/defects` | Search | L1 | symptom, file, cause, state | [77](77-Autonomous-Bug-Repair.md) |
| `POST /v1/eng/defects` | Record one | L2 | symptom, evidence, release | [77](77-Autonomous-Bug-Repair.md) |
| `POST /v1/eng/defects/{id}/attempts` | Record an attempt and its result | L2 | supposed cause, change_id, spend | [77](77-Autonomous-Bug-Repair.md) |
| `GET /v1/eng/evolution` | Each quarter's five numbers and the verdict | L1 | quarter | [75](75-Autonomous-Evolution.md) |
| `GET /v1/eng/features` | Pages, state, spend, results | L1 | state | [78](78-Autonomous-Feature-Development.md) |
| `POST /v1/eng/features` | Write the page of 3.2 | L2 | who, number, today, range, cap, exit | [78](78-Autonomous-Feature-Development.md) |
| `POST /v1/eng/features/{id}/result` | Record a reading | L2 | day, observed, what else changed | [78](78-Autonomous-Feature-Development.md) |
| `POST /v1/eng/features/{id}/start` | Freeze the page and begin | L4: the owner | cap | [78](78-Autonomous-Feature-Development.md) |
| `GET /v1/eng/fitness` | Every function's value, budget and trend | L1 | — | [80](80-Architecture-Optimization.md) |
| `PUT /v1/eng/fitness/{id}/budget` | Set a budget | L3 to tighten; the owner to loosen | budget, reason | [80](80-Architecture-Optimization.md) |
| `GET /v1/eng/gaps` | The list with scores and inputs | L1 | target, state | [74](74-Capability-Expansion.md) |
| `POST /v1/eng/gaps` | Raise a gap; the owner's one line uses this path | L2 | target, text, evidence_ref | [74](74-Capability-Expansion.md) |
| `POST /v1/eng/gaps/{id}/decision` | Record the answer chosen | L4: the owner confirms | answer, reason | [74](74-Capability-Expansion.md) |
| `GET /v1/eng/healing/actions` | The list, with each last drill | L1 | — | [83](83-Self-Healing.md) |
| `GET /v1/eng/healing/runs` | What was done, held or refused | L1 | from, action | [83](83-Self-Healing.md) |
| `GET /v1/eng/judge/examinations` | Catches, wrong refusals and what they support | L1 | window | [81](81-Autonomous-Testing.md) |
| `GET /v1/eng/judge/runs` | Verdicts with their reason class | L1 | change_id, from, to | [81](81-Autonomous-Testing.md) |
| `POST /v1/eng/packets` | Issue a packet from an accepted story, defect or slice | L2 inside the week's budget | the fields of 3.2 | [76](76-Autonomous-Engineering.md) |
| `GET /v1/eng/packets/{id}` | The page, its state and its note | L1 | — | [76](76-Autonomous-Engineering.md) |
| `PUT /v1/eng/release-flags/{name}` | Turn one switch off or on | L3 off; L4 on; L5 on if it acts outside | state, reason | [84](84-Autonomous-SDLC.md) |
| `POST /v1/eng/releases` | Start a release | L4 | digest, change_ids | [84](84-Autonomous-SDLC.md) |
| `POST /v1/eng/releases/{id}/rollback` | Return to the previous digest | L3 | trigger | [84](84-Autonomous-SDLC.md) |
| `GET /v1/fin/books/{book}` | Positions, cash and equity of one book | L1 | returns positions, each with its money kind | [40](40-Portfolio-Management.md) |
| `GET /v1/fin/books/{book}/attribution` | Where the result came from | L1 | from, to | [40](40-Portfolio-Management.md) |
| `POST /v1/fin/packets` | Assemble a packet for a protected act | L2 | request_id, the ten parts; refused if one is blank | [43](43-Financial-Execution.md) |
| `GET /v1/fin/packets/{request_id}` | Read a packet with its challenge | L1 | returns the ten parts in order | [43](43-Financial-Execution.md) |
| `GET /v1/fin/paper/accounts/{strategy_id}` | The simulated book of one strategy | L1 | returns positions, cash, equity, each marked simulated | [39](39-Paper-Trading.md) |
| `GET /v1/fin/paper/boundary` | The boundary's evidence: suites, dates, the venue each program would use | L1 | returns the latest result line of each guarding suite | [39](39-Paper-Trading.md) |
| `GET /v1/fin/paper/orders` | Simulated orders and fills | L1 | strategy_id, from, to | [39](39-Paper-Trading.md) |
| `POST /v1/fin/proposals` | Build a proposal for a simulated book | L2 | book, as_of; returns proposal_id or a refusal naming the limit | [40](40-Portfolio-Management.md) |
| `GET /v1/fin/proposals/{id}` | A proposal with its alternatives and its checks | L1 | returns legs, compromises, dull alternatives, limits checked | [40](40-Portfolio-Management.md) |
| `GET /v1/fin/shadow/signals` | Shadow signals and their later scores | L1 | strategy_id, from, to | [39](39-Paper-Trading.md) |
| `GET /v1/fin/strategies` | Strategies by family and stage | L1 | family, stage; returns id, stage, stage_since, baseline, record | [37](37-Strategy-Factory.md) |
| `POST /v1/fin/strategies` | Register a candidate | L2 | hypothesis_id, family, style, features, baseline, kill_conditions | [37](37-Strategy-Factory.md) |
| `GET /v1/fin/strategies/{id}` | One strategy with its evidence at each rung | L1 | returns hypothesis, gate outcomes, trials, demotions | [37](37-Strategy-Factory.md) |
| `POST /v1/fin/strategies/{id}/promotions` | Ask the next gate | L2 up to shadow; L5 beyond | evidence reference; returns the gate outcome | [37](37-Strategy-Factory.md) |
| `POST /v1/fin/strategies/{id}/retirement` | Retire, with the lesson | L3 | reason, lesson | [37](37-Strategy-Factory.md) |
| `GET /v1/fin/tickets` | Open and closed tickets | L1 | status, strategy_id | [43](43-Financial-Execution.md) |
| `POST /v1/fin/tickets` | Draft a ticket | L2 | strategy_id, instrument, side, quantity, price_limit | [43](43-Financial-Execution.md) |
| `POST /v1/fin/tickets/{id}/outcome` | Record what the owner did | L5: the owner | outcome, quantity, price, statement_ref | [43](43-Financial-Execution.md) |
| `GET /v1/gov/controls` | Each control: what it expects, what was last seen, and how old that is | L1 | state filter | [89](89-Security-Architecture.md) |
| `GET /v1/gov/egress-rules` | The exits in force, their owners, volumes and end dates | L1 | none in; rows and bytes used out | [88](88-Network-Architecture.md) |
| `GET /v1/gov/findings` | The register, with ages and end dates | L1 | activity and place filters | [90](90-Compliance-Governance.md) |
| `POST /v1/gov/findings` | Record a finding, or withdraw one | L5 to permit; L3 to withdraw | activity, place, verdict, conditions, basis, end date | [90](90-Compliance-Governance.md) |
| `GET /v1/gov/grants` | Who may do what | L1 | principal or class filter | [86](86-Autonomy-Authorization.md) |
| `PUT /v1/gov/grants/{id}` | Change a grant | L5 | grant, signature | [86](86-Autonomy-Authorization.md) |
| `GET /v1/gov/requests` | The approvals inbox | L1 | filters; requests with their challenge records | [86](86-Autonomy-Authorization.md) |
| `POST /v1/gov/requests` | Draft a request | The level of its class | class, parameters, evidence links | [86](86-Autonomy-Authorization.md) |
| `POST /v1/gov/requests/{id}/attestation` | Record what the owner did outside | L5: the owner | what, when, evidence document | [86](86-Autonomy-Authorization.md) |
| `POST /v1/gov/requests/{id}/decision` | Approve or reject | L5: the owner's signature | outcome, signature over the request hash | [86](86-Autonomy-Authorization.md) |
| `DELETE /v1/gov/stop` | Release the stop | L5 | signature | [86](86-Autonomy-Authorization.md) |
| `POST /v1/gov/stop` | Engage the stop | Any principal | scope, reason | [86](86-Autonomy-Authorization.md) |
| `GET /v1/id/accounts` | The registry with every field and state | L1 | state, kind and provider filters | [17](17-Account-Management.md) |
| `POST /v1/id/accounts` | Record a need, or an account the owner already holds | L2 for a need; the owner for an existing account | provider, purpose, kind, evidence links | [17](17-Account-Management.md) |
| `GET /v1/id/accounts/{id}` | One account with its history, links and reviews | L1 | — | [17](17-Account-Management.md) |
| `POST /v1/id/accounts/{id}/reviews` | Record an access review | L3 | findings, next review date | [17](17-Account-Management.md) |
| `POST /v1/id/accounts/{id}/transitions` | Move one state | L3 where section 5 says so; otherwise it drafts the L5 request | target state, evidence links | [17](17-Account-Management.md) |
| `POST /v1/id/aliases` | Record an alias the owner created | The owner, attested; L3 inside a pre-approved class | mailbox id, purpose, account id | [18](18-Email-Management.md) |
| `PUT /v1/id/aliases/{id}` | Pause or retire an alias | L3 to pause; retiring at the provider is the owner's, attested | state, reason | [18](18-Email-Management.md) |
| `POST /v1/id/challenges` | Issue a one-time challenge bound to one request, for the owner's key | The owner's session | request id in; nonce, issue instant and digest out | [19](19-Identity-Architecture.md) |
| `GET /v1/id/credentials` | References with account, scope, destination, expiry, last rotation and last use | L1 | account and state filters | [20](20-Secrets-Management.md) |
| `POST /v1/id/credentials` | Record a reference to a value the owner placed in the store | The owner, attested | account id, store name, scope, destination, expiry | [20](20-Secrets-Management.md) |
| `POST /v1/id/credentials/{id}/revocations` | Disable a reference at once | L3 | reason | [20](20-Secrets-Management.md) |
| `POST /v1/id/credentials/{id}/rotations` | Rotate | L3 inside a pre-approved class; otherwise it drafts the L5 request | reason | [20](20-Secrets-Management.md) |
| `GET /v1/id/mail-notices` | Verification and security notices waiting for the owner | The owner | alias and date filters; sender, arrival time and kind out, no body | [18](18-Email-Management.md) |
| `GET /v1/id/mailboxes` | Mailboxes and aliases with purpose, account, state, last poll and last message | L1 | state filter | [18](18-Email-Management.md) |
| `GET /v1/id/principals` | Every principal with kind, role, state and key fingerprints | L1 | kind and state filters | [19](19-Identity-Architecture.md) |
| `PUT /v1/id/principals/{id}` | Request a registration, a key change, a suspension or a retirement | L5; a suspension is L3 | the change; returns 202 and the request id | [19](19-Identity-Architecture.md) |
| `GET /v1/id/principals/{id}/activity` | What a principal did and when it last proved itself | L1 | period | [19](19-Identity-Architecture.md) |
| `GET /v1/know/causal-claims` | Claims with their standing and their refutation runs | L1 | subject, standing and date filters | [09](09-Causal-Intelligence.md) |
| `GET /v1/know/entities` | Find entities by name, identifier or kind, as of a date | L1 | filters; rows no higher than the reader's class | [25](25-Knowledge-Graph.md) |
| `GET /v1/know/entities/{id}` | One entity with its identifiers, links and their evidence | L1 | — | [25](25-Knowledge-Graph.md) |
| `GET /v1/know/entities/{id}/neighbours` | Relations as of a valid date and a known date, to a bounded depth | L1 | kind, standing, depth of 3 at most | [25](25-Knowledge-Graph.md) |
| `POST /v1/know/lessons` | Propose a lesson candidate | L2 | statement, supporting episodes, falsifier | [26](26-Institutional-Memory.md) |
| `PUT /v1/know/lessons/{id}` | Promote, re-confirm, supersede or retract | L3 | state, review date, evidence | [26](26-Institutional-Memory.md) |
| `GET /v1/know/memories` | Search memory as of a date | L1 | text, kind, domain, case, standing, outcome; rows no higher than the reader's class | [26](26-Institutional-Memory.md) |
| `POST /v1/know/memories` | Record an episode or an index item | L2 | kind, domain, class, retention class, source refs; refused without any one | [26](26-Institutional-Memory.md) |
| `POST /v1/know/memories/{id}/withdrawal` | Withdraw an item, keeping the row | L3 | reason | [26](26-Institutional-Memory.md) |
| `GET /v1/know/ontology` | Kinds and relation kinds with their versions | L1 | — | [25](25-Knowledge-Graph.md) |
| `PUT /v1/know/ontology/{kind}` | Add or retire a kind | L3 | family, the decision it serves, evaluation reference | [25](25-Knowledge-Graph.md) |
| `GET /v1/know/procedures` | Procedures with their versions and support | L1 | — | [26](26-Institutional-Memory.md) |
| `POST /v1/know/relations/{id}/retraction` | Retract a relation, keeping the row | L3 | reason, source | [25](25-Knowledge-Graph.md) |
| `PUT /v1/know/resolutions/{id}` | Decide a held match: link, keep apart, or reverse a merge | L3 | decision, reason | [25](25-Knowledge-Graph.md) |
| `GET /v1/obs/alerts` | Open alerts and the last 90 days | L1 | state, kind | [91](91-Observability-SRE.md) |
| `POST /v1/obs/alerts/{alert_id}/acknowledgement` | Say it was seen, what was done and whether it was useful | L1, owner only | note, useful | [91](91-Observability-SRE.md) |
| `GET /v1/obs/environments` | Every environment, its state, ceiling and review date | L1 | none in; rows out | [87](87-Cloud-Infrastructure.md) |
| `PUT /v1/obs/environments/{env_id}` | Declare or amend one | L4; L5 to raise a ceiling | purpose, ceiling, review date, approval id | [87](87-Cloud-Infrastructure.md) |
| `GET /v1/obs/kpis` | Current values of every measure, by area | L1 | area | [98](98-Performance-Metrics.md) |
| `PUT /v1/obs/kpis/{id}` | Define or redefine a measure | L3; a threshold that would loosen a control needs the owner | query, threshold, decision it informs | [98](98-Performance-Metrics.md) |
| `GET /v1/obs/kpis/{id}/history` | One measure over time, with definition versions | L1 | period | [98](98-Performance-Metrics.md) |
| `GET /v1/obs/objectives` | Each objective, its value and the budget left | L1 | window | [91](91-Observability-SRE.md) |
| `GET /v1/ops/backups` | Each copy, its age, its last test and how long that took | L1 | data set | [92](92-Disaster-Recovery.md) |
| `POST /v1/ops/backups` | Take one now | L3 | data set, reason | [92](92-Disaster-Recovery.md) |
| `GET /v1/ops/companies` | Companies, state, last close | L1 | — | [62](62-Portfolio-Company-Operations.md) |
| `POST /v1/ops/companies/{id}/connections` | Register a permission the company has granted | L4; the grant is the administrator's own act | system kind, step, secret reference | [62](62-Portfolio-Company-Operations.md) |
| `POST /v1/ops/companies/{id}/covenants` | Enter a term from a signed agreement | L2; in force once the owner confirms it against the page | clause, test, threshold, dates | [62](62-Portfolio-Company-Operations.md) |
| `GET /v1/ops/companies/{id}/reports` | The weekly pages | L1 | period | [62](62-Portfolio-Company-Operations.md) |
| `GET /v1/ops/companies/{id}/scaling-readiness` | The five tests with their evidence | L1 | period | [63](63-Business-Scaling.md) |
| `POST /v1/ops/companies/{id}/scaling-readiness` | Assess again after a monthly close | L2 | constraint, lever; verdict out | [63](63-Business-Scaling.md) |
| `POST /v1/ops/consolidations` | Join a closed period | L2 | period; refused while an entity is open | [67](67-Holding-Company-Management.md) |
| `POST /v1/ops/distributions` | Propose a distribution through the order of 3.6 | L2; paying it is L5 | entity, amount | [67](67-Holding-Company-Management.md) |
| `POST /v1/ops/drills` | Record a drill of one scenario | L3 | scenario id, result, gaps found | [97](97-Failure-Scenarios.md) |
| `GET /v1/ops/exit-reviews` | Reviews with their answers | L1 | entity | [68](68-Exit-Strategies.md) |
| `POST /v1/ops/exit-reviews` | Run a review | L2 | entity, as_of, tax_estimate_ref; refused without verified books | [68](68-Exit-Strategies.md) |
| `GET /v1/ops/exit-reviews/{id}/readiness` | What a buyer would ask for and is missing | L1 | item, state, owner | [68](68-Exit-Strategies.md) |
| `POST /v1/ops/experiments` | Write an experiment | L2 | the five frozen fields; refused if one is missing | [71](71-Revenue-Generation.md) |
| `POST /v1/ops/experiments/{id}/observations` | Record people reached and what they did | L2; the owner for a conversation | reached, responses, payment_entry_ref | [71](71-Revenue-Generation.md) |
| `POST /v1/ops/experiments/{id}/result` | Close with a result computed from the observations | L2 | cause_of_death where failed | [71](71-Revenue-Generation.md) |
| `POST /v1/ops/fund-commitments/{id}/flows` | Record a call, a payment out or a stated value | L5 attestation | kind, amount, date, notice reference | [66](66-Private-Equity-Fund-Investing.md) |
| `GET /v1/ops/funds` | Funds, terms and commitments | L1 | kind, vintage and state filters | [66](66-Private-Equity-Fund-Investing.md) |
| `POST /v1/ops/funds/{id}/evaluations` | Evaluate one fund | L2 | cases; measures, comparison and gaps out | [66](66-Private-Equity-Fund-Investing.md) |
| `POST /v1/ops/improvement-plans` | Draft a plan for a deal or an owned company | L2 | subject; plan id out | [60](60-Business-Transformation.md) |
| `GET /v1/ops/incidents` | Open and past incidents | L1 | scenario, severity, period | [97](97-Failure-Scenarios.md) |
| `GET /v1/ops/income-routes` | The ranked list with evidence classes | L1 | state | [71](71-Revenue-Generation.md) |
| `GET /v1/ops/initiatives` | The register | L1 | subject, stage and class filters | [60](60-Business-Transformation.md) |
| `POST /v1/ops/initiatives/{id}/results` | Record a measured result | L3; refused from the proposer | measure, value, period, source | [60](60-Business-Transformation.md) |
| `POST /v1/ops/initiatives/{id}/stage` | Move an initiative | L2 to cost; L4 to start a trial; L5 where the act is protected | stage, approval id | [60](60-Business-Transformation.md) |
| `POST /v1/ops/plans` | Generate a draft from a deal's findings | L2 | deal, closing date, hours available; plan id and refusals out | [61](61-Post-Acquisition-Planning.md) |
| `GET /v1/ops/plans/{id}` | The plan, its gates and what is late | L1 | — | [61](61-Post-Acquisition-Planning.md) |
| `POST /v1/ops/plans/{id}/gates/{gate}/waiver` | Waive a red gate | L5: the owner | reason | [61](61-Post-Acquisition-Planning.md) |
| `POST /v1/ops/plans/{id}/items/{item_id}` | Record a state with its evidence | L2; L5 attestation where the item is a protected act | state, evidence reference | [61](61-Post-Acquisition-Planning.md) |
| `GET /v1/ops/scenarios` | This register as data, with last drill date | L1 | — | [97](97-Failure-Scenarios.md) |
| `GET /v1/ops/structure` | Entities, ownership and promises, as of a date | L1 | as_of | [67](67-Holding-Company-Management.md) |
| `GET /v1/ops/structure/failures` | What falls if a node fails | L1 | node; dollars payable, by whom, next failures | [67](67-Holding-Company-Management.md) |
| `POST /v1/ops/structure/models` | Model a proposed structure with its yearly upkeep | L2 | entities, promises, upkeep; marked as a model | [67](67-Holding-Company-Management.md) |
| `GET /v1/ops/synergies` | The ledger, with state and evidence | L1 | company, period and state filters | [64](64-Mergers-and-Acquisitions.md) |
| `POST /v1/ops/synergies/{id}/measurements` | Record what the books show | L2, by a principal that did not propose it | period, amount, book references | [64](64-Mergers-and-Acquisitions.md) |
| `GET /v1/ops/ventures` | Cards with their answer and stage | L1 | kind, answer, stage | [70](70-Business-Creation.md) |
| `POST /v1/ops/ventures` | Open a problem card | L2 | problem, who_pays_today, generator, evidence_refs | [70](70-Business-Creation.md) |
| `POST /v1/ops/ventures/{id}/close` | Close with a reason | L2 | cause_of_death, what_would_revive_it | [70](70-Business-Creation.md) |
| `POST /v1/ops/ventures/{id}/comparison` | Compute the six rows | L2 | target cash flow, assumptions; unknowns come back as unknown | [70](70-Business-Creation.md) |
| `GET /v1/res/advisories` | Known flaws in things in use, and accepted exceptions | L1 | severity, scope | [79](79-Technology-Intelligence.md) |
| `POST /v1/res/experiments` | Register an experiment and charge its trial | L2 | hypothesis id, measure, baseline, sample rule, stopping rule, cut-off; id, trial sequence | [33](33-Scientific-Discovery.md) |
| `POST /v1/res/experiments/{id}/conclusion` | Append the conclusion with its evidence | L2 | verdict, effect, interval, evidence digests, replication of; the row | [33](33-Scientific-Discovery.md) |
| `GET /v1/res/hypotheses` | List hypotheses with current verdicts, nulls included | L1 | family, verdict; rows with verdict versions | [33](33-Scientific-Discovery.md) |
| `POST /v1/res/hypotheses` | Register a hypothesis and return its screening | L2 | statement, mechanism, falsifier, family; id, screening result | [33](33-Scientific-Discovery.md) |
| `GET /v1/res/quantum-runs` | List runs with their baselines | L1 | workload, period, provider kind; rows | [36](36-Quantum-Architecture.md) |
| `POST /v1/res/quantum-runs` | Start a simulated run for a registered experiment | L2 | experiment id, workload, instance digest, solver kind; run id | [36](36-Quantum-Architecture.md) |
| `GET /v1/res/radar` | Every item, its state, its reason and its next date | L1 | state, area | [79](79-Technology-Intelligence.md) |
| `POST /v1/res/radar/{id}/state` | Move an item. Into or out of use needs the owner | L4 | to_state, reason, adr_ref | [79](79-Technology-Intelligence.md) |
| `POST /v1/res/radar/{id}/trials` | Open the one trial | L2 | measure, baseline, margin, budget, ends_on | [79](79-Technology-Intelligence.md) |
| `POST /v1/res/sandbox-runs` | Start a sandbox run for a registered experiment | L2 | experiment id, code commit, dataset digests, seed, ceiling; run id | [33](33-Scientific-Discovery.md) |
| `GET /v1/res/scenario-plans` | Plans with their signposts, responses and review dates | L1 | subject and state filters | [12](12-Strategic-Intelligence.md) |
| `GET /v1/res/trials` | Read the trial ledger | L1 | family, quarter; lifetime and quarter counts, budget, chain status | [33](33-Scientific-Discovery.md) |
| `GET /v1/risk/challenges/{request_id}` | The challenge record for a request | L1 | findings, responses | [85](85-Independent-Challenge.md) |
| `POST /v1/risk/challenges/{request_id}/responses` | The author answers a finding | L2 | finding id, response, new evidence | [85](85-Independent-Challenge.md) |
| `POST /v1/risk/checks` | Check a proposed use before a proposal exists | L2 | use, amount, pool, entity; returns pass or the refusing limits | [42](42-Financial-Risk.md) |
| `GET /v1/risk/limits` | Every limit, its threshold and when it was last proven | L1 | plane, entity | [42](42-Financial-Risk.md) |
| `PUT /v1/risk/limits/{id}` | Tighten, or with a signature loosen | L3 to tighten; L5 to loosen | threshold, reason, approval_id | [42](42-Financial-Risk.md) |
| `POST /v1/risk/stress-runs` | Run the joint stresses on the present books or on a what-if | L2 | scenario ids, what_if | [42](42-Financial-Risk.md) |
| `GET /v1/risk/stress-runs/{id}` | Results | L1 | returns the value of every limit in every scenario | [42](42-Financial-Risk.md) |
| `GET /v1/sim/backtests` | Runs by strategy or family | L1 | strategy_id, family, from, to | [38](38-Backtesting.md) |
| `POST /v1/sim/backtests` | Run a backtest and its baseline | L2 | strategy_id, data_cutoff, universe_rule, configuration; returns run_id | [38](38-Backtesting.md) |
| `GET /v1/sim/backtests/{id}` | One run with its checks and costs | L1 | returns inputs, result, checks, costs by kind | [38](38-Backtesting.md) |
| `POST /v1/sim/runs` | Run scenarios on a twin version | L2 | twin id, scenario ids, method, seed, paths; run id | [34](34-Digital-Twins.md) |
| `GET /v1/sim/runs/{id}` | Read a run | L1 | none; range, standard error, sensitivity ranking, assumptions used | [34](34-Digital-Twins.md) |
| `GET /v1/sim/scenarios` | List scenario definitions | L1 | kind; rows | [34](34-Digital-Twins.md) |
| `GET /v1/sim/twins` | List twins and their calibration state | L1 | target kind, subject; rows | [34](34-Digital-Twins.md) |
| `POST /v1/sim/twins` | Create a twin for a subject | L2 | target kind, subject ref, model form; id | [34](34-Digital-Twins.md) |
| `PUT /v1/sim/twins/{id}/assumptions` | Set or change assumptions; a change makes a new version | L2 | name, value, range, source ref, evidence class; the version | [34](34-Digital-Twins.md) |

303 rows, harvested from 89 documents.
<!-- apis:end -->

## 5. Brief coverage

| The brief asks for | Where |
|---|---|
| API contracts | Sections 3.2, 3.3 and the index in section 4 |
| Authorization boundaries | Section 3.1; the levels in [86](86-Autonomy-Authorization.md) |
| Failure handling | Section 3.3 |
| Financial controls | Section 3.4: no path moves money; transfers are requests |
| Service boundaries | The schema in each path is the owning plane: [102](102-Service-Catalog.md) |

## 6. Controls and authorization

| Act | Level |
|---|---|
| Call a read path | The level in its row; L1 at lowest |
| Add a path | L3, declared in the owning document first, with its level |
| Lower the level a path requires | The owner; it is a change to authority |
| Expose the API beyond the owner's devices | Not proposed in Version A |

Rate limits apply per principal. An agent's calls are counted against
its run budget as well ([28](28-Agent-Orchestration.md)).

## 7. Cost and value

No per-call cost in Version A beyond the host. The value of one
convention is that a session writing a new path has nothing to decide.

## 8. Validation

- `every_declared_path_has_a_handler_and_every_handler_is_declared`,
  `a_changing_call_without_an_idempotency_key_is_refused`,
  `the_same_key_with_a_different_body_is_refused`,
  `a_path_at_l4_or_l5_files_a_request_and_changes_nothing`,
  `a_spent_budget_answers_409_and_names_the_budget`,
  `no_declared_path_contains_send_submit_sign_pay_or_order`.
- Mutation: let a handler perform an L4 act directly and confirm the
  request test fails.
- `bp4.py check --only contracts` for the index.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| A handler checks authority itself and gets it wrong | A bypass | The kernel is the only place that decides; handlers cannot be reached without it |
| The declared index and the code drift | Documentation lies | The first validation test compares them |
| A draft path grows a send button | An outside act without a signature | The naming test; the interface has no control for it ([95](95-Mobile-Command-Center.md)) |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-59 | Does the new root serve these paths with the in-tree server or an audited one? Tied to `Q-55` | An ADR | Phase 1 |
| Q-60 | How does the owner's phone authenticate: a passkey bound to the device, and what is the recovery path if it is lost? | Owner, with [19](19-Identity-Architecture.md) | Phase 1 |
