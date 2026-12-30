# 40. Portfolio management

> [Blueprint v4](README.md). Built today: paper positions and strategy allocation. Authority: paper; real holdings are read-only.

## Two portfolios

| Portfolio | Contents | Platform's role |
|---|---|---|
| Paper | Strategy positions | Runs it |
| Real | The owner's cash, funds, debts, home, companies | **Reads and reports** |

The second is missing today and is the more useful. An owner about to sign a guarantee needs one page: what is owned, what is owed, what can be reached in a week, and what a bad year does to it.

## The one-page view

| Block | Rows |
|---|---|
| Reachable in a week | Cash, Treasury bills, index funds after tax |
| Slow | Retirement accounts, home equity, private holdings |
| Owed | Mortgage, loans, **guarantees given** |
| Months covered | Household spending divided into reachable money |
| Concentration | Share of net worth tied to one cause of failure |

Entered by hand at first, updated monthly. No account linking in Version A: a password for a bank feed is a large risk for a small saving in typing.

```mermaid
flowchart LR
  H[Owner enters balances] --> N[Net worth and reach]
  C[Company twin results] --> N
  P[Paper portfolio] -. never added .-> N
  N --> S[Stress: market -40%,<br/>company fails, job lost]
  S --> A[Limits for documents 41, 55, 72]
```

## Construction rules for traded assets

1. Default holding is a broad index at low cost.
2. A strategy earns weight by evidence and loses it by rule.
3. No position above 5% outside index funds. Correlated positions count as one.
4. Rebalance when a weight is a fifth away from its target, or yearly.
5. Tax cost is counted before any sale.

The figures in rule 3 and 4 are defaults for the owner to change, not advice for a person's situation. Personal investment advice may need a licensed adviser ([90](90-Compliance-Governance.md)).

## Attribution

Result = market + known factors + the rest, less costs. Only the rest is skill, and for most periods its range includes zero. Existing attribution by strategy stays (ADR 0007).

## Failure

Balances not updated for 45 days: the page turns grey and financing memos are blocked.
