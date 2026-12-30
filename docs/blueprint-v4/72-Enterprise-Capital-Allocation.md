# 72. Enterprise capital allocation

> [Blueprint v4](README.md). Built today: strategy and regional cell allocator only, in `qip-capital`. Authority: proposes; owner approves.

## One table for all uses

| Use | Measured by | Usual result for a small, new platform |
|---|---|---|
| Debt reduction | Interest saved, certain | Wins while guaranteed debt costs 10% |
| Cash preservation | Treasury bill yield | The hurdle, and often the answer |
| Software product development | Net cash per hour and dollar | High if someone has asked to buy |
| Business acquisitions | Cash after debt over equity, after stress | High and rare |
| Portfolio company expansion | Same, on the added dollar | High once a company is owned |
| Public market investments | Excess over a broad index after tax | Index holding first |
| Technology modernization, computing resources, data acquisition | Cost removed or decision improved ([document 22](22-Value-of-Information.md)) | Small amounts |
| Private equity funds, venture opportunities | Net, against an index | Low for us |
| Real estate, alternative investments | Same tests as a company | Only with a business attached |

## Score

For every proposal: expected return, downside exposure, liquidity, probability of success, time to value, capital requirements, concentration, economic correlation, required management effort, opportunity cost, reversibility and strategic benefit.

```
value = expected yearly net cash gain
      - 0.5 x loss in the bad case (1 in 10)
      - owner hours x the owner's hourly figure
      - cost of being locked in
```

It is compared with Treasury bills on the same money. The one-half weight is a starting judgement. Strategic benefit is written in words and gets **no number**, because that is where weak proposals hide.

## Hard limits before any score

1. Protected reserve is full.
2. Loss in the bad case fits inside the loss number the owner wrote.
3. No single cause of failure can take more than 40% of net worth outside the reserve. A purchased company will break this for any normal person. Then the owner accepts the concentration in writing, once, for that deal, with the figure shown.
4. The pool the money comes from allows the use ([document 41](41-Capital-Management.md)).

## No action

"Do nothing" is a row in every comparison, already scored. Most weeks it should win. The weekly letter says so without apology, and the share of weeks with no new commitment is tracked so that a sudden drop is noticed.

```mermaid
flowchart TB
  P[Proposals from all engines] --> L{Hard limits}
  L -->|fail| X[Refused with the limit named]
  L -->|pass| S[Score against bills]
  S --> C[Challenger's objections]
  C --> R[Ranked list with do nothing in it]
  R --> O{Owner}
  O --> B[(Books)]
```

## Reuse

The current allocator in `qip-capital` divides paper capital between trading strategies and regional cells. It stays for that. The enterprise version is new and small, and takes a proposal type that has no trading fields. Forcing companies into a strategy allocator would produce numbers that look exact and mean nothing.
