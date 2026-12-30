# 9. Causal intelligence

> [Blueprint v4](README.md). Built today: two separate engines exist and are not connected. Authority: advises.

## What it is for

Two decisions need it: *did this improvement work?* and *will this company's profit continue after the seller leaves?* A correlation answers neither.

## Ladder of evidence

| Rung | Method | Use |
|---|---|---|
| 1 | Written story of why, with what would disprove it | Every claim of cause |
| 2 | Before and after with a comparison group | Company changes |
| 3 | Held-back group, chosen at random | Prices, emails, product changes |
| 4 | Natural experiment | Rare; valuable when found |
| 5 | Repeated by someone else | Large commitments |

Trading research in the tree uses Granger tests, which show that one series comes before another. **They do not show cause**, and reports must not say otherwise.

## Causal graph for a small company purchase

```mermaid
flowchart LR
  OWN[Seller's personal ties] --> RET[Customer retention]
  STAFF[Key technician] --> QUAL[Service quality] --> RET
  RET --> REV[Revenue]
  PRICE[Prices] --> REV
  PRICE --> RET
  REV --> CASH[Cash flow]
  SALE[The sale itself] -->|removes| OWN
  SALE -->|unsettles| STAFF
```

The graph shows at once what the accounts do not: the purchase itself removes a cause of revenue. Diligence must therefore measure how many customers know only the seller.

## Consolidation

`qip-world` holds the Granger edges. `qip-agency` holds a structural model with back-door adjustment. Keep the second as the only place where the word cause may be used, and rename the first to lead and lag. One small library, no new dependency. DoWhy and EconML stay offline research tools for checking it.

## Limits

A company with 40 customers gives small samples. Most effects under about 20% cannot be seen in one quarter. The honest output is then "cannot tell yet", with the number of weeks needed.

## Failure and check

The failure is a confident story. Every causal claim in a memo names the strongest other explanation, and the [challenger](85-Independent-Challenge.md) must try to defend that one.
