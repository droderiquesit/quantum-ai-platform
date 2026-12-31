# 05 — Target Architecture

The architecture this review recommends, in three sizes, and how to move
between them. Services are named in [102](102-Service-Catalog.md), technology
verdicts are in [100](100-Technology-Selection.md), and the order of work is
in [107](107-Implementation-Roadmap.md).

## 1. Verdict

- **Version A is one always-on process, one database, one object store and a
  handful of scheduled jobs.** It is deliberately small enough that one
  person can hold it in their head and pay for it out of pocket (`BP4-D04`).
- **The existing platform is not rewritten and not deleted.** Its decision
  cycle runs as a scheduled paper job, unchanged. New work goes into at most
  four new crates and one that arrived on 2026-12-30. Every existing crate
  stays open to work, and stays switched off until something needs it
  (`BP4-D05`).
- **Logical services, not deployed ones.** The 58 services are boundaries of
  responsibility. Moving one out of the process later is a change of
  deployment, not of contract, which is what makes the migration paths cheap.
- **The three versions differ in topology and breadth, never in rules.** The
  paper boundary, the protected list and the evidence rule are the same in a
  50 dollar deployment and a 10,000 dollar one.
- **Do not build Version C.** It is drawn here so that nothing in A or B
  blocks it. It is paid for by income, or it is not built.

## 2. What exists today

| Thing | Path | State | Use in the target |
|---|---|---|---|
| Composition roots for an API, two brains, an edge node, a ledger daemon | `backend/crates/apps/` | IMPLEMENTED, TESTED. Some ran in development until 2026-11-14 ([02](02-Existing-Architecture-Audit.md) section 2.1); none runs today | The API and command line stay; the rest are not run in Version A |
| The decision cycle | `backend/crates/runtime/qip-kernel` | IMPLEMENTED, TESTED | Runs as a daily paper job through the existing command line |
| Embedded storage engine, file and memory stores | `backend/crates/libs/qip-storage` | IMPLEMENTED, TESTED | Kept for the existing cycle; new domains use PostgreSQL |
| Portal | `frontend/portal` | IMPLEMENTED | Becomes the one operator interface and the command center |
| Thirty-five Terraform modules | `infrastructure/terraform/modules/` | Written, validated, applied only in development | A lean module set is derived for Version A ([87](87-Cloud-Infrastructure.md)) |
| A lean composition root | — | Absent | `qip-hq`, proposed |

## 3. Design

### 3.1 Version A — Bootstrap

```mermaid
flowchart TB
    OWNER["Owner, on a phone or a laptop"] -->|"reads, approves"| PORTAL["Portal: command center"]
    PORTAL --> HQ
    subgraph HOST["One small host"]
        HQ["qip-hq: scheduler, case state, API, cost ledger"]
        AUTH["qip-authority: protected list, approval tokens"]
        JOBS["Jobs: paper cycle, extraction, digests, backups"]
        PG[("PostgreSQL: records, outbox, vectors")]
        HQ --> AUTH
        HQ --> PG
        JOBS --> PG
    end
    MAIL["Inbound alert mail, read-only"] --> HQ
    PUB["Public registries and statistics"] --> JOBS
    DOCS["Documents the owner supplies"] --> HQ
    HQ -->|"capped, metered"| MODELS["Rented models, by tier"]
    JOBS --> OBJ[("Object store: raw documents, Parquet, backups")]
    SECRETS["Secret manager, keyless identity"] --> HQ
    SANDBOX["Research sandbox: no credentials, no network"] -.->|"evidence files only"| OBJ
```

What Version A is made of:

| Part | Choice | Why this and not more |
|---|---|---|
| Always-on process | `qip-hq`, a new composition root that links the three other new crates and a small allow-list of existing ones | A root that links the full kernel inherits its build and test cost. The allow-list is held by an acceptance test |
| Authority | `qip-authority`, a library under 5,000 lines, owner-only changes | v14.0's lock kernel, built as one small readable thing ([86](86-Autonomy-Authorization.md)) |
| System of record | PostgreSQL, with a vector extension for retrieval and an outbox table for events. Two accepted records refuse a PostgreSQL client today (ADR 0113, ADR 0707), so this row is a recommendation to supersede them, and the owner's to decide (`OD-19`) | One store to back up, restore and reason about (`BP4-D08`, `BP4-D19`) |
| Files | An object store: immutable raw documents, Parquet layers, encrypted backups | The raw layer must outlive every schema |
| Analytics | DuckDB over Parquet, run from a job or the sandbox | No warehouse to pay for |
| Jobs | The existing paper cycle; document extraction; listing intake; weekly digest; nightly backup and restore test | A job that fails is visible and cheap; a service that idles is neither |
| Models | The existing gateway, by price tier, with caching and batches first | The fourth table in [93](93-FinOps.md) |
| Interface | The existing portal, plus an approvals inbox and a stop switch | One interface (`Q-06`) |
| Hosting | A new and empty project in the cloud already used, at its smallest footprint; or a low-cost host ([87](87-Cloud-Infrastructure.md)) | `OD-18` |
| Not present | A broker, a stream processor, an orchestrator, a container scheduler, a cache, a graph database, a second region, any venue path | Each is a `HOLD` in [100](100-Technology-Selection.md) with the measurement that would lift it |

### 3.2 Version B — Growth

Entered only when income covers the Version A budget for three months, or
when a business is owned and its reporting must run. Version B changes
topology, not contracts:

- The process splits in three: the control process, a worker pool for jobs,
  and the API. They share the same crates.
- PostgreSQL becomes a managed instance with point-in-time recovery, and a
  staging environment appears.
- The financing and portfolio-operations services leave design and are built
  ([55](55-Acquisition-Financing.md), [62](62-Portfolio-Company-Operations.md)).
- The engineering plane takes on more pre-approved change classes
  ([76](76-Autonomous-Engineering.md)).

### 3.3 Version C — Enterprise

Entered only when several companies are owned or a product has paying
customers. This is where assets that are built and off are switched on, each
by its own decision: the event fabric as a broker, the distributed ledger database of
ADR 0113, a warehouse, regional deployment, and specialized compute. Regional
edge cells are switched on only if the owner has opened Door 3, which this
design does not assume.

### 3.4 Migration paths

```mermaid
stateDiagram-v2
    [*] --> A
    A: Version A - one process, one database
    B: Version B - three processes, managed database, staging
    C: Version C - several regions, several companies
    A --> B: income covers A for three months, or a company is owned
    B --> C: several companies or paying customers, and a measured limit
    B --> A: income falls below cost for three months
    C --> B: a region or a plane fails its value review
    A --> [*]: a stop condition of v14.0 section 63 is met
```

| Path | Trigger (all measured) | Steps | Rollback |
|---|---|---|---|
| A to B | Income covers the budget for three months, or a purchase closes; and one bottleneck is measured (job queue wait, restore time, or interface latency) | Restore the database into a managed instance; run both for a week; split the worker; add staging; cut over by configuration | Point configuration back at the single host; the last backup restores there |
| B to C | Several companies or customers; a limit measured in B that only distribution removes | Add a second region read-only; move the event outbox to a broker behind the same event names; add per-company tenancy | Remove the region; the outbox table is still the source |
| B to A | Income below cost for three months | Dump and restore to one host; stop the worker pool and staging | — |
| C to B | A plane or region fails its quarterly value review | Collapse to one region; brokers drain into the outbox | — |

Three things make every path cheap, and they are requirements of Version A:
event names and schemas are stable from the first day
([104](104-Event-Schemas.md)); every table carries a tenant column even when
there is one tenant ([105](105-Database-Design.md)); and every call between
services goes through a trait that can be in-process or remote
([103](103-API-Contracts.md)).

## 4. Contracts

This document owns no events, paths or tables. The contracts that make the
migrations possible are indexed in 103, 104 and 105.

## 5. Brief coverage

### 5.1 Version A — Bootstrap: what to prioritize

| Priority | How Version A delivers it | Document |
|---|---|---|
| Open-source technology | PostgreSQL, DuckDB, Parquet; the platform's own crates | [100](100-Technology-Selection.md) |
| Economical infrastructure | One host; no always-on service beyond the process and the database | [87](87-Cloud-Infrastructure.md), [93](93-FinOps.md) |
| AI model routing | The existing gateway, routed by task class and measured quality per dollar | [31](31-Model-Routing.md) |
| Data acquisition | Public registries, mail alerts, owner-supplied documents | [14](14-Global-Data-Intelligence.md), [21](21-Custom-Data-Feeds.md) |
| Research | Hypothesis records and a sandbox with no credentials | [33](33-Scientific-Discovery.md) |
| Business discovery | Listings parsed from alert mail into a screened pipeline | [48](48-Business-Discovery.md) |
| Acquisition screening | Deterministic screens on size, coverage and fit | [46](46-Business-Acquisition-Engine.md) |
| Financial modeling | Normalized earnings, coverage and debt schedules as code | [49](49-Business-Valuation.md), [55](55-Acquisition-Financing.md) |
| Simulation | The existing simulator, plus deal scenarios | [34](34-Digital-Twins.md) |
| Paper trading | The existing cycle as a daily job | [39](39-Paper-Trading.md) |
| Mobile management | The portal on a phone: approvals inbox, digest, stop switch | [95](95-Mobile-Command-Center.md) |
| Essential risk controls | The protected list, budgets that stop work, the existing limits | [86](86-Autonomy-Authorization.md), [42](42-Financial-Risk.md) |

### 5.2 Version B — Growth: what to introduce

| Introduction | What it means here | Document |
|---|---|---|
| Additional data sources | Paid sources that passed a trial under the value-of-information rule | [22](22-Value-of-Information.md) |
| Scalable processing | A worker pool; still no stream processor | [23](23-Data-Architecture.md) |
| Advanced AI | Retrieval over the knowledge store, evaluation sets, fine-tuning only where a test shows a gain | [30](30-Advanced-AI.md) |
| Financing intelligence | Matching scored against what real lenders answered. The first matching and comparison are Version A (Phases 5 and 7) | [55](55-Acquisition-Financing.md), [56](56-Lender-Discovery.md) |
| Portfolio company integrations | Read-only feeds from an owned company's accounting and payroll | [62](62-Portfolio-Company-Operations.md) |
| Autonomous engineering | More pre-approved change classes, each earned by its record. The judge the author cannot edit, and the first classes, are Version A (Phase 13) | [76](76-Autonomous-Engineering.md) |
| Advanced simulation | Company and financing twins calibrated on real statements | [34](34-Digital-Twins.md) |
| Additional revenue capabilities | The second and third income routes, each as an experiment with a stop condition | [71](71-Revenue-Generation.md) |

### 5.3 Version C — Enterprise: what to design

| Design item | What it means here | Document |
|---|---|---|
| Global infrastructure | More than one region, chosen by where companies and data are | [87](87-Cloud-Infrastructure.md) |
| Multi-region resilience | A second region that can take over within the stated recovery time | [92](92-Disaster-Recovery.md) |
| Distributed intelligence | Per-company agents with a shared knowledge store; regional cells only behind Door 3 | [13](13-Collective-Intelligence.md) |
| Specialized AI infrastructure | Rented accelerators for a training job that a test has justified | [82](82-Model-Evolution.md) |
| Private equity operations | Fund commitments, capital calls and reporting | [66](66-Private-Equity-Fund-Investing.md) |
| Multiple portfolio companies | Tenancy, consolidation and shared services | [67](67-Holding-Company-Management.md) |
| Advanced financial controls | Segregated duties across people, not just principals | [90](90-Compliance-Governance.md) |
| Comprehensive governance | A board pack, an audit trail an outside auditor can use | [90](90-Compliance-Governance.md) |
| Commercial product management | A product with customers, support and a price | [71](71-Revenue-Generation.md) |
| Advanced research computing | Scheduled large experiments, with a classical baseline every time | [33](33-Scientific-Discovery.md), [36](36-Quantum-Architecture.md) |

The brief asks for migration paths between all three versions (section 3.4)
and to avoid enterprise operating expenses during the initial bootstrap
stage (sections 3.1 and 7).

## 6. The twenty-five improvements that matter most

The counterpart of the twenty-five deficiencies in
[03](03-Gap-Analysis.md), in the order they should happen.

| # | Improvement | Closes deficiency | Document |
|---|---|---|---|
| 1 | Finish settling direction: the mission was decided on 2026-12-30; the non-goals and one authorization vocabulary remain | 2 | [01](01-Platform-Mission.md), [86](86-Autonomy-Authorization.md) |
| 2 | Decide whether the repository stays public, and close the development environment properly | 12, 13 | `OD-10`, `OD-11` |
| 3 | Tier the checks into three classes, shrink the default pull-request path and connect the unlinked crates | 6, 14, 15, 16 | [80](80-Architecture-Optimization.md) |
| 4 | Build the lean runtime: one process, one database, one object store | 1, 13 | This document |
| 5 | Build the authority kernel: a protected list in code, approval tokens, three principals | 4 | [86](86-Autonomy-Authorization.md) |
| 6 | Switch on the cost ledger and budgets that stop work | 11 | [93](93-FinOps.md) |
| 7 | Close the scoring loop: every forecast becomes a scored record | 7 | [08](08-Metacognition.md) |
| 8 | Decide `OD-19`; if accepted, admit PostgreSQL by the route ADR 0707 names and model the new domains in it; if declined, model them on the journal | 8 | [23](23-Data-Architecture.md), [105](105-Database-Design.md) |
| 9 | Build document intake with arithmetic reconciliation | 9 | [50](50-Financial-Due-Diligence.md) |
| 10 | Build the account registry and the value-of-information ledger | 11 | [17](17-Account-Management.md), [22](22-Value-of-Information.md) |
| 11 | Build the acquisition research plane from lawful channels | 3 | [45](45-Private-Equity-Architecture.md) |
| 12 | Write valuation, coverage and debt schedules as deterministic code | 3 | [49](49-Business-Valuation.md), [55](55-Acquisition-Financing.md) |
| 13 | Decide Lock 2 before any financing work | 5 | `OD-02` |
| 14 | Extend risk to the enterprise: liquidity, leverage, covenants, concentration | 10 | [42](42-Financial-Risk.md) |
| 15 | Define eight capital pools and a hurdle that includes doing nothing | 10 | [72](72-Enterprise-Capital-Allocation.md), [73](73-Opportunity-Cost.md) |
| 16 | Make independent challenge a recorded step for every `L4` and `L5` request | 4 | [85](85-Independent-Challenge.md) |
| 17 | Make the portal the command center, with an approvals inbox and a stop switch | 20 | [95](95-Mobile-Command-Center.md) |
| 18 | Route models by measured quality per dollar, with an evaluation set per task | 19 | [31](31-Model-Routing.md) |
| 19 | Rank agents by scored contribution and cap the roster | 18 | [27](27-Agent-Organization.md) |
| 20 | Write the failure scenarios before the capabilities they threaten | 25 | [97](97-Failure-Scenarios.md) |
| 21 | Separate real from simulated money in the type system, and open Door 2 before any real act | 17 | [44](44-Financial-Accounting.md) |
| 22 | Give software change a judge with tests the author cannot edit | 22 | [84](84-Autonomous-SDLC.md) |
| 23 | Allow a research sandbox with no credentials | 23, 24 | [33](33-Scientific-Discovery.md) |
| 24 | Order income routes by evidence: research and services before trading | 24 | [71](71-Revenue-Generation.md) |
| 25 | Prune the register and the proposed decision records | 21 | [80](80-Architecture-Optimization.md) |

## 7. Controls, cost and validation

| Concern | Version A | Version B | Version C |
|---|---|---|---|
| Monthly budget (see [93](93-FinOps.md)) | 100 to 500 dollars | 1,000 to 2,500 dollars | 5,000 dollars and up |
| Who can approve a protected action | The owner | The owner | The owner, or a named officer for a named class |
| Recovery | Restore one database and one bucket; loaded every night by the machine, and once a month by the owner from the copy kept apart ([92](92-Disaster-Recovery.md)) | Point-in-time recovery; tested weekly | A second region; tested quarterly |
| Evidence that the version works | A week of jobs with no missed run; a restore that passes; a cost ledger that matches the statement | The same, plus a staging environment that caught a defect | The same, plus a failover exercise |

Validation of the architecture itself:

- The lean closure is an allow-list test once `qip-hq` exists: the crates it
  links are named, and a new edge fails the build.
- The migration requirements (stable event names, a tenant column, calls
  through a trait) are acceptance tests written in Version A, when breaking
  them is still cheap.
- The stop conditions are v14.0's own, in its section 63 and the last column
  of its build order in section 60.1: for example, ninety days after the
  first door with no prize and no customer stops product building, and
  twelve months with less wealth than was put in puts the decision to
  continue, shrink or close to the owner. This review keeps them and adds one
  per phase in [107](107-Implementation-Roadmap.md).

## 8. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| The lean root grows into a second kernel | The carrying cost returns | The allow-list test; a line budget for the root |
| One host is a single point of failure | A day of lost work | Nothing in Version A is time-critical; the nightly restore test is the control |
| PostgreSQL is admitted and the embedded engine stays, giving two stores | Two backup regimes | The embedded engine serves only the existing cycle; nothing new is written to it |
| The owner declines `OD-19` and the accepted refusals stand | No relational store | The new domains are modelled on the journal with projections; the contracts in this set are unchanged, the tables become projections, and constraints move into code and tests |
| Version B is entered on hope | Cost rises before income | The entry trigger is measured income or a closed purchase, nothing else |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-07 | Which existing crates may `qip-hq` link? The proposal is the core libraries for events, storage, financial types, compliance, observability and the model gateway, and nothing from the kernel's closure | The solution-architect session that writes the ADR | Phase 1 |
| Q-08 | Does the daily paper job run on the same host as the process, or on a workflow runner? | Owner (`OD-18`), on measured duration | Phase 1 |
| Q-09 | Is a second hosted model provider admitted, and under which ADR, given that ADR 0037 admits one? | Owner, on a recommendation in [31](31-Model-Routing.md) | Phase 1 |
