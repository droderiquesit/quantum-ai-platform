# 38. Backtesting

> [Blueprint v4](README.md). Built today: event-driven backtester, bitemporal guard, deflated Sharpe ratio. Authority: research.

## What a backtest can show

It can show that an idea **fails**. It cannot show that an idea works. All reports are worded that way.

## Required report

| Line | Rule |
|---|---|
| Data version, period, universe | Universe as it was then, including firms that later vanished |
| Knowable time | Every input published before the trade |
| Fills | Next available price, worse than quoted by a measured amount |
| Costs | All in [document 37](37-Strategy-Factory.md), then doubled in a second run |
| Benchmark | Broad index with the same market exposure, after tax if taxable |
| Trials | Total count for this idea and its relatives |
| Periods | At least three separate regimes, shown one by one |
| Capacity | Size at which costs eat half the edge |
| Range | From resampling blocks of time, not single days |

## Two programs

The in-tree backtester is checked once against an independent one, such as LEAN or a short separate script, on three simple strategies with known answers. Agreement within one basis point a trade is required. Errors in a backtester are systematic, so testing it against itself proves little.

```mermaid
flowchart LR
  I[Idea, registered] --> W[Walk-forward windows]
  W --> C{Beats benchmark<br/>after doubled costs?}
  C -->|no| N[(Negative)]
  C -->|yes| D[Deflated for trials]
  D --> H[Holdout, one look]
  H -->|fails| N
  H -->|passes| P[Paper on live data]
```

## Synthetic data

Useful for testing the program: plant a known effect and see whether it is found; plant none and see whether something is "found". Useless for judging a strategy. Today the default feed is synthetic, so **every performance figure in the system so far describes a random generator.** Screens should carry that label until a real feed is the default.

## Same discipline for deals

The deal screen also needs a test on the past: take 30 companies whose later history is known, such as SBA loans that failed and survived, hide the outcome, and see whether the rules separate them. This is weak evidence, since listings are missing for most, and it is better than none.

## Failure

Reuse of the holdout. The evaluation service counts looks and refuses the fourth ([33](33-Scientific-Discovery.md)).
