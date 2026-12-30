# 41. Capital management

> [Blueprint v4](README.md). Built today: paper capital only. Authority: owner sets pools; nothing moves money.

## Pools

Money is labelled before it is spent. A pool is a line in the books. A separate bank account is needed only for the first and the taxes.

| Pool | Purpose | May pay for | Never for |
|---|---|---|---|
| Protected reserves | Household and platform survival | Emergencies | Deals, trades |
| Operating capital | Monthly bills | [93](93-FinOps.md) | Assets |
| Long-term investment capital | Index funds, bills | Holdings | Running costs |
| Short-term investment capital | Strategies, if Door 3 opens | The bankroll | Losses beyond it |
| Business acquisition capital | Equity and deal costs | Lawyers, equity | Operating losses |
| Portfolio development capital | Improving owned companies | Approved initiatives | Other companies |
| Research capital | Studies, data | Trials | Subscriptions |
| Experimental capital | Small product tests | Tests under the limit | Anything renewing |

**No percentages are given, on purpose.** They depend on the owner's income, dependants, debts and nerves, none of which this review knows. The brief also forbids arbitrary allocations. What can be fixed is the order.

## Filling order

```mermaid
flowchart LR
  I[Money in] --> T[Taxes set aside]
  T --> R{Reserve full?}
  R -->|no| RR[Protected reserves]
  R -->|yes| O[Operating capital:<br/>12 months of bills]
  O --> D{Guaranteed debt?}
  D -->|yes| P[Pay down]
  D -->|no| A[Other pools by<br/>document 72]
```

The reserve target is the owner's number in months of household spending, written before any offer. For a buyer who will guarantee a loan the model asks for the household to survive twelve months with **no** income from the company.

## Moving between pools

Only the owner, in writing, with a one-day wait for anything leaving the reserve. A loss in one pool is not refilled from another automatically. That rule turns a bad idea into a small loss instead of a slow large one.

## Deal costs

A search costs money even when nothing is bought: records checks, lawyer hours, an earnings review, travel. In the plan each dead deal at the letter stage may cost $5,000 to $30,000 (estimate from [document 112](112-Research-References.md) S6 and counsel time). The acquisition pool holds enough for three dead deals before the first letter is signed.

## Reconciliation

Pool totals must equal bank and broker balances each month to the cent. Differences are open items with a date ([44](44-Financial-Accounting.md)).
