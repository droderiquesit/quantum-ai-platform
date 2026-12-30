# 16. Data procurement

> [Blueprint v4](README.md). Built today: licence gate exists; no buying. Authority: every payment is the owner's.

## Free first, trial second, paid last

| Step | Rule |
|---|---|
| Need stated | A decision, a date and the value from [document 22](22-Value-of-Information.md) |
| Free tried | Two weeks with the best free source, difference measured |
| Trial | Only if it ends by itself without charging |
| Buy monthly | Never yearly in the first year |
| Review | 60 days: did it change a decision? |
| Cancel | Reminder two weeks before renewal; default is to cancel |

## What a contract is checked for

May we store it, for how long? Use it in models? Show derived results to paying customers? Keep it after cancelling? Is there an audit clause? A price increase clause? **Most market data licences forbid resale, even of derived tables.** That one line has ended many data products.

## Budget

At $250 a month the plan allows $20 for data and at $1,000, $120 ([document 93](93-FinOps.md)). Spending above plan needs a named decision.

| Class | Typical price | View |
|---|---|---|
| Official statistics, filings, SBA files | Free | Use |
| End-of-day market prices | Tens of dollars a month | After the paper record needs it |
| Closed private deal databases | Hundreds to thousands a year | Ask a broker or librarian first |
| News and social feeds | Hundreds a month | No |
| Real-time full market data | Thousands a month | No |
| Records checks for one deal | Tens to hundreds of dollars | Yes, per deal |

Prices are ranges from general knowledge. A quote replaces them before any decision.

```mermaid
sequenceDiagram
  participant E as Engine
  participant D as Discovery
  participant O as Owner
  participant R as Account registry
  E->>D: need, value, date
  D->>D: free options tested
  D->>O: one page, price, terms, how it ends
  O->>R: owner signs up and pays
  R->>E: secret reference, expiry date
  E->>D: usage after 60 days
  D->>O: keep or cancel
```

## Failure

Subscriptions that outlive their use. The registry lists every one on the monthly cost page with the date of the last decision it served. An empty date is a cancel proposal.
