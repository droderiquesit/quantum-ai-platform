# 44. Financial accounting

> [Blueprint v4](README.md). Built today: double entry per currency in `qip-ledgerd`; no legal entity, no chart of accounts, no close. Authority: code posts; a person closes.

## One ledger

Four ledger-like types exist in the tree. One becomes the record and the others become views of it.

| Requirement | State | Change |
|---|---|---|
| Double-entry accounting, decimal money, append-only | Built | Keep |
| Entity on every posting | Missing | Mandatory field; first change |
| Chart of accounts | Missing | 40 accounts, small-company standard |
| Pools ([41](41-Capital-Management.md)) | Missing | A tag on cash accounts |
| Period close | Missing | A month is locked by a person; later fixes are new postings |
| Reconciliation to bank | Venue only | Import statement file, match, list the rest |
| Intercompany | Missing | Pairs, both or neither |
| Consolidation | Missing | From the second entity |
| Real against paper | Same type | Separate books that cannot be added |

```mermaid
flowchart LR
  S[Bank file, invoices,<br/>model bills, receipts] --> J[Journal, balanced<br/>or refused]
  J --> L[(Ledger by entity)]
  L --> TB[Trial balance]
  TB --> CL{Bank agrees?}
  CL -->|yes| LOCK[Month locked by a person]
  CL -->|no| OI[Open items]
  LOCK --> R[Statements, tax folder]
```

## Do not build an accounting product

An owned company keeps its normal accounting software, and the accountant works there. The platform's ledger records the platform itself, the holding and the deals, and reads the companies' exports. Payroll, sales tax and filings stay with products and professionals made for them.

## What a small company needs each month

Profit and loss, balance sheet, cash flow, receivables by age, payables by age, cover ratio, tax set aside. Within 15 days at first, ten later.

## Postings proposed by a model

A model may suggest the account for a bank line. The rule table decides for known payees, and unknown ones wait for a person. Amounts are never read from a model: they come from the bank file.

## Taxes

A share of each receipt is set aside the same day (v14.0 §50). The share comes from the tax adviser. Interest, purchase price allocation, state filings and estimated payments are a calendar here and work for them there. This document gives no tax advice.

## Independent check

An outside accountant reviews the first three monthly closes and then one a year. If a lender or investor arrives, reviewed or audited statements will be required, and clean books from the first day are the cheapest preparation.

## Failure

A posting that does not balance is refused, not rounded. A month cannot be locked with open items over a set amount. Lost ledger: rebuilt from the event log, tested in the yearly restore.
