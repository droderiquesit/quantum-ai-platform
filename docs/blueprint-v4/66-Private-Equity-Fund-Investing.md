# 66. Private equity fund investing

> [Blueprint v4](README.md). Built today: fund-commitment types exist in `qip-financial` for research; no fund evaluation tool. Authority: analysis; the owner checks eligibility and commits.

## Default answer

Not now. Three reasons:

1. **Eligibility.** Most private funds accept only investors above legal wealth or income thresholds. The thresholds are under review (S17), so they are looked up at the time.
2. **Return after fees.** Studies by Phalippou put private equity as a whole at about the return of large public indices, with a public market equivalent close to 1.0. Industry sources report better figures for selected periods and managers (S16). The average buyer should expect no premium for ten years of illiquidity.
3. **Fit.** The platform's edge, if any, is checking one small company closely. It has none in picking funds.

The tool is still worth a small build, because the same arithmetic judges any offer the owner receives.

## Types

Buyout funds, growth equity, venture capital, private credit, infrastructure funds, real estate funds, secondary funds, funds of funds, co-investments, continuation vehicles and special situations. Secondary funds shorten the wait. Funds of funds add a second layer of fees. A continuation vehicle means the manager sells to itself, so the price needs outside proof.

## What is checked

| Area | Questions |
|---|---|
| Fund management team, key person risk, governance | Who made the past gains, and are they still there? |
| Investment strategy, sector specialization, geographic focus, portfolio concentration | What is it doing differently now that the fund is larger? |
| Historical performance, track record, vintage year, fund size | Net figures, all funds, including the ones left off the slide |
| Management fees, carried interest, distribution waterfalls | Total cost in dollars over the fund's life |
| Capital commitments, capital call schedules, fund duration, liquidity constraints | What if every call arrives in one bad year? |
| Valuation methodology | Who sets the interim values? |

## Measures

| Measure | Meaning | Warning |
|---|---|---|
| IRR | Time-weighted by cash flows | Easily raised by early exits or borrowing against commitments |
| MOIC, TVPI | Total value over money paid in | Ignores time; part of it is unrealised |
| DPI | Cash returned over cash paid in | The one that cannot be flattered |
| RVPI, NAV | Value still inside | An opinion |
| Public market equivalent | Same cash flows in an index | The honest comparison |

Net versus gross performance is always shown side by side. Unfunded commitments, capital call exposure, distribution forecasts and J-curve behavior are projected per fund.

## Liquidity across funds

Commitments are promises to pay on short notice. The rule: unfunded commitments never exceed liquid assets outside the protected reserve after a 40% market fall. The model stacks funds and vintage years and finds the worst 12 months.

```mermaid
flowchart LR
  C[Commitments by vintage] --> S[Worst-year calls]
  L[Liquid assets after a 40% fall] --> T{Calls covered?}
  S --> T
  T -->|no| R[Reject new commitment]
  T -->|yes| V[Compare with index,<br/>direct deal, public market]
```

## Direct, public or fund?

The [capital allocation engine](72-Enterprise-Capital-Allocation.md) compares all three on the same measure. Verify eligibility, suitability and relevant restrictions before any proposed commitment.
