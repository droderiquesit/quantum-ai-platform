# 64. Mergers and combinations

> [Blueprint v4](README.md). Built today: nothing. Authority: analysis; owner and counsel decide.

## Base rate

A study of 40,000 deals over 40 years found that 70% to 75% failed by its measures of sales, margin, share price and write-offs. KPMG reported about 43% of deals unlocking meaningful synergies in a sample of public-company deals (S8). Large-company figures do not transfer exactly to small ones. They set the starting belief: **more likely to disappoint than not.**

## What is compared

For each potential combination: combined revenue, combined EBITDA, cash flow, financing capacity, integration expenses, management requirements, customer overlap, customer concentration, operational compatibility, technology compatibility, cultural compatibility, regulatory considerations, revenue synergies, cost synergies, integration risks and potential enterprise value.

## Synergy register

Double counting is prevented by construction:

- Each synergy names the exact ledger line it changes, the amount, the month and the person responsible.
- A line can be claimed once. Two entries for the same line are refused.
- The sum cannot exceed the line. Saving $90,000 on a $70,000 cost is refused.
- One-time cost is entered with every gain. A gain without a cost is refused.
- The haircuts in [document 60](60-Business-Transformation.md) apply.

## Four integration scenarios, always

| Scenario | Assumption |
|---|---|
| Stand-alone | No integration. The deal must already pass here |
| Planned | Haircut synergies, planned cost |
| Slow | Twelve months late, cost up 50% |
| Failed | No synergy, full cost, 10% of the target's customers and two key people gone |

A combination that is only attractive under "Planned" is rejected. Unsuccessful integration scenarios are printed first in the memo, before the good one.

```mermaid
flowchart LR
  T[Target] --> S[Stand-alone passes?]
  S -->|no| X[Reject]
  S -->|yes| R[Synergy register]
  R --> F[Four scenarios]
  F --> G{Failed case<br/>still solvent?}
  G -->|no| X
  G -->|yes| M[Memo]
```

## Sequence

One integration at a time. The second starts after the first company's books have closed on time for six months and cover is above 1.50. For a one-person team this limit binds long before capital does.

## Pipeline

Add-on candidates are kept as a list against each owned company, with the reason they fit and the event that would make them buyable: an owner's retirement, a lost contract, a lease ending. The list is reviewed quarterly.
