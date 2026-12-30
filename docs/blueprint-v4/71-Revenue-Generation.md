# 71. Revenue generation

> [Blueprint v4](README.md). Built today: partial: draft outbox only. Authority: nothing sells until Door 1 is accepted.

## Ranking

Expected first-year net cash is a judgement with wide ranges. No figure here is a forecast to plan rent around.

| Rank | Source | Capital at risk | First cash | Main doubt |
|---|---|---|---|---|
| 1 | Paid screening and diligence tool for small-company buyers | Weeks of work | 2 to 4 months | Reaching buyers |
| 2 | Forecasting contests (v14.0 §46.3) | Model costs | One season | Hundreds of entrants |
| 3 | Buying one sound company | Equity and a guarantee | From closing, 9 to 18 months away | Finding one |
| 4 | Diligence preparation as a service for accountants and brokers | Hours | 1 to 3 months | Uses the owner's time |
| 5 | Strategy honesty check | Weeks | 2 to 4 months | Small market |
| 6 | Treasury bills on idle cash | None | At once | Needs cash first |
| 7 | Trading with real money | The bankroll | Years to know | Evidence in v14.0 §48.1 |

Row 3 has by far the largest possible effect and is the only one that can end in ruin.

## Why row 1 comes first

It is the same software the owner needs for row 3. Every customer adds listings, verdicts and outcomes, provided they agree. It also builds a name among the brokers and lenders the owner will meet later. The conflict of interest must be handled openly: **the platform may not use a customer's confidential deal for its own bidding.** Customer deals sit under a separate entity key, and the terms say so.

## Rules

- One book, budget and kill rule for each line (v14.0 §47.3).
- Revenue counts when cash is received and the refund period has ended.
- Related-party payments between owned companies never count as revenue of the group.
- Diversification is measured by cause of failure. Three products sold through one marketplace are one source.

## Price tests

Start with a paid single report, then a monthly plan. A free trial attracts people who like free things. The first price is set by asking ten buyers what a bad purchase would have cost them.

```mermaid
flowchart LR
  OWN[Own need: screen deals] --> TOOL[Tool]
  TOOL --> SELF[Better purchase decisions]
  TOOL --> SALE[Paid reports]
  SALE --> CASH[Runs the platform]
  SALE --> NAME[Known to brokers and lenders]
  NAME --> SELF
```

## Twelve months with no revenue

[Document 93](93-FinOps.md) shows the arithmetic. At the $100 plan a year costs $660. At $250 it costs $2,424. The platform survives a year without income by staying on those two plans, and by having nothing that renews on its own.
