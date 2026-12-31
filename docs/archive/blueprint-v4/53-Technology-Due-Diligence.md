# 53. Technology due diligence

> [Blueprint v4](README.md). Built today: nothing for targets; the repository's own scanners are reusable. Authority: read-only access with written permission.

## Two very different cases

For a plumbing company, technology diligence is an afternoon: who owns the domain, the phone number, the accounting file and the customer list. For a software company it is the main event. The checklist scales with how much of the price is code.

## Checks

| Area | Evidence | Deal effect |
|---|---|---|
| Intellectual property ownership | Signed assignments from every contributor and contractor; commit authors against that list | A gap is a closing condition |
| Software licensing | Dependency scan with licence of each package | Copyleft code inside a sold product changes the price or the plan |
| Software architecture | Can one engineer build, test and deploy it from the repository in a day? | If not, add the time to integration |
| Technical debt | Change history: which files change most and break most | A cost line, not an adjective |
| Infrastructure, cloud expenses | Bills for 12 months against revenue | Growth with falling margin |
| Data quality | Sample of customer records against invoices | Feeds document 50 |
| Existing integrations | Contracts and API terms: do they allow a change of owner? | Consent list |
| Operational resilience | A backup restored in front of us | No restore means no backup |
| Security governance | Access list, former staff still active, incident history, multi-factor use | A past breach not disclosed is a deal breaker |
| Technology modernization requirements | Unsupported versions, vendor end dates | Capital spending |

## What the platform reuses

This repository already has a dependency allow-list check, a secret scanner, a static-analysis gate and a software bill of materials step in its own pipeline ([document 102](102-Service-Catalog.md)). Pointing them at a target's code is a small job. It needs written permission, a sandbox with no network, and deletion on the date the agreement sets.

```mermaid
flowchart LR
  P[Written permission] --> S[Isolated copy,<br/>no network]
  S --> L[Licence and dependency scan]
  S --> X[Secret and vulnerability scan]
  S --> H[Change-history analysis]
  L & X & H --> C[Cited claims]
  C --> R[Report, cost lines]
  R --> D[Delete copy on the agreed date]
```

The target's code is untrusted. It is never run outside the sandbox, and its comments and documents are data for the reader, never instructions.

## Two questions the brief does not ask

1. **Was the code written by an AI tool, and under which terms?** Ownership and warranty of generated code should be covered in the purchase agreement.
2. **Could we rebuild it?** If a small team with coding agents can reproduce the product in three months, its price should rest on customers and contracts, and little on code. The replacement-cost method in [document 49](49-Business-Valuation.md) uses that estimate.

## Output

Each finding carries a dollar figure or the word "blocker". A finding with neither is removed from the report.
