# 24. Data governance

> [Blueprint v4](README.md). Built today: licence gate, secret scan, retention bounds. Authority: rules set by the owner.

## Classes

| Class | Examples | Model vendors? | Kept | Copies |
|---|---|---|---|---|
| Public | Filings, statistics | Yes | While useful | Any |
| Licensed | Paid feeds | As the licence says | As the licence says | As allowed |
| Internal | Scores, notes | Yes, with training switched off | Forever | Two |
| Confidential | Seller files under agreement | **Only if the agreement allows** | Until the return or destroy date | Encrypted, one plus backup |
| Personal | Payroll lists, tax returns, guarantor data | No by default; removed or masked first | Shortest legal time | Encrypted, access logged |
| Secret | Keys | Never | Until rotated | Store only |

Every file gets a class on arrival. An unclassified file is treated as Confidential.

## The confidentiality flag

Each deal has one flag with three values: `vendor allowed`, `vendor barred`, `not read yet`. The default is the last, and it blocks. If barred, figures are read by fixed parsers and by the owner, or by a model running on our own host, slower and worse. Sellers are often willing to add one sentence to the agreement if asked at the start.

```mermaid
flowchart LR
  F[File arrives] --> C[Class and deal]
  C --> A{Agreement read<br/>by the owner?}
  A -->|no| B[Blocked]
  A -->|bars vendors| L[Local tools only]
  A -->|allows| M[Mask personal data]
  M --> G[Model gateway]
  C --> R[Return-or-destroy date<br/>in the calendar]
```

## Personal information

Purpose first: diligence needs the wage of a role, seldom a name. Names in payroll files are replaced by role codes before storage. Owners of target companies are people too: only facts published for business use are kept, with a source. Requests to delete are answered by a person within the legal period. Which privacy laws apply depends on state and size and is a question for counsel ([90](90-Compliance-Governance.md)).

## Quality ownership

Each source has one owner, one contract and one freshness limit. In Version A the owner is always the same person, so the list must stay short.

## Deletion against an unchangeable log

The event log cannot be edited. So personal and confidential content never enters it. The log holds a hash and a reference; the content sits in a separate store and can be destroyed. After destruction the log still proves that something existed and when it was destroyed. This rule must be settled before the first seller file arrives, since it cannot be repaired later.

## Audit

Once a quarter: 20 random files, checked for class, agreement, expiry and who opened them. Findings go to the owner's page.
