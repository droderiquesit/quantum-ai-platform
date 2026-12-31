# 34. Digital twins and simulation

> [Blueprint v4](README.md). Built today: market twin in `qip-twin`; a 337-line business twin called only by a test. Authority: advises.

## Plain meaning

A twin is a calculation that is corrected with real figures every month. Without the correction it is a spreadsheet with a grand name.

## Ten candidates

| Twin | Verdict | Form |
|---|---|---|
| 1. Global economies | Reject | Scenario table instead ([11](11-World-Models.md)) |
| 2. Financial markets | Keep as is | Existing simulator, for execution tests only |
| 3. Investment portfolios | Keep | Stress by history and by named shocks |
| 4. Businesses being evaluated for acquisition | **Build first** | Deal model with 36 months of cash |
| 5. Existing portfolio companies | Build after a purchase | The same model, fed by real books |
| 6. Acquisition financing structures | **Build first** | [Document 55](55-Acquisition-Financing.md) |
| 7. Potential mergers | Later | Two number 5 twins and the synergy register |
| 8. Commercial products | Later | Price, conversion, churn on one page |
| 9. The platform's own infrastructure | Reject | Restore drills and load tests tell more |
| 10. The platform's AI agent organization | Reject | Its real logs exist; replay them |

## What is simulated for a company

| Event | How |
|---|---|
| Economic downturns, revenue growth, customer losses | Revenue path by customer group; loss of a named customer |
| Interest rate changes, financing terms, debt repayments | Exact schedule, monthly |
| Operating expense changes, management changes | Cost lines; months without a manager |
| Technology transformations, business expansion, integration delays | Cost now, benefit late, 0, 6 and 12 months of delay |
| Acquisitions, mergers | Added as a second company |
| Software releases, infrastructure failures | Days without billing |

## Method, by question

| Method | Use |
|---|---|
| Sensitivity analysis | First and always: which input matters? |
| Probabilistic forecasting, Monte Carlo simulation | Months of cash with ranges on five inputs. Ranges are written down with their source |
| Discrete event simulation | Workshop or job scheduling in an owned company |
| System dynamics | Hiring, quality and churn loops, if a real case appears |
| Agent-based simulation | Not used. Too many free choices to be tested |

Inputs move together: in a downturn customers leave, prices fall and payment slows. Treating them as independent makes risk look small. The model applies one shared shock and, on top, separate ones.

```mermaid
flowchart LR
  A[Assumptions with ranges] --> S[1,000 paths, 36 months]
  S --> O[Chance cash runs out,<br/>month, cause]
  O --> D[Decision]
  B[Actual books each month] --> E[Error per line]
  E --> A
```

Output says: *cash runs out in N of 1,000 paths; the usual cause is X.* It never says "this will earn Y".

## Failure

The twin and the books differ by more than 15% for two months: the twin is wrong until explained, and its forecasts are hidden. Assumptions and uncertainty are listed on the first screen.
