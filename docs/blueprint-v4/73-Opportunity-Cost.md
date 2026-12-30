# 73. Opportunity cost and doing nothing

> [Blueprint v4](README.md). Built today: a stand-aside option exists in trade reasoning. Authority: analysis.

## Three scarce things

| Resource | Hurdle | Who runs out first |
|---|---|---|
| Money | Treasury bill yield, 4.46% on 2026-12-29 by v14.0 §44.2 | Everyone, early |
| Owner's hours | What the owner could earn elsewhere, stated once a year | This platform, always |
| Borrowing capacity | The best deal that capacity could finance | Buyers after their first purchase |

The brief discusses the first at length and the second hardly at all. For one person using a phone, **the owner's attention is the binding constraint in every phase of the plan.** So every proposal states hours, and hours are priced.

## Recording what was not done

Each rejected option above a small size keeps a shadow record: the date, the price, the reason, and a later check of what happened where public facts allow it.

| Record | Checked | Teaches |
|---|---|---|
| Rejected company | At 12 and 24 months: still open, sold, price | Are the knock-out rules too tight? |
| Rejected strategy | Shadow result | Is the evidence bar right? |
| Data source not bought | Forecast error in that area | Was it worth it? |
| Feature not built | Requests since | Does anyone miss it? |

A year of these answers a question most investors never can: *do we lose more by acting or by waiting?*

```mermaid
flowchart LR
  P[All options] --> D{Beats bills after<br/>bad case and hours?}
  D -->|yes| A[To the owner]
  D -->|no| N[No action, with the<br/>event that would change it]
  A -->|refused| S[(Shadow record)]
  N --> S
  S -->|12 and 24 months| R[Were the rules right?]
```

## Avoiding regret-driven errors

A missed winner is not proof of a bad rule. The review counts all rejected options, not the memorable ones. A rule changes only if the whole rejected group would have beaten the hurdle after costs.

## When no action is optimal

The platform recommends no action when any of these is true:

- No option beats bills after the bad-case deduction.
- The two best options differ by less than the uncertainty in either.
- The deciding fact arrives within 30 days, and waiting costs less than being wrong.
- The owner's hours are already committed.
- Inputs are stale, or the risk rules are not reporting.

The recommendation comes with the event that would change it. "Nothing until the January tax transcript arrives" can be acted on. "Hold" cannot.
