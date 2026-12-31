# 37. Strategy factory

> [Blueprint v4](README.md). Built today: built, wired, seven gate stages; synthetic prices by default. Authority: paper only; Door 3 closed.

## Position

The factory is the best-engineered part of the platform, and probably not the best use of the owner's next hundred hours. v14.0 §48.1 already says how long proof takes. This document keeps the factory, points it at real daily prices, and otherwise freezes it.

## Lifecycle, seventeen steps on seven gates

| Gate in the code | Steps from the brief | Exit rule |
|---|---|---|
| Candidate | 1 Opportunity discovery; 2 hypothesis development; 3 historical data validation; 4 feature engineering; 5 candidate strategy development; 6 historical simulation; 7 walk-forward validation | Registered, beats costs in most periods |
| Holdout | 8 Out-of-sample evaluation; 9 stress testing; 10 benchmark comparison; 11 independent review | Deflated Sharpe ratio passes, counting every trial |
| Paper | 12 Paper trading | 90 days of real prices |
| Shadow | 13 Shadow evaluation | Expected fills match sandbox fills |
| Pilot | 14 Authorization; 15 limited approved deployment | **Door 3. Closed** |
| Scaled | 16 Performance monitoring | Closed |
| Retired | 17 Strategy retirement | Falls below the benchmark over its stated window |

```mermaid
stateDiagram-v2
  Candidate --> Holdout
  Holdout --> Paper
  Paper --> Shadow
  Shadow --> Pilot: Door 3, owner only, closed
  Pilot --> Scaled
  Candidate --> Retired
  Holdout --> Retired
  Paper --> Retired
  Shadow --> Retired
  Pilot --> Retired
  Scaled --> Retired
```

## Strategy families

| Family | Fits a small slow investor? | Status |
|---|---|---|
| Long-term investing, multi-year investments, value investing, growth investing, dividend investing, income generation, capital preservation | Yes. An index fund is the rival to beat | First |
| Momentum, trend following, factor investing, sector rotation, cross-asset relationships, macroeconomic investing | Possible, monthly trades | Second |
| Mean reversion, event-driven strategies, fundamental analysis, sentiment analysis, short-term investing | Possible; costs matter more | Third |
| Statistical arbitrage, volatility analysis | Needs shorting, options or many positions | Research |
| Intraday research, daily investing, technical analysis | Costs and rivals decide; poor odds | Research only |

Three candidates at a time. A flood of weak ideas raises the bar for the good ones, because each trial is counted.

## Costs every test must include

Transaction expenses, slippage, liquidity, market impact, execution delays, borrowing costs, infrastructure expenses, AI costs, taxes where applicable. Traps every test must address: survivorship bias, look-ahead bias, overfitting, multiple hypothesis testing, market regime changes, strategy capacity. A backtest report without all of these lines is refused by the factory.

**Never assume profitability.** The default verdict is "no edge", and the default holding is a broad index or Treasury bills.

## Failure

A strategy looks good for the wrong reason. Defence: the reviewer must explain who loses the money the strategy earns. If nobody can say, it does not leave Holdout.
