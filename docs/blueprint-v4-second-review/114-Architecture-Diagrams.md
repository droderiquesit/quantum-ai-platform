# 114 — Architecture Diagrams

Every diagram of this set in one index, and the seven that no single document
owns: they follow one thing across several planes. The platform on one page is in
[116](116-Master-Blueprint.md); Version A as machines is in
[05](05-Target-Architecture.md) and [87](87-Cloud-Infrastructure.md).

## 1. Verdict

- **A drawing is a claim, and most can be checked.** An arrow says "this may
  reach that". Where an arrow is missing on purpose, a test should assert its
  absence. The best example: no arrow runs from any service to a bank
  ([43](43-Financial-Execution.md)). Class `ADD`, priority `P2`.
- **A lint is not a renderer.** The structural check of this set passed a
  diagram that the real parser refused. All of them were then drawn in a
  browser, and the lint learned the rule it had missed (section 8).
- **Drawn for a phone.** Forty diagrams that ran sideways now run downwards, and
  the messages of nine sequences are wrapped.
- **What should not be built:** a drawing tool, a second copy of a diagram in
  another document, or a picture kept as an image nobody can compare.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| Mermaid diagrams outside this folder | `docs/**` | None | Counted on 2026-12-30 [V]. Earlier editions describe flows in words and tables |
| A gate that renders diagrams | — | Absent | The `documentation` acceptance suite checks links and phrases |
| This set's lint and index | `tools/bp4.py`, checks `mermaid` and `diagrams` | IMPLEMENTED | The index below is written by script and refused when stale |

## 3. Design

### 3.1 One decision, end to end

```mermaid
%%{init: {"sequence": {"wrap": true, "width": 130, "actorMargin": 30}}}%%
sequenceDiagram
    participant D as Data and knowledge
    participant A as Author
    participant R as Risk
    participant C as Challenger
    participant K as Authority
    participant O as Owner
    participant B as Books and record
    D->>A: Facts, each with a source and the time it became known
    A->>A: Two options or more, one of them to do nothing
    A->>B: A forecast for each option, before anyone decides
    A->>R: Does it fit every limit?
    R-->>A: Yes, or the limit that refuses it
    A->>K: The request
    K->>C: The request alone, without the author's notes
    C->>D: Reads the sources itself
    C-->>K: Findings, and one other explanation
    K->>O: Worst case first, objections beside it
    O-->>K: Signs this one request, refuses, or lets it lapse into no
    O->>B: Did it outside the platform, with a document as proof
    B->>B: Entry matched to a statement
    B-->>A: The outcome. The forecast is scored
    B-->>C: The outcome. The findings are scored
```

Below `L4` the owner is not asked: a grant or the judge decides
([86](86-Autonomy-Authorization.md)). The states are in
[29](29-Decision-Intelligence.md), the challenge in
[85](85-Independent-Challenge.md).

### 3.2 One document, from the seller to a price

```mermaid
flowchart TB
    S["The seller's tax return, by the owner's upload"] --> C["Class set by the channel, before any model reads it"]
    C --> RAW[("Kept once, as received, under its hash")]
    RAW --> RD["Reader: where each amount stands"]
    RD --> CODE["Code reads the amount at that place"]
    CODE --> OK{"Found there, and ties to the totals?"}
    OK -->|"no"| ASK["A person reads that page"]
    ASK --> REC
    OK -->|"yes"| REC{"Agrees with the bank statements and the books?"}
    REC -->|"no"| F["A finding with an amount"]
    REC -->|"yes"| E["Verified earnings"]
    F --> E
    E --> V["Value by several methods, as a range"]
    E --> DEBT["Debt it can carry, after the owner's pay and at stress"]
    V --> CEIL["The highest price that still passes"]
    DEBT --> CEIL
    CEIL --> CH["Challenger"]
    CH --> M["Memo: yes, no, or not yet, with what would change it"]
    M --> O["The owner"]
```

Owned by [24](24-Data-Governance.md), [23](23-Data-Architecture.md),
[50](50-Financial-Due-Diligence.md), [49](49-Business-Valuation.md),
[55](55-Acquisition-Financing.md) and [46](46-Business-Acquisition-Engine.md).
An unverified dollar is not removed quietly. It becomes a finding that lowers the
ceiling.

### 3.3 One change to the software

```mermaid
flowchart TB
    G["A gap with a cost, or a defect"] --> P["A page or a packet: number, today's value, predicted range, cap"]
    P --> W{"In the week the owner signed?"}
    W -->|"no"| WAIT["Waits"]
    W -->|"yes"| S["One session, one branch"]
    S --> CI["Checks the author can see"]
    CI --> J["Judge: another identity, tests the author cannot see"]
    J --> P2{"Touches the protected floor?"}
    P2 -->|"yes"| O["The owner signs this change"]
    P2 -->|"no"| M["Merged by an identity that is not the author"]
    O --> M
    M --> REL["Released switched off, then on for one use"]
    REL --> MEAS{"Inside the predicted range by its date?"}
    MEAS -->|"yes"| K["Kept, with its monthly cost"]
    MEAS -->|"no"| U["Changed once, or removed"]
```

Owned by [74](74-Capability-Expansion.md), [96](96-Improvement-Scheduler.md),
[76](76-Autonomous-Engineering.md), [81](81-Autonomous-Testing.md),
[84](84-Autonomous-SDLC.md) and [75](75-Autonomous-Evolution.md).

### 3.4 One dollar

```mermaid
flowchart TB
    subgraph REAL["Real money: only the owner moves it"]
        SRC["Savings, a customer, an owned company"] --> BANK["The owner's bank"]
        BANK --> OUT["A bill, a purchase, a repayment"]
    end
    subgraph SEEN["What the platform sees"]
        ST["Statement, supplied by the owner"] --> BK["Books: one entry, two sides"]
        BK --> POOL["Eight pools with floors"]
        POOL --> PROP["Proposal: cost, worst case, against doing nothing"]
        PROP --> LIM{"Inside every limit?"}
    end
    subgraph PAPER["Paper money: another type, another book"]
        SIM["Simulated fills"] --> PB["Paper book"]
    end
    BANK --> ST
    LIM -->|"yes, and signed"| OUT
    OUT --> ST
```

There is no arrow between the two books, and there must never be one
([44](44-Financial-Accounting.md)). The order in which pools fill is in
[72](72-Enterprise-Capital-Allocation.md), the hurdle in
[73](73-Opportunity-Cost.md).

### 3.5 Where trust changes hands

```mermaid
flowchart TB
    subgraph Z0["Outside: believed by nobody"]
        MAIL["Mail"] --- WEB["Pages, filings, packages"] --- PAPERS["Sellers' papers"]
    end
    subgraph Z1["Reading: sees hostile text, holds no secret, sends nothing"]
        RD["Reader"] --- BOX["Sandbox: no network"]
    end
    subgraph Z2["Thinking: private facts, drafts only"]
        AG["Author, challenger"] --- MOD["Rented models, one door"]
    end
    subgraph Z3["Deciding: typed requests, no free text"]
        KER["Authority"] --- LIM["Limits"] --- REC["Record"]
    end
    subgraph Z4["The owner's own hands"]
        DEV["Device that signs"] --- ACT["Bank, letters, accounts"]
    end
    Z0 -->|"bytes, quoted and marked"| Z1
    Z1 -->|"typed fields with a source"| Z2
    Z2 -->|"a request of a known class"| Z3
    Z3 -->|"one request to read"| Z4
    Z4 -->|"one signature, one use"| Z3
```

Each boundary narrows what may cross it. Text becomes fields, fields become a
request, a request becomes one signature. Nothing in zones 0 to 3 can reach the
bank ([88](88-Network-Architecture.md), [89](89-Security-Architecture.md)).

### 3.6 When something breaks

```mermaid
flowchart TB
    SIGN["A rule fires, a job is late, or the machine is silent"] --> WHO{"Money, a record, an approval or the paper line?"}
    WHO -->|"yes"| STOP["Everything above L1 stops. A restart does not lift it"]
    WHO -->|"no"| RUN{"One drilled runbook fits?"}
    RUN -->|"yes"| FIX["Act once, check by another measure"]
    RUN -->|"no"| HOLD["That part waits, the rest goes on"]
    FIX -->|"not healthy"| HOLD
    FIX -->|"healthy"| DONE["Closed, and shown in the digest"]
    STOP --> TELL["The owner's phone: a kind and a time"]
    HOLD --> TELL
    TELL --> LOST{"Is data or the machine gone?"}
    LOST -->|"yes"| REST["Restore from the copy kept apart, compare the totals"]
    LOST -->|"no"| CAUSE["Find the cause"]
    REST --> CAUSE
    CAUSE --> TEST["A test that would have caught it"]
    TEST --> LIFT["The owner lifts the stop, by name, on the record"]
```

Owned by [91](91-Observability-SRE.md), [83](83-Self-Healing.md),
[95](95-Mobile-Command-Center.md), [92](92-Disaster-Recovery.md) and
[97](97-Failure-Scenarios.md). While nobody looks, the platform is idle and safe.

### 3.7 Versions B and C, if they are earned

```mermaid
flowchart TB
    subgraph VB["Version B: one region, three processes"]
        API["Interface"] --> CTL["Control process"]
        CTL -->|"jobs"| WORK["Worker pool"]
        CTL --> DB[("Managed database: any point in time")]
        WORK --> DB
        STG["Rehearsal copy"] -.->|"same release first"| CTL
        CO["Owned company's books and payroll, read only"] --> WORK
    end
    subgraph VC["Version C: several regions, several companies"]
        R1["Region 1"] --> BUS["Events under the same names, on a broker"]
        R2["Region 2"] --> BUS
        BUS --> WH[("Warehouse")]
        R1 --> T["One tenant for each company: its own limits, budget and week"]
    end
    VB -->|"several companies or customers, and a measured limit"| VC
    VC -->|"a region fails its review"| VB
```

Nothing in Version C is new to the repository: the event fabric, the regional
cells and the distributed ledger are built and switched off. Turning one on is a
decision with its own number, never a side effect of growing
([05](05-Target-Architecture.md) section 3.3).

## 4. Contracts

This document declares none. A diagram uses the names of
[102](102-Service-Catalog.md) or plain words, and never a third name.

| Convention | Reason |
|---|---|
| Labels in quotes; commas, never semicolons | A semicolon ends the statement and the diagram is lost |
| Downwards unless it stays under 900 points wide | A phone shows about 400 |
| One drawing for each subject, in the document that owns it | Two copies differ within a month |

## 5. Brief coverage

"Generate Mermaid architecture diagrams for every major capability, integration,
data flow and decision lifecycle."

| Asked for | Where drawn |
|---|---|
| Every major capability | One or more in each capability document, 04 to 96, by gate |
| Integration | Mail [21](21-Custom-Data-Feeds.md); models [31](31-Model-Routing.md); secrets [20](20-Secrets-Management.md); identity [19](19-Identity-Architecture.md); bank and broker, on paper [43](43-Financial-Execution.md); outside hosts [88](88-Network-Architecture.md); code host [94](94-Development-Efficiency.md) |
| Data flow | 3.2, 3.4; [23](23-Data-Architecture.md), [25](25-Knowledge-Graph.md), [26](26-Institutional-Memory.md), [104](104-Event-Schemas.md) |
| Decision lifecycle | 3.1; [29](29-Decision-Intelligence.md), [86](86-Autonomy-Authorization.md), [37](37-Strategy-Factory.md), [46](46-Business-Acquisition-Engine.md), [77](77-Autonomous-Bug-Repair.md) |

"Include service boundaries, API contracts, event schemas, database entities,
authorization boundaries, dependencies, failure handling and financial controls."

| Asked for | Written | Drawn |
|---|---|---|
| Service boundaries | [102](102-Service-Catalog.md) | [102](102-Service-Catalog.md), [116](116-Master-Blueprint.md) |
| API contracts | [103](103-API-Contracts.md) | [103](103-API-Contracts.md) |
| Event schemas | [104](104-Event-Schemas.md) | [104](104-Event-Schemas.md) |
| Database entities | [105](105-Database-Design.md) | [105](105-Database-Design.md), [45](45-Private-Equity-Architecture.md) |
| Authorization boundaries | [86](86-Autonomy-Authorization.md) | 3.5 |
| Dependencies | [106](106-Repository-Structure.md), [107](107-Implementation-Roadmap.md) | [106](106-Repository-Structure.md), [107](107-Implementation-Roadmap.md) |
| Failure handling | [97](97-Failure-Scenarios.md) | 3.6 |
| Financial controls | [42](42-Financial-Risk.md), [72](72-Enterprise-Capital-Allocation.md) | 3.4 |

### 5.1 The index

"Drawn there" is the heading the diagram stands under, read by script. Kinds:
flow, sequence, states, records.

<!-- diagrams:begin -->
| Document | Drawn there |
|---|---|
| [00](00-Executive-Summary.md) Executive Summary | Four decisions come first (flow) |
| [01](01-Platform-Mission.md) Platform Mission | The order of obligations (flow) |
| [02](02-Existing-Architecture-Audit.md) Existing Architecture Audit | How the audit was done (flow) |
| [03](03-Gap-Analysis.md) Gap Analysis | Conflicts between the three layers (flow) |
| [04](04-Enterprise-Architecture.md) Enterprise Architecture | The design as a whole (flow) |
| [05](05-Target-Architecture.md) Target Architecture | Version A — Bootstrap (flow); Migration paths (states) |
| [06](06-Business-Capabilities.md) Business Capabilities | The design as a whole (flow) |
| [07](07-Intelligence-Architecture.md) Intelligence Architecture | The design as a whole (flow) |
| [08](08-Metacognition.md) Metacognition | The design as a whole (flow) |
| [09](09-Causal-Intelligence.md) Causal Intelligence | The design as a whole (flow) |
| [10](10-Counterfactual-Intelligence.md) Counterfactual Intelligence | Two questions, two standings (sequence) |
| [11](11-World-Models.md) World Models | The design as a whole (flow) |
| [12](12-Strategic-Intelligence.md) Strategic Intelligence | The design as a whole (flow) |
| [13](13-Collective-Intelligence.md) Collective Intelligence | The design as a whole (flow) |
| [14](14-Global-Data-Intelligence.md) Global Data Intelligence | One record, five lawful classes (flow) |
| [15](15-Data-Discovery.md) Data Discovery | The path (flow) |
| [16](16-Data-Procurement.md) Data Procurement | The case (states) |
| [17](17-Account-Management.md) Account Management | The design as a whole (states) |
| [18](18-Email-Management.md) Email Management | The design as a whole (flow) |
| [19](19-Identity-Architecture.md) Identity Architecture | Five kinds of principal, and what each can prove (flow) |
| [20](20-Secrets-Management.md) Secrets Management | Brokered use (sequence) |
| [21](21-Custom-Data-Feeds.md) Custom Data Feeds | The life of a feed (states); Inbound mail is the listing channel (flow) |
| [22](22-Value-of-Information.md) Value of Information | The kill rule (flow) |
| [23](23-Data-Architecture.md) Data Architecture | Version A (flow) |
| [24](24-Data-Governance.md) Data Governance | Classification (flow) |
| [25](25-Knowledge-Graph.md) Knowledge Graph | Two tables and one read rule (flow) |
| [26](26-Institutional-Memory.md) Institutional Memory | One store, written by events (flow) |
| [27](27-Agent-Organization.md) Agent Organization | The test for a role (flow) |
| [28](28-Agent-Orchestration.md) Agent Orchestration | A run (states) |
| [29](29-Decision-Intelligence.md) Decision Intelligence | The lifecycle (states) |
| [30](30-Advanced-AI.md) Advanced AI | The design as a whole (flow) |
| [31](31-Model-Routing.md) Model Routing | The design as a whole (flow) |
| [32](32-Continuous-Learning.md) Continuous Learning | The design as a whole (flow) |
| [33](33-Scientific-Discovery.md) Scientific Discovery | The design as a whole (flow) |
| [34](34-Digital-Twins.md) Digital Twins | The design as a whole (flow) |
| [35](35-Mathematical-Intelligence.md) Mathematical Intelligence | The design as a whole (flow) |
| [36](36-Quantum-Architecture.md) Quantum Architecture | The design as a whole (flow) |
| [37](37-Strategy-Factory.md) Strategy Factory | The lifecycle (states) |
| [38](38-Backtesting.md) Backtesting | What one run records (flow) |
| [39](39-Paper-Trading.md) Paper Trading | The boundary, as it is and as it should be (flow) |
| [40](40-Portfolio-Management.md) Portfolio Management | From idea to proposal (flow) |
| [41](41-Capital-Management.md) Capital Management | The position, projected (flow); The states of a pool (states) |
| [42](42-Financial-Risk.md) Financial Risk | One gate, two planes (flow) |
| [43](43-Financial-Execution.md) Financial Execution | Four records around one act (sequence) |
| [44](44-Financial-Accounting.md) Financial Accounting | Two kinds of money (flow) |
| [45](45-Private-Equity-Architecture.md) Private Equity Architecture | The plane (flow); The records (records) |
| [46](46-Business-Acquisition-Engine.md) Business Acquisition Engine | The stages of a case (states) |
| [47](47-Deal-Origination.md) Deal Origination | The loop (flow) |
| [48](48-Business-Discovery.md) Business Discovery | The design as a whole (flow) |
| [49](49-Business-Valuation.md) Business Valuation | From documents to a range (flow) |
| [50](50-Financial-Due-Diligence.md) Financial Due Diligence | One engine (flow) |
| [51](51-Commercial-Due-Diligence.md) Commercial Due Diligence | The evidence, cheapest first (flow) |
| [52](52-Operational-Due-Diligence.md) Operational Due Diligence | From a visit to a record (flow) |
| [53](53-Technology-Due-Diligence.md) Technology Due Diligence | Two tracks (flow) |
| [54](54-Legal-Due-Diligence.md) Legal Due Diligence | Public records first (sequence) |
| [55](55-Acquisition-Financing.md) Acquisition Financing | The financing engine (flow) |
| [56](56-Lender-Discovery.md) Lender Discovery | Matching (flow) |
| [57](57-Investor-Discovery.md) Investor Discovery | The gate (flow) |
| [58](58-Transaction-Structuring.md) Transaction Structuring | From findings to terms (flow) |
| [59](59-Negotiation-Intelligence.md) Negotiation Intelligence | The ceiling (flow) |
| [60](60-Business-Transformation.md) Business Transformation | From findings to a plan, with a wall (flow) |
| [61](61-Post-Acquisition-Planning.md) Post-Acquisition Planning | From diligence to a tracked plan (flow) |
| [62](62-Portfolio-Company-Operations.md) Portfolio Company Operations | One direction (flow) |
| [63](63-Business-Scaling.md) Business Scaling | From the constraint to a lever (flow) |
| [64](64-Mergers-and-Acquisitions.md) Mergers and Acquisitions | Four layers, decided on the third (flow); One synergy, counted once (states) |
| [65](65-Roll-Up-Strategies.md) Roll-Up Strategies | The add-on pipeline (flow) |
| [66](66-Private-Equity-Fund-Investing.md) Private Equity Fund Investing | One evaluation (flow) |
| [67](67-Holding-Company-Management.md) Holding Company Management | The structure, if it is ever justified (flow) |
| [68](68-Exit-Strategies.md) Exit Strategies | The review (flow) |
| [69](69-Capital-Recycling.md) Capital Recycling | From gross to free (flow) |
| [70](70-Business-Creation.md) Business Creation | From an idea to a verdict (flow) |
| [71](71-Revenue-Generation.md) Revenue Generation | The experiment record (states) |
| [72](72-Enterprise-Capital-Allocation.md) Enterprise Capital Allocation | The order money moves in (flow) |
| [73](73-Opportunity-Cost.md) Opportunity Cost | Three costs on every proposal (flow) |
| [74](74-Capability-Expansion.md) Capability Expansion | The loop (flow) |
| [75](75-Autonomous-Evolution.md) Autonomous Evolution | The loop (flow) |
| [76](76-Autonomous-Engineering.md) Autonomous Engineering | One packet, one session (flow) |
| [77](77-Autonomous-Bug-Repair.md) Autonomous Bug Repair | The life of a defect (states) |
| [78](78-Autonomous-Feature-Development.md) Autonomous Feature Development | The path (flow) |
| [79](79-Technology-Intelligence.md) Technology Intelligence | Two loops (flow) |
| [80](80-Architecture-Optimization.md) Architecture Optimization | The loop (flow) |
| [81](81-Autonomous-Testing.md) Autonomous Testing | One verdict (sequence) |
| [82](82-Model-Evolution.md) Model Evolution | The design as a whole (states) |
| [83](83-Self-Healing.md) Self-Healing | The decision (flow) |
| [84](84-Autonomous-SDLC.md) Autonomous SDLC | One change (flow) |
| [85](85-Independent-Challenge.md) Independent Challenge and Governance | The design as a whole (sequence) |
| [86](86-Autonomy-Authorization.md) Autonomy and Authorization | The life of a request (states) |
| [87](87-Cloud-Infrastructure.md) Cloud Infrastructure | Version A (flow) |
| [88](88-Network-Architecture.md) Network Architecture | The flows of Version A (flow) |
| [89](89-Security-Architecture.md) Security Architecture | The rule of two (flow) |
| [90](90-Compliance-Governance.md) Compliance and Governance | How a finding opens an activity (flow) |
| [91](91-Observability-SRE.md) Observability and Site Reliability | Three outlets (flow) |
| [92](92-Disaster-Recovery.md) Disaster Recovery | Three copies and two keys (flow) |
| [93](93-FinOps.md) FinOps and Economic Management | The cost ledger (flow); Three kinds of money (flow) |
| [94](94-Development-Efficiency.md) Development Efficiency | The path of one change (flow) |
| [95](95-Mobile-Command-Center.md) Mobile Command Center | Five screens, twenty-two dashboards (flow) |
| [96](96-Improvement-Scheduler.md) Improvement Scheduler | One table, one loop (flow) |
| [97](97-Failure-Scenarios.md) Failure Scenarios | The response path (flow); Twelve months without revenue (flow) |
| [98](98-Performance-Metrics.md) Performance Metrics | The design as a whole (flow) |
| [99](99-Architecture-Scorecard.md) Architecture Scorecard | The two scales (flow) |
| [100](100-Technology-Selection.md) Technology Selection | The selection rule (flow) |
| [101](101-Architecture-Decisions.md) Architecture Decisions | How a review decision becomes binding (flow) |
| [102](102-Service-Catalog.md) Service Catalog | The planes (flow) |
| [103](103-API-Contracts.md) API Contracts | One request (sequence) |
| [104](104-Event-Schemas.md) Event Schemas | From a state change to a consumer (sequence) |
| [105](105-Database-Design.md) Database Design | Schemas and owners (flow) |
| [106](106-Repository-Structure.md) Repository Structure | The rule (flow); Where new work goes (flow) |
| [107](107-Implementation-Roadmap.md) Implementation Roadmap | The phases (flow); One developer using Claude Code cloud agents (flow) |
| [108](108-Prioritized-Backlog.md) Prioritized Backlog | The four levels and the rules (states) |
| [109](109-Testing-Strategy.md) Testing Strategy | Four classes of suite (flow) |
| [110](110-Production-Readiness.md) Production Readiness | How a gate is passed (flow) |
| [111](111-Requirements-Traceability.md) Requirements Traceability | The trail, link by link (flow) |
| [112](112-Research-References.md) Research References | How a fact enters this table (flow) |
| [115](115-Executive-Recommendations.md) Executive Recommendations | Twelve recommendations, in order (flow) |
| [116](116-Master-Blueprint.md) Master Blueprint | The platform on one page (flow) |

124 diagrams in 115 documents.
<!-- diagrams:end -->

## 6. Controls and authorization

Changing a diagram is `L3`, like any text. A drawing gives no permission: if a
diagram shows an arrow that [86](86-Autonomy-Authorization.md) or the network
rules of [88](88-Network-Architecture.md) do not allow, the drawing is wrong.
Diagrams name no host, account, person or project.

## 7. Cost and value

Text diagrams cost nothing to host and are compared line by line in a review.
**Value hypothesis:** the drawings with missing arrows are worth the most,
because each becomes a test. **Stop condition:** a diagram that no longer matches
its text is deleted, not repaired, when nobody can say who reads it.

## 8. Validation

- `bp4.py check --only mermaid diagrams`: structure of every diagram; the index
  equals the diagrams.
- On 2026-12-30 every diagram of the set was parsed and drawn by the public
  Mermaid library, version 13.0.0, in a browser without a network [V]. The first
  run refused one of 122: the event diagram of [104](104-Event-Schemas.md), cut in
  half by a semicolon. The lint now refuses that, shown by letting it read the
  broken version first.
- Not checked: how the code host's own version of the library draws them [U].

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| A drawing outlives the design | A reader builds the old one | One owner for each drawing, under the text it belongs to |
| An arrow is added for looks | A path nobody approved | Section 6; the absence tests of [43](43-Financial-Execution.md) and [88](88-Network-Architecture.md) |

No question is open here. Those that affect a drawing are in
[113](113-Open-Questions.md).
