# 42. Financial risk engine

> [Blueprint v4](README.md). Built today: 24 limit kinds, six autonomy levels, kill switch, expected shortfall that can fire; trading only. Authority: can only stop or shrink.

## Three properties to keep

It is deterministic. It runs apart from what it judges. It can reduce and stop, never increase. **If the risk engine is silent, nothing new happens.**

```mermaid
flowchart TB
  P[Proposal: order, deal,<br/>spend, commitment] --> L{Limits, all of them}
  L -->|any breach| X[Refused, limit named]
  L -->|risk engine silent| X
  L -->|pass| OK[Goes on to approval]
  M[Monitors] -->|breach| STOP[Stop new exposure]
  STOP --> PH[Owner's phone]
  OW[Owner] -->|raise a limit:<br/>fresh passkey, 24 h wait| L
```

## Limits by area

| Area | Limits and measures | State |
|---|---|---|
| Trading | Position limits, portfolio exposure, concentration, correlation, liquidity, leverage, drawdown, market risk, tail risk, expected shortfall, stress testing, emergency shutdown | Built, paper |
| Counterparty exposure, credit risk | Cash at one bank under the insured amount; receivables by customer | Add |
| Acquisition risk, debt service risk | Five rejection rules ([55](55-Acquisition-Financing.md)) | Add first |
| Refinancing risk | No balloon payment inside five years | Add |
| Business integration risk | One integration at a time | Add |
| Customer concentration | Above 20% of revenue raises a warning; loss of the largest is always modelled | Add |
| Operational risk, technology risk | Restore drill in date, no critical alert open | Add |
| Model risk | Unscored model gives no weight to a decision | Add |
| Regulatory risk | Rule older than 90 days blocks | Add |

## Deal limits, first values

| Limit | Value | Trigger action |
|---|---|---|
| Cover on verified earnings | 1.50 | No letter |
| Cover trailing three months, owned company | Under 1.35 warn, under 1.20 act | Spending freeze, lender called |
| Cash runway of an owned company | 13 weeks warn, 8 weeks act | Plan stops ([61](61-Post-Acquisition-Planning.md)) |
| Personal guarantee | The owner's written number | No letter |
| Platform spending | Monthly cap | Work stops by class |

The values are judgements of this review. The owner may tighten at any time and loosen only with a day's wait.

## Reconciliations that must run

| Check | Frequency | On difference |
|---|---|---|
| Balance verification, broker reconciliation, order reconciliation | Daily, paper | Stop new orders |
| Financial ledger reconciliation | Daily totals, monthly to the bank | Stop payments proposals |
| Debt covenant monitoring | Monthly, owned company | Warn at 10% headroom |
| Capital call monitoring | If funds are held | Warn at 60 days of cover |
| Cash runway monitoring | Weekly | As above |
| Duplicate transaction prevention | Each request carries a unique key; repeats are refused | Log |
| Restricted financial credentials | Monthly review | Revoke |

Risk control failures must prevent new exposure. No AI agent may increase its own financial limits: the limits file is outside every agent's write scope, and changes need the owner's passkey. Live financial actions require independent authorization and appropriate controls, and today none exists.

## Stop switch

One button, on every page. It forces observation only, ends model runs and freezes proposals. Turning it on needs one tap. Turning it off needs a passkey and a typed reason. Tested monthly by using it.
