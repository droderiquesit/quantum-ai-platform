# Blueprint v4 — independent review and revised architecture

Dated 2026-12-30. This folder is an **independent review** of the platform's
blueprint and code, and a **proposed** revised architecture. It was written
against the brief preserved at
[`source/review-brief-2026-12-30.txt`](source/review-brief-2026-12-30.txt)
(SHA-256 `9a3bc0ccd2a5e1e3eef2f436f8597d0a7e50cbddd92346ffa323c9ede51b3750`).

## What this set is, and what it is not

- **It is advice.** On 2026-12-30 the owner decided that blueprint v14.0
  governs, is updated in place, and keeps its whole scope (ADR 0769). Nothing
  here is a decision until an ADR or a dated owner decision accepts it. The rules files and the three paper-trading layers
  outrank every blueprint, including this one
  ([`../blueprint/README.md`](../blueprint/README.md), "What outranks what").
- **It enables nothing.** No document in this folder opens a live-order path,
  moves money, creates an account, or contacts anyone. Where the brief asks for
  such a capability, the design stops at a draft the owner sends.
- **It replaces nothing and competes with nothing.** Master Blueprint v14.0
  stays the blueprint of record, with v13.0, v12.0 and GCP v3.0 beneath it.
  Every earlier edition is preserved where it was. The name comes from the
  brief; the edition reviewed is v14.0. The same brief was given to two
  sessions. The other one's answer is [`../blueprint-v4/`](../blueprint-v4/README.md),
  which was accepted in part and is cited by ADR 0769 and by code. This one
  moved to a folder of its own so that neither overwrote the other, and
  [`reconciliation.md`](reconciliation.md) compares them. What the owner answered, and what
  that settles here, is at the top of the
  [decision register](decision-register.md).
- **It is not in the register.** The 1,584-row requirement register under
  `../blueprint/requirements/` is unchanged. This set has its own generated
  matrix, [`requirements-matrix.md`](requirements-matrix.md), which tracks the
  brief, not the register.

## Read in this order

1. [`00-Executive-Summary.md`](00-Executive-Summary.md) — the verdict, the scores, the 26-point summary.
2. [`02-Existing-Architecture-Audit.md`](02-Existing-Architecture-Audit.md) and [`03-Gap-Analysis.md`](03-Gap-Analysis.md) — what exists, measured.
3. [`05-Target-Architecture.md`](05-Target-Architecture.md) — Versions A, B and C and the paths between them.
4. [`decision-register.md`](decision-register.md) — what the owner must decide before anything is built.
5. [`107-Implementation-Roadmap.md`](107-Implementation-Roadmap.md) — the order of work.
6. [`115-Executive-Recommendations.md`](115-Executive-Recommendations.md) — the forty final-review answers.
7. [`116-Master-Blueprint.md`](116-Master-Blueprint.md) — the whole design on one page, by reference.

## Conventions every document follows

### Evidence classes

Every number and every claim about the outside world carries one of four
classes. A figure with no class is a defect in the document.

| Mark | Class | Meaning |
|---|---|---|
| **[V]** | Verified | Checked in this review against a named source: a repository command whose output was read, or an external page listed in [`112-Research-References.md`](112-Research-References.md) |
| **[E]** | Estimate | The review's own figure, with the arithmetic or the basis stated beside it |
| **[A]** | Assumption | Taken as true without verification. Material assumptions are listed in [`113-Open-Questions.md`](113-Open-Questions.md) |
| **[U]** | Unresolved | Not known. A lookup or an owner decision is needed before it can be relied on |

No price, rate, return or revenue figure appears without a class. The brief
forbids fabricated pricing and returns; this is how the set keeps to that.

### The four truths about a capability

The brief asks the review to separate what is written down from what runs.
Each capability is described by the furthest of these it has reached.

| State | It means | How it is shown here |
|---|---|---|
| DOCUMENTED | A blueprint, ADR or document describes it | A path under `docs/` |
| IMPLEMENTED | Code exists in the workspace | A crate or file path |
| TESTED | A test in the workspace exercises it | A test path or suite name |
| VERIFIED IN PRODUCTION | It ran in a deployment and an independent party checked the result | Nothing in this repository has reached this state. A development environment was last healthy on 2026-11-14 and is no longer funded |

### Classifying a component

`KEEP` · `IMPROVE` · `REPLACE` · `REMOVE` · `ADD` · `CONSOLIDATE` · `DEFER` ·
`RESEARCH`. These are the brief's eight verdicts. `REMOVE` in this set means
"stop building and exclude from the default build path", never "delete": the
change-management rules forbid discarding work without an ADR.

### Classifying a technology

`ADOPT` · `TRIAL` · `ASSESS` · `HOLD` · `RETIRE`. One table holds every
technology verdict: [`100-Technology-Selection.md`](100-Technology-Selection.md).
Other documents cite it and do not re-decide.

### Autonomy levels

The brief's five levels are the only authorization vocabulary in this set.
[`86-Autonomy-Authorization.md`](86-Autonomy-Authorization.md) maps them to
v14.0's ladder (A0 to A5) and doors.

| Level | Name | Who decides |
|---|---|---|
| L1 | Observation | The system |
| L2 | Experimentation | The system, inside an approved budget |
| L3 | Low-risk automation | The system, after independent validation, reversible only |
| L4 | Controlled production changes | An independent authorizer that is not the author |
| L5 | Protected activities | The owner, explicitly, every time |

### Versions and priorities

| Version | Meaning | Priority | Meaning |
|---|---|---|---|
| A | Bootstrap: one developer, one process, one database | P0 | Blocks everything; do first |
| B | Growth: income exists and pays for the growth | P1 | Version A scope |
| C | Enterprise: several owned companies, several people | P2 | Version B scope |
| | | P3 | Version C scope, or only when a measured need appears |
| | | PX | Do not build |

### Names

- A **logical service** has an identifier of the form `svc.<plane>.<name>`,
  declared once in [`102-Service-Catalog.md`](102-Service-Catalog.md).
- An **event** is `evt.<area>.<name>.v<n>`, declared in
  [`104-Event-Schemas.md`](104-Event-Schemas.md).
- An **API path** starts with `/v1/`, declared in
  [`103-API-Contracts.md`](103-API-Contracts.md).
- A **table** is `schema.table`, declared in
  [`105-Database-Design.md`](105-Database-Design.md).
- A **crate** is `qip-…`. It is either a crate that exists under
  `backend/crates/` or one the catalogue proposes. The checker refuses any
  other.
- A **decision of this review** is `BP4-D<nn>`; an **owner decision** is
  `OD-<nn>`; an **open question** is `Q-<nn>`; a **failure scenario** is
  `F<nn>`; a **brief requirement** is `B<section>.<nn>`.

Two words collide in the existing material and are kept apart here. The crate
`qip-kernel` composes the eight-stage decision cycle. Blueprint v14.0's
"kernel" is the small program that holds the five locks. This set calls the
second one the **authority kernel** and never abbreviates it.

### The shape of a document

Each numbered document states a verdict first, then what exists today with
repository paths, then the design, then a table that names every item the
brief lists for that subject, then controls, cost, validation and open
questions. A subject that another document owns is linked, not repeated.

## Tools

[`tools/bp4.py`](tools/bp4.py) is a standard-library script. It parses the
preserved brief into requirements, checks every document, and writes the
generated views.

```
python3 docs/blueprint-v4-second-review/tools/bp4.py check      # one evidence line per gate
python3 docs/blueprint-v4-second-review/tools/bp4.py items 21   # the brief's items for a section, found or missing
python3 docs/blueprint-v4-second-review/tools/bp4.py brief 21   # the brief's own words for a section
python3 docs/blueprint-v4-second-review/tools/bp4.py matrix     # regenerate requirements-matrix.md
python3 docs/blueprint-v4-second-review/tools/bp4.py finops     # the scenario tables in 93 and 00; also deal, failures,
                                                  # crates, roadmap, backlog, contracts, diagrams and trace
python3 docs/blueprint-v4-second-review/tools/measure.py main   # the figures of document 02, at any commit
```

| Gate | What it refuses |
|---|---|
| `files` | A required file that does not exist |
| `substance` | A numbered document under 40 lines, with fewer than three sections, or with a placeholder marker |
| `links` | An internal link that does not resolve (the rule `documentation.rs` applies) |
| `phrases` | A phrase the repository's documentation gate refuses |
| `mermaid` | A capability document with no diagram, or a diagram that fails the structural lint |
| `names` | A `qip-…` name that is neither an existing crate nor in the catalogue |
| `privacy` | An address, phone number or billing identifier (the repository is public) |
| `scorecard` | A scorecard whose stated means are not the arithmetic of its table |
| `answers` | One of the forty closing questions missing, reworded, or without a state and a measure |
| `failures` | Fewer than 75 failure scenarios, or one without all ten attributes |
| `finops`, `dealmodel` | A table that is not the arithmetic of its input file |
| `summary` | A summary without the brief's 26 headings and two lists of 25, or with a figure that none of the documents it links to contains |
| `crates` | A crate on disk with no class, or a class table that differs from `tools/crate-classes.json` |
| `roadmap`, `backlog` | A phase or a story without its attributes, a dependency cycle, or a stale table |
| `readiness` | A readiness gate with no evidence, judge, phase or state |
| `contracts` | An event, path, table or question declared twice, or an index that is stale |
| `diagrams` | An index of diagrams that differs from the diagrams |
| `refs` | An identifier such as `OD-10` or `F64` that no table defines |
| `trace` | A section of the brief with no document, state or phase in the table of [111](111-Requirements-Traceability.md) |
| `coverage` | A brief item not named in the document its section maps to |
| `matrix` | A requirements matrix that is stale |

The checker proves that a term was addressed and that numbers add up. It does
not prove a design is right. [`audit-progress.md`](audit-progress.md) records
which gates ran and what they printed.

## Tracking files

| File | Holds |
|---|---|
| [`audit-progress.md`](audit-progress.md) | What was inspected, what was measured, what was not reached |
| [`decision-register.md`](decision-register.md) | The review's decisions (`BP4-D`) and the owner's open decisions (`OD`) |
| [`requirements-matrix.md`](requirements-matrix.md) | Generated: every requirement in the brief, its status, evidence and document |
| [`next-session.md`](next-session.md) | The handoff: what stands, what waits, what can be done now, and where the next prompt is |
| [`reconciliation.md`](reconciliation.md) | This review beside the first one: where they agree, where they do not, and which to believe |

## Index

### Summary, audit and architecture

| # | Document | Holds |
|---|---|---|
| 00 | [Executive Summary](00-Executive-Summary.md) | Verdict, scores, top deficiencies and improvements, the 26-point summary |
| 01 | [Platform Mission](01-Platform-Mission.md) | The mission the brief states, tested against v14.0 and the rules files |
| 02 | [Existing Architecture Audit](02-Existing-Architecture-Audit.md) | Measured state of code, tests, documents and deployment; a verdict per component |
| 03 | [Gap Analysis](03-Gap-Analysis.md) | Missing, incorrect, redundant, over- and under-engineered, by the brief's sixteen tests |
| 04 | [Enterprise Architecture](04-Enterprise-Architecture.md) | The thirty-four architecture views the brief lists, each assessed |
| 05 | [Target Architecture](05-Target-Architecture.md) | Versions A, B and C, the sixteen planes and the migration paths |
| 06 | [Business Capabilities](06-Business-Capabilities.md) | Capability map, value streams and which capability earns first |

### Intelligence

| # | Document | Holds |
|---|---|---|
| 07 | [Intelligence Architecture](07-Intelligence-Architecture.md) | The thirty intelligence capabilities, each with ten attributes |
| 08 | [Metacognition](08-Metacognition.md) | Calibration, self-scoring and knowing what is not known |
| 09 | [Causal Intelligence](09-Causal-Intelligence.md) | Causal graphs, identification and refutation |
| 10 | [Counterfactual Intelligence](10-Counterfactual-Intelligence.md) | What-if evaluation and decision replay |
| 11 | [World Models](11-World-Models.md) | State, dynamics and forecast scoring |
| 12 | [Strategic Intelligence](12-Strategic-Intelligence.md) | Game-theoretic, competitive and long-horizon reasoning |
| 13 | [Collective Intelligence](13-Collective-Intelligence.md) | Panels, debate, aggregation and disagreement |
| 29 | [Decision Intelligence](29-Decision-Intelligence.md) | From evidence to a sized, authorized decision |

### Data, accounts and knowledge

| # | Document | Holds |
|---|---|---|
| 14 | [Global Data Intelligence](14-Global-Data-Intelligence.md) | The six families of information and where each lawfully comes from |
| 15 | [Data Discovery](15-Data-Discovery.md) | Finding and assessing sources |
| 16 | [Data Procurement](16-Data-Procurement.md) | The eighteen-step procurement path and its approvals |
| 17 | [Account Management](17-Account-Management.md) | The account registry and its thirteen-state lifecycle |
| 18 | [Email Management](18-Email-Management.md) | Mailboxes, aliases and inbound mail as a data feed |
| 19 | [Identity Architecture](19-Identity-Architecture.md) | Principals, workload identity and authorization |
| 20 | [Secrets Management](20-Secrets-Management.md) | Brokered use of credentials that are never revealed |
| 21 | [Custom Data Feeds](21-Custom-Data-Feeds.md) | The feed engine, its tools and its legal limits |
| 22 | [Value of Information](22-Value-of-Information.md) | Paying for data only where it changes a decision |
| 23 | [Data Architecture](23-Data-Architecture.md) | Stores, the nine layers and the four times |
| 24 | [Data Governance](24-Data-Governance.md) | Classification, lineage, licences and retention |
| 25 | [Knowledge Graph](25-Knowledge-Graph.md) | Entities, relations and graph retrieval |
| 26 | [Institutional Memory](26-Institutional-Memory.md) | The ten memory types and how each is written and read |

### Agents and AI

| # | Document | Holds |
|---|---|---|
| 27 | [Agent Organization](27-Agent-Organization.md) | The agent roster by group, and which roles are deterministic services instead |
| 28 | [Agent Orchestration](28-Agent-Orchestration.md) | Delegation limits, budgets, handoffs and stopping rules |
| 30 | [Advanced AI](30-Advanced-AI.md) | The twenty-nine approaches and sixteen tools, each with a verdict |
| 31 | [Model Routing](31-Model-Routing.md) | The gateway, effort and model selection, caching and budgets |
| 32 | [Continuous Learning](32-Continuous-Learning.md) | The learning lifecycle and its proof |
| 33 | [Scientific Discovery](33-Scientific-Discovery.md) | Hypotheses, experiments and the trial ledger |
| 34 | [Digital Twins](34-Digital-Twins.md) | Twin targets, simulations and methods |
| 35 | [Mathematical Intelligence](35-Mathematical-Intelligence.md) | The eighteen methods and thirteen libraries |
| 36 | [Quantum Architecture](36-Quantum-Architecture.md) | Research-only quantum, with a classical baseline every time |
| 82 | [Model Evolution](82-Model-Evolution.md) | Model registry, promotion and retirement |

### Markets and money

| # | Document | Holds |
|---|---|---|
| 37 | [Strategy Factory](37-Strategy-Factory.md) | The twenty-three styles and the seventeen-step lifecycle |
| 38 | [Backtesting](38-Backtesting.md) | Costs, biases and the tests that stop self-deception |
| 39 | [Paper Trading](39-Paper-Trading.md) | The boundary, the simulator and the promotion evidence |
| 40 | [Portfolio Management](40-Portfolio-Management.md) | Construction, sizing and rebalancing |
| 41 | [Capital Management](41-Capital-Management.md) | Treasury, liquidity and the order of money |
| 42 | [Financial Risk](42-Financial-Risk.md) | The independent risk engine across every pool |
| 43 | [Financial Execution](43-Financial-Execution.md) | What execution means while every order is simulated or owner-placed |
| 44 | [Financial Accounting](44-Financial-Accounting.md) | Double entry, real and simulated money kept apart, close and tax |

### Private equity and acquisitions

| # | Document | Holds |
|---|---|---|
| 45 | [Private Equity Architecture](45-Private-Equity-Architecture.md) | The acquisition research plane end to end |
| 46 | [Business Acquisition Engine](46-Business-Acquisition-Engine.md) | The twenty-two deal types and the seventeen questions |
| 47 | [Deal Origination](47-Deal-Origination.md) | Lawful channels, intake and the pipeline |
| 48 | [Business Discovery](48-Business-Discovery.md) | Sources, industries, criteria and the larger-company profile |
| 49 | [Business Valuation](49-Business-Valuation.md) | Twelve methods, normalization and the maximum sustainable price |
| 50 | [Financial Due Diligence](50-Financial-Due-Diligence.md) | Quality of earnings, proof of cash and the data room |
| 51 | [Commercial Due Diligence](51-Commercial-Due-Diligence.md) | Customers, market and competition |
| 52 | [Operational Due Diligence](52-Operational-Due-Diligence.md) | Operations and people |
| 53 | [Technology Due Diligence](53-Technology-Due-Diligence.md) | Systems, security and technical debt |
| 54 | [Legal Due Diligence](54-Legal-Due-Diligence.md) | Contracts, licences, claims and the questions for counsel |
| 55 | [Acquisition Financing](55-Acquisition-Financing.md) | The capital stack, coverage, covenants and stress |
| 56 | [Lender Discovery](56-Lender-Discovery.md) | The lender registry and what may be drafted |
| 57 | [Investor Discovery](57-Investor-Discovery.md) | The investor registry and the securities-law boundary |
| 58 | [Transaction Structuring](58-Transaction-Structuring.md) | Asset or stock, price mechanics and protections |
| 59 | [Negotiation Intelligence](59-Negotiation-Intelligence.md) | Preparation, ranges and concessions |
| 60 | [Business Transformation](60-Business-Transformation.md) | Value-creation levers and their evidence |
| 61 | [Post-Acquisition Planning](61-Post-Acquisition-Planning.md) | Pre-closing to the three-to-five year plan |
| 62 | [Portfolio Company Operations](62-Portfolio-Company-Operations.md) | The operating system of an owned company |
| 63 | [Business Scaling](63-Business-Scaling.md) | Growth without proportional hiring |
| 64 | [Mergers and Acquisitions](64-Mergers-and-Acquisitions.md) | Add-ons and integration |
| 65 | [Roll-Up Strategies](65-Roll-Up-Strategies.md) | When a roll-up creates value and when it destroys it |
| 66 | [Private Equity Fund Investing](66-Private-Equity-Fund-Investing.md) | Evaluating funds as a limited partner |
| 67 | [Holding Company Management](67-Holding-Company-Management.md) | Entities, consolidation and shared services |
| 68 | [Exit Strategies](68-Exit-Strategies.md) | Routes out and readiness |
| 69 | [Capital Recycling](69-Capital-Recycling.md) | Where returned capital goes next |
| 70 | [Business Creation](70-Business-Creation.md) | Build, buy, partner, invest, license or reject |
| 71 | [Revenue Generation](71-Revenue-Generation.md) | Candidate revenue lines ranked by evidence |
| 72 | [Enterprise Capital Allocation](72-Enterprise-Capital-Allocation.md) | The eight pools and the rule that moves money between them |
| 73 | [Opportunity Cost](73-Opportunity-Cost.md) | The hurdle every use of money and time must clear |

### Evolution and engineering

| # | Document | Holds |
|---|---|---|
| 74 | [Capability Expansion](74-Capability-Expansion.md) | How a new capability earns its place |
| 75 | [Autonomous Evolution](75-Autonomous-Evolution.md) | What the system may change about itself |
| 76 | [Autonomous Engineering](76-Autonomous-Engineering.md) | The factory, the judge and the limits |
| 77 | [Autonomous Bug Repair](77-Autonomous-Bug-Repair.md) | From a failure to a verified fix |
| 78 | [Autonomous Feature Development](78-Autonomous-Feature-Development.md) | From a need to a released slice |
| 79 | [Technology Intelligence](79-Technology-Intelligence.md) | The thirteen-step discovery process and the radar |
| 80 | [Architecture Optimization](80-Architecture-Optimization.md) | Removing, consolidating and measuring |
| 81 | [Autonomous Testing](81-Autonomous-Testing.md) | Test generation, mutation and independent verification |
| 83 | [Self-Healing](83-Self-Healing.md) | Detection, diagnosis, repair and drills |
| 84 | [Autonomous SDLC](84-Autonomous-SDLC.md) | The thirteen stages and the tools evaluated |
| 85 | [Independent Challenge](85-Independent-Challenge.md) | The function that argues against every material decision |
| 86 | [Autonomy Authorization](86-Autonomy-Authorization.md) | Five levels, the protected list and how authority is granted |

### Infrastructure, security and operations

| # | Document | Holds |
|---|---|---|
| 87 | [Cloud Infrastructure](87-Cloud-Infrastructure.md) | Providers and runtimes evaluated; the sixteen planes placed |
| 88 | [Network Architecture](88-Network-Architecture.md) | Zones, egress and segmentation |
| 89 | [Security Architecture](89-Security-Architecture.md) | The seventeen controls, including injection and poisoning |
| 90 | [Compliance Governance](90-Compliance-Governance.md) | Legal pages, regulated activities and records |
| 91 | [Observability SRE](91-Observability-SRE.md) | Objectives, indicators, error budgets and recovery targets |
| 92 | [Disaster Recovery](92-Disaster-Recovery.md) | Backup, restore and loss scenarios |
| 93 | [FinOps](93-FinOps.md) | Sixteen unit costs and seven monthly scenarios |
| 94 | [Development Efficiency](94-Development-Efficiency.md) | The mobile cloud development environment and its commands |
| 95 | [Mobile Command Center](95-Mobile-Command-Center.md) | Twenty-two dashboards and the approval flow |
| 96 | [Improvement Scheduler](96-Improvement-Scheduler.md) | What runs continuously, hourly, daily, weekly and monthly |

### Assurance, reference and plan

| # | Document | Holds |
|---|---|---|
| 97 | [Failure Scenarios](97-Failure-Scenarios.md) | Seventy-five and more scenarios and twelve months without revenue |
| 98 | [Performance Metrics](98-Performance-Metrics.md) | Indicators for the nine areas the brief names |
| 99 | [Architecture Scorecard](99-Architecture-Scorecard.md) | Thirty-three dimensions, original and revised, design and build apart |
| 100 | [Technology Selection](100-Technology-Selection.md) | Every technology the brief names, with one verdict |
| 101 | [Architecture Decisions](101-Architecture-Decisions.md) | The review's decisions in ADR form |
| 102 | [Service Catalog](102-Service-Catalog.md) | Logical services, planes, packaging and owners |
| 103 | [API Contracts](103-API-Contracts.md) | Paths, payloads, errors and authorization |
| 104 | [Event Schemas](104-Event-Schemas.md) | The envelope and every event |
| 105 | [Database Design](105-Database-Design.md) | Schemas, tables and keys |
| 106 | [Repository Structure](106-Repository-Structure.md) | Where new code goes, and which checks run when |
| 107 | [Implementation Roadmap](107-Implementation-Roadmap.md) | Phases 0 to 26, challenged and reordered |
| 108 | [Prioritized Backlog](108-Prioritized-Backlog.md) | Epics, features, stories and tasks |
| 109 | [Testing Strategy](109-Testing-Strategy.md) | What proves each kind of claim |
| 110 | [Production Readiness](110-Production-Readiness.md) | The gates before anything real |
| 111 | [Requirements Traceability](111-Requirements-Traceability.md) | How the brief maps to this set, with the generated matrix |
| 112 | [Research References](112-Research-References.md) | Every external fact, its source and its class |
| 113 | [Open Questions](113-Open-Questions.md) | What is assumed, unknown or the owner's to answer |
| 114 | [Architecture Diagrams](114-Architecture-Diagrams.md) | An index of every diagram, and the system-level ones |
| 115 | [Executive Recommendations](115-Executive-Recommendations.md) | The forty final-review answers and corrective actions |
| 116 | [Master Blueprint](116-Master-Blueprint.md) | The consolidated design, by reference |

## Other contents

| Path | Holds |
|---|---|
| [`source/review-brief-2026-12-30.txt`](source/review-brief-2026-12-30.txt) | The brief, byte for byte as received |
| [`tools/bp4.py`](tools/bp4.py) | The checker and generator |
| [`tools/measure.py`](tools/measure.py) | Counts the repository at one commit, from tracked files only |
| [`tools/coverage-map.json`](tools/coverage-map.json) | Which document answers which section of the brief |
| [`tools/finops-inputs.json`](tools/finops-inputs.json) | Unit prices with their source class, and the scenario allocations |
