# 11. World models

> [Blueprint v4](README.md). Built today: in-process market world model. Authority: supplies assumptions.

## Small on purpose

A world model here is one table of assumptions that every calculation uses. Without it, one document assumes prime at 7.25% and another 6%, and two correct calculations contradict each other.

| Block | Holds | Source | Refresh |
|---|---|---|---|
| Money | Prime rate, Treasury yields, lender spreads | Federal Reserve H.15 | Weekly |
| Prices of companies | Multiples by size and trade | Broker reports, closed deals | Quarterly |
| Demand | Building permits, employment, spending by region | Official statistics | Monthly |
| Rules | Loan rules, thresholds, tax rates | Official text | On change, at most 90 days |
| Costs | Model, hosting, insurance prices | Price pages | Monthly |

Each row is a [claim](25-Knowledge-Graph.md) with a date. A calculation stores the version of the table it used.

## Scenarios

| Name | Rates | Revenue | Costs | Used for |
|---|---|---|---|---|
| Base | Today's | Verified level, no growth | Today's | Price |
| Mild | +2 points | -10% | +3% | Cover test |
| Severe | +3 points | -20% | +8% | Reserve test |
| Specific | Today's | Largest customer leaves | Today's | Concentration |

Scenarios are not forecasts and carry no probability. Attaching a made-up probability to "severe" only hides that nobody knows it.

```mermaid
flowchart TB
  S[Sources] --> T[(Assumption table,<br/>versioned)]
  T --> DM[Deal model]
  T --> ST[Strategy research]
  T --> CA[Capital allocation]
  T --> FO[FinOps]
  DM & ST & CA & FO --> LOG[(Which version was used)]
```

## Learned world models

Neural world models are an active field for games and robots. No evidence found in this review shows them beating simple methods for small-company cash flow or low-frequency investing. Status: watch ([79](79-Technology-Intelligence.md)).

## Failure

If a refresh fails, the old value stays with its age shown, and passes its limit into a block. If two sources disagree by more than a set margin, both are shown and the more cautious is used until a person decides.
