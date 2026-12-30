# 35. Mathematical intelligence

> [Blueprint v4](README.md). Built today: in-tree statistics, regressions, hidden Markov model, annealing. Authority: research and calculation.

## What each method is for

| Method | Question it answers here | Verdict |
|---|---|---|
| Econometrics | Does demand in this trade follow permits? | Use, offline |
| Bayesian inference | What is the loss rate after only 12 customers? | Use; small samples are our normal case |
| Structural time-series models | Season, trend and noise in a target's monthly sales | Use |
| Change-point detection | Did sales break before the seller says? | **Use in diligence** |
| Hidden Markov models | Market regimes | Exists; low value so far |
| Copula models, extreme value theory | Joint bad days in a portfolio | Later, for real portfolios |
| Monte Carlo simulation | Chance that cash runs out | Use |
| Robust optimization | Structure that survives all scenarios | Use as "worst case first" |
| Stochastic optimization, multi-objective optimization | Cash against control against risk | Show the trade-off table; the owner chooses |
| Constraint programming, operations research | Routes and shifts in an owned company | Later, real money there |
| Optimal control | None at this size | Hold |
| Game theory | Offers and walk-away points | Simple form ([59](59-Negotiation-Intelligence.md)) |
| Information theory | Ranking questions | [22](22-Value-of-Information.md) |
| Signal processing | Cleaning price series | Exists |
| Causal inference | [09](09-Causal-Intelligence.md) | Use |
| Digit and pattern tests on ledgers | Are these invoices natural? | **Use in diligence**; flags, not proof |

The two bold rows are small, cheap and directly protect a purchase. They come before anything about markets.

## Tools

| Tool | Verdict |
|---|---|
| OR-Tools, CVXPY | Trial offline. A small in-tree enumeration is enough for deal structures |
| PyMC, Stan, NumPyro | One of them, offline: PyMC, for its documentation |
| DoWhy, EconML | Offline check of our causal code |
| Optuna | Trial; every trial counts against the registry |
| DEAP, pymoo | Hold |
| QuantLib | Hold until bonds or options are priced |
| LEAN, vectorbt | Hold. Useful as an independent second backtest ([38](38-Backtesting.md)) |

Python stays in research notebooks outside the product, which ADR 0001 keeps in Rust. A finding that is used gets a Rust version, tested against the notebook's result.

## Standards for numbers

1. Money is decimal, never floating point. Statistics may be floating point.
2. Each figure shown carries its range or says that it has none.
3. A result that depends on a random seed is run with 20 seeds.
4. The program version and input hash are stored with the result.

```mermaid
flowchart LR
  N[Notebook finding] --> S[Written specification]
  S --> R[Rust version]
  N --> T[Test values]
  T --> R
  R --> U[Used in memos]
```

## Failure

Elegant method, poor data. The method's name never appears in a memo's headline. The sample size does.
