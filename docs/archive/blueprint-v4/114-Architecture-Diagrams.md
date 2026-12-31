# 114. Architecture diagrams

> [Blueprint v4](README.md). Built today: n/a. Authority: none.

## Index

Each diagram lives beside its text. This page finds it.

| Subject | Diagram in |
|---|---|
| **Whole** | [04](04-Enterprise-Architecture.md) enterprise, [05](05-Target-Architecture.md) Version A, [102](102-Service-Catalog.md) services, [116](116-Master-Blueprint.md) one page |
| **Capabilities** | [07](07-Intelligence-Architecture.md) intelligence, [08](08-Metacognition.md), [09](09-Causal-Intelligence.md), [11](11-World-Models.md), [13](13-Collective-Intelligence.md), [30](30-Advanced-AI.md), [34](34-Digital-Twins.md), [36](36-Quantum-Architecture.md), [83](83-Self-Healing.md) |
| **Integrations** | [18](18-Email-Management.md) mail, [20](20-Secrets-Management.md) secret broker, [21](21-Custom-Data-Feeds.md) feeds, [31](31-Model-Routing.md) models, [62](62-Portfolio-Company-Operations.md) companies, [88](88-Network-Architecture.md) network |
| **Data flow** | [23](23-Data-Architecture.md) layers, [24](24-Data-Governance.md) confidentiality, [25](25-Knowledge-Graph.md) claims, [44](44-Financial-Accounting.md) books, [104](104-Event-Schemas.md) events, [105](105-Database-Design.md) entities |
| **Decision lifecycle** | [29](29-Decision-Intelligence.md) decision, [46](46-Business-Acquisition-Engine.md) deal, [37](37-Strategy-Factory.md) strategy, [82](82-Model-Evolution.md) model, [17](17-Account-Management.md) account, [15](15-Data-Discovery.md) source, [75](75-Autonomous-Evolution.md) class of change, [101](101-Architecture-Decisions.md) record |
| **Authorization boundaries** | [19](19-Identity-Architecture.md) sign-in and approval, [86](86-Autonomy-Authorization.md) levels, [89](89-Security-Architecture.md) trust zones |
| **Financial controls** | [41](41-Capital-Management.md) pools, [42](42-Financial-Risk.md) limits, [43](43-Financial-Execution.md) payments, [55](55-Acquisition-Financing.md) structures, [72](72-Enterprise-Capital-Allocation.md) allocation |
| **Deals** | [45](45-Private-Equity-Architecture.md), [47](47-Deal-Origination.md), [48](48-Business-Discovery.md), [50](50-Financial-Due-Diligence.md), [56](56-Lender-Discovery.md), [57](57-Investor-Discovery.md), [58](58-Transaction-Structuring.md), [60](60-Business-Transformation.md), [61](61-Post-Acquisition-Planning.md), [64](64-Mergers-and-Acquisitions.md) to [70](70-Business-Creation.md) |
| **Operations** | [77](77-Autonomous-Bug-Repair.md) repair, [84](84-Autonomous-SDLC.md) life cycle, [91](91-Observability-SRE.md) watching, [92](92-Disaster-Recovery.md) restore, [96](96-Improvement-Scheduler.md) jobs, [97](97-Failure-Scenarios.md) failures |

## From listing to purchase, in one picture

```mermaid
sequenceDiagram
  autonumber
  participant M as Mailbox
  participant I as Intake
  participant D as Deal desk
  participant C as Challenger
  participant O as Owner
  participant P as Professionals, lender, seller
  M->>I: listing alert
  I->>D: listing claims, seller-reported
  D->>D: seven rules, value, structures
  D-->>O: card with verdict and reasons
  O->>P: call, confidentiality agreement
  P-->>O: files
  O->>I: upload, class, vendor flag
  I->>D: figures read twice, with places
  D->>D: reconcile with bank and tax records
  D->>C: evidence without conclusion
  C-->>O: objections
  O->>O: walk-away price locked
  O->>P: letter, diligence, loan application
  P-->>O: reports, terms
  D->>O: rerun with real terms, five rules
  O->>P: signs, or walks away
```

## Trust zones

```mermaid
flowchart LR
  subgraph Z0[Zone 0: outside]
    WEBP[Pages, mail, files]
  end
  subgraph Z1[Zone 1: readers]
    RD[No tools, no secrets]
  end
  subgraph Z2[Zone 2: calculation]
    CLM[(Claims)] --> CALC[Desk, books, risk]
  end
  subgraph Z3[Zone 3: authority]
    APR[Approvals, limits, stop]
  end
  WEBP --> RD --> CLM
  CALC --> APR
  APR --> OWN((Owner acts outside))
```

Arrows point one way. Nothing from zone 0 reaches zone 3 except as a labelled claim that a person reads.

## Conventions

Rounded double circles are people. Cylinders are stores. Dotted lines are vetoes or absent links. All sources are Mermaid text, so that a change shows in review.
