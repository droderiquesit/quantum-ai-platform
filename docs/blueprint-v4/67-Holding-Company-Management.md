# 67. Holding company management

> [Blueprint v4](README.md). Built today: nothing. Authority: modelling only; legal and tax advisers decide.

## When a structure is worth its cost

With no company owned, none. With one, a single entity that owns the business. The brief's full set (parent holding company, operating subsidiaries, acquisition entities, special purpose vehicles, investment entities, technology entities, shared service organizations and intellectual property entities) fits a group of several companies. Each entity costs money every year in filings, returns, registered agents and bookkeeping, and each is one more thing to forget.

| Stage | Structure | Reason to move on |
|---|---|---|
| Research platform | Owner as an individual, or one company from first income (v14.0 §50.1) | First contract that needs it |
| First purchase | One acquisition entity owning the business | Lender usually requires it |
| Second purchase | Parent plus one subsidiary for each business | Liability separation |
| Three or more | Add a shared service company with written agreements | Shared staff exist |
| Later | Separate property or intellectual property entity | Adviser shows a benefit above its cost |

## What the model covers

| Topic | Modelled | Decided by |
|---|---|---|
| Ownership structure | Diagram with percentages, voting and economic | Counsel |
| Capital allocation | Which entity holds which pool ([document 41](41-Capital-Management.md)) | Owner |
| Liability separation | Which debts and guarantees reach which entity. A personal guarantee ignores the whole structure | Counsel |
| Governance | Who may approve what, per entity | Owner |
| Intercompany transactions | Matched pairs, both sides booked or neither | Accountant |
| Consolidated financial reporting | Eliminations by rule | Accountant |
| Distribution policies | Lender limits first, then taxes, then reserve | Owner |
| Tax implications, administrative expenses, regulatory obligations | Yearly cost line for each entity, filing calendar | Tax adviser |

## Data model rule

Entity is a mandatory field on every posting. A shared type without it is refused by the compiler, in the same way the platform already makes a live adapter class impossible to write. Elimination entries are generated and never typed by hand.

```mermaid
flowchart TB
  O[Owner] --> H[Parent]
  H --> A[Company A]
  H --> B[Company B]
  H --> S[Shared services]
  S -. written agreement .-> A
  S -. written agreement .-> B
  L[Lender to A] -. claim and guarantee .-> A
  L -. guarantee .-> O
```

The dotted line from the lender to the owner is the one to look at. It appears in every diagram the tool draws.

## Prohibitions

Entity structures are never used to conceal beneficial ownership, evade obligations or misrepresent financial exposure. Every diagram ends in named people. The tool refuses to render a structure with an unnamed owner.
