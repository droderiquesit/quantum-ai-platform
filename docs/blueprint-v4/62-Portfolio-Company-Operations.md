# 62. Portfolio company operations

> [Blueprint v4](README.md). Built today: nothing; multi-entity books do not exist in the tree. Authority: read-only links first; every payment stays with people.

## What "operating system" should mean

Not a new ERP. Each company keeps its own accounting, payroll and customer systems. The platform reads them, compares, warns and drafts. Replacing working systems in an acquired company is an integration risk with little return.

## Separation

Every acquired business has a separate legal-entity key on every record, and with it separate identity boundaries, separate financial records, separate data access controls, separate operating budgets, separate financial reporting, separate risk policies, separate compliance requirements and independent operational dashboards.

```mermaid
flowchart TB
  subgraph A[Company A]
    A1[Own accounting, payroll, CRM]
  end
  subgraph B[Company B]
    B1[Own accounting, payroll, CRM]
  end
  A1 -->|read-only, entity A key| RD[Reader]
  B1 -->|read-only, entity B key| RD
  RD --> LED[(Entity-keyed ledger view)]
  LED --> REP[Reports per company]
  LED --> CON[Consolidated view,<br/>owner only]
  SS[Shared services] -->|signed agreement,<br/>logged calls| A
  SS --> B
```

No query runs without an entity key. Reading across companies is a separate, logged right that only the owner and the consolidation job hold. If one company is sold, its data leaves cleanly.

**Gap found in the audit:** the existing ledger has no legal-entity dimension and no period close ([document 44](44-Financial-Accounting.md)). That is the first thing to build here.

## What to automate, centralise or leave

| Area | Automate | Centralise | Keep with qualified people |
|---|---|---|---|
| Executive reporting, business intelligence, forecasting | Yes | Yes | Interpretation |
| Accounting, budgeting, financial planning | Matching, reminders, variance notes | Shared bookkeeper from the second company | Close, tax, estimates |
| Treasury | Cash forecast | View only | All transfers |
| Sales operations, CRM, marketing analytics | Quoting drafts, follow-up lists | Methods, not customers | Pricing, key accounts |
| Customer service | Drafted replies, routing | After quality is proven | Complaints, refunds above a limit |
| Product management, project management | Status collection | No | Decisions |
| Human resources administration | Expiry dates, onboarding lists | Payroll provider | Hiring, dismissal, pay |
| Procurement, vendor management, inventory management | Reorder proposals | Joint buying | New suppliers |
| IT operations, software development | Patching, monitoring | Yes, first candidate | Access rights |
| Compliance | Calendar, evidence collection | Yes | Regulatory submissions |

Material employment decisions, contracts, payroll changes, financial transfers and regulatory submissions require appropriate human authorization, by name, each time.

## Integrations

Evaluated in this order and only when a company uses them: accounting systems, banking systems (read-only feeds), payroll systems, CRM platforms, service management platforms, e-commerce systems, collaboration platforms, ERP platforms, cloud providers, data warehouses. One connector per kind, for the product the first company already has.

## Watch the shared-service trap

A shared team that saves money for three companies also fails all three at once, and it blurs liability between entities. Shared services are charged at a written rate under a written agreement, reviewed by counsel ([document 67](67-Holding-Company-Management.md)).
