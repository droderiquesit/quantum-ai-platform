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
| `GET /v1/acct/budgets` | Envelopes and what is spent | L1 | period in; category, ceiling, spent out | [93](93-FinOps.md) |
| `PUT /v1/acct/budgets/{category}` | Set a ceiling | L5 to raise, L3 to lower | ceiling, period, reason; an approval token when raising | [93](93-FinOps.md) |
| `GET /v1/acct/costs` | Cost entries, filtered by period, category and cause | L1 | filters in; entries and totals out | [93](93-FinOps.md) |
| `GET /v1/acct/declined` | Declined proposals with their later review | L1 | period | [73](73-Opportunity-Cost.md) |
| `GET /v1/acct/hurdle` | The current hurdle with source and date | L1 | — | [73](73-Opportunity-Cost.md) |
| `PUT /v1/acct/owner-hour-value` | Set the value of an owner-hour | The owner | value, reason | [73](73-Opportunity-Cost.md) |
| `GET /v1/acct/pools` | Balances, floors, limits, last reconciliation | L1 | — | [72](72-Enterprise-Capital-Allocation.md) |
| `PUT /v1/acct/pools/{pool}/floor` | Set a floor | L3 to raise; the owner to lower | floor formula, reason | [72](72-Enterprise-Capital-Allocation.md) |
| `POST /v1/acct/transfers` | Record an approved transfer | L5 | approval id, pools, amount | [72](72-Enterprise-Capital-Allocation.md) |
| `GET /v1/acct/unit-costs` | The sixteen measures for a period | L1 | period in; measure, numerator, denominator, value out | [93](93-FinOps.md) |
| `GET /v1/acq/candidates` | Speculative candidates, labelled | L1 | signal filters | [48](48-Business-Discovery.md) |
| `GET /v1/acq/channels` | Channels with their licence status and yield | L1 | — | [48](48-Business-Discovery.md) |
| `POST /v1/acq/contacts` | Record a contact the owner made | L5 attestation | counterparty, date, summary | [47](47-Deal-Origination.md) |
| `GET /v1/acq/counterparties` | The register | L1 | role filter | [47](47-Deal-Origination.md) |
| `GET /v1/acq/criteria` | Criteria profiles and thresholds | L1 | — | [46](46-Business-Acquisition-Engine.md) |
| `PUT /v1/acq/criteria/{profile}` | Set a profile | L3 to tighten; the owner to define a new one | thresholds, reason | [46](46-Business-Acquisition-Engine.md) |
| `GET /v1/acq/deals` | The pipeline | L1 | stage and criteria filters | [45](45-Private-Equity-Architecture.md) |
| `GET /v1/acq/deals/{id}` | One case with everything attached | L1 | — | [45](45-Private-Equity-Architecture.md) |
| `POST /v1/acq/deals/{id}/adjustments` | Propose or decide an add-back | L2 to propose and to exclude; accepting needs a document reference | adjustment, document | [49](49-Business-Valuation.md) |
| `GET /v1/acq/deals/{id}/facts` | Financial facts with provenance | L1 | period, line item | [49](49-Business-Valuation.md) |
| `GET /v1/acq/deals/{id}/memo` | The decision memo | L1 | — | [45](45-Private-Equity-Architecture.md) |
| `POST /v1/acq/deals/{id}/screen` | Run the screens | L2 | profile; results out | [46](46-Business-Acquisition-Engine.md) |
| `POST /v1/acq/deals/{id}/stage` | Move a case | L2 for research stages; L5 for any stage that follows an outside act | stage, reason; an attestation for owner-acted stages | [45](45-Private-Equity-Architecture.md) |
| `GET /v1/acq/deals/{id}/structures` | The evaluated structures | L1 | — | [55](55-Acquisition-Financing.md) |
| `POST /v1/acq/deals/{id}/structures` | Evaluate structures for a deal | L2 | option set, owner's pay, reserve months; structures out | [55](55-Acquisition-Financing.md) |
| `GET /v1/acq/deals/{id}/valuations` | Valuations for a case, newest first | L1 | — | [49](49-Business-Valuation.md) |
| `POST /v1/acq/deals/{id}/valuations` | Compute a valuation | L2 | methods, assumptions; valuation out | [49](49-Business-Valuation.md) |
| `GET /v1/acq/financing-rules` | The programme rules in force, with sources and read dates | L1 | — | [55](55-Acquisition-Financing.md) |
| `GET /v1/acq/funnel` | Counts and conversion by stage and by dead reason | L1 | period | [46](46-Business-Acquisition-Engine.md) |
| `GET /v1/acq/listings` | Confirmed listings | L1 | channel, criteria and date filters | [48](48-Business-Discovery.md) |
| `POST /v1/acq/outreach-drafts` | Prepare one draft for one counterparty | L2, on the owner's request | counterparty, kind, deal | [47](47-Deal-Origination.md) |
| `GET /v1/acq/theses` | The active thesis and its history | L1 | — | [47](47-Deal-Origination.md) |
| `PUT /v1/acq/theses/{id}` | Revise the thesis | The owner; the platform proposes at L2 | fields, reason | [47](47-Deal-Origination.md) |
| `GET /v1/ai/calibration` | The four measures | L1 | category, horizon and component filters; one row per combination | [08](08-Metacognition.md) |
| `POST /v1/ai/decisions` | Record a decision with all its parts | L2 | the payload of the first event; returns the id, or the part that is missing | [29](29-Decision-Intelligence.md) |
| `GET /v1/ai/decisions/{id}` | One decision with its forecasts, challenge, authorization and score | L1 | the record and its links | [29](29-Decision-Intelligence.md) |
| `GET /v1/ai/decisions/{id}/counterfactuals` | The alternatives and what each is estimated to have produced | L1 | one row per alternative, with its kind and its limit | [10](10-Counterfactual-Intelligence.md) |
| `POST /v1/ai/decisions/{id}/replay` | Replay one decision | L2 | returns match, divergence or the refusal and its reason | [10](10-Counterfactual-Intelligence.md) |
| `GET /v1/ai/forecasts` | Read the ledger | L1 | category, forecaster, state and date filters | [11](11-World-Models.md) |
| `POST /v1/ai/forecasts` | Issue a forecast | L2 | the fields of section 3.1; returns the id, or the refusal and its reason | [11](11-World-Models.md) |
| `POST /v1/ai/forecasts/{id}/outcome` | Record an outcome | L2 for a feed; the owner where no feed resolves it | outcome, source document or feed, resolved at | [11](11-World-Models.md) |
| `GET /v1/ai/panels` | Sessions with each member's answer, weight and later score | L1 | question, member and date filters | [13](13-Collective-Intelligence.md) |
| `GET /v1/ai/self-model` | What has a record, what has none, what is drifting | L1 | categories in each state, each with its resolved count | [08](08-Metacognition.md) |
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
| `GET /v1/eng/fitness` | Every function's value, budget and trend | L1 | — | [80](80-Architecture-Optimization.md) |
| `PUT /v1/eng/fitness/{id}/budget` | Set a budget | L3 to tighten; the owner to loosen | budget, reason | [80](80-Architecture-Optimization.md) |
| `GET /v1/gov/grants` | Who may do what | L1 | principal or class filter | [86](86-Autonomy-Authorization.md) |
| `PUT /v1/gov/grants/{id}` | Change a grant | L5 | grant, signature | [86](86-Autonomy-Authorization.md) |
| `GET /v1/gov/requests` | The approvals inbox | L1 | filters; requests with their challenge records | [86](86-Autonomy-Authorization.md) |
| `POST /v1/gov/requests` | Draft a request | The level of its class | class, parameters, evidence links | [86](86-Autonomy-Authorization.md) |
| `POST /v1/gov/requests/{id}/attestation` | Record what the owner did outside | L5: the owner | what, when, evidence document | [86](86-Autonomy-Authorization.md) |
| `POST /v1/gov/requests/{id}/decision` | Approve or reject | L5: the owner's signature | outcome, signature over the request hash | [86](86-Autonomy-Authorization.md) |
| `DELETE /v1/gov/stop` | Release the stop | L5 | signature | [86](86-Autonomy-Authorization.md) |
| `POST /v1/gov/stop` | Engage the stop | Any principal | scope, reason | [86](86-Autonomy-Authorization.md) |
| `GET /v1/know/causal-claims` | Claims with their standing and their refutation runs | L1 | subject, standing and date filters | [09](09-Causal-Intelligence.md) |
| `GET /v1/obs/kpis` | Current values of every measure, by area | L1 | area | [98](98-Performance-Metrics.md) |
| `PUT /v1/obs/kpis/{id}` | Define or redefine a measure | L3; a threshold that would loosen a control needs the owner | query, threshold, decision it informs | [98](98-Performance-Metrics.md) |
| `GET /v1/obs/kpis/{id}/history` | One measure over time, with definition versions | L1 | period | [98](98-Performance-Metrics.md) |
| `POST /v1/ops/drills` | Record a drill of one scenario | L3 | scenario id, result, gaps found | [97](97-Failure-Scenarios.md) |
| `GET /v1/ops/incidents` | Open and past incidents | L1 | scenario, severity, period | [97](97-Failure-Scenarios.md) |
| `GET /v1/ops/scenarios` | This register as data, with last drill date | L1 | — | [97](97-Failure-Scenarios.md) |
| `GET /v1/res/scenario-plans` | Plans with their signposts, responses and review dates | L1 | subject and state filters | [12](12-Strategic-Intelligence.md) |
| `GET /v1/risk/challenges/{request_id}` | The challenge record for a request | L1 | findings, responses | [85](85-Independent-Challenge.md) |
| `POST /v1/risk/challenges/{request_id}/responses` | The author answers a finding | L2 | finding id, response, new evidence | [85](85-Independent-Challenge.md) |

83 rows, harvested from 28 documents.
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
