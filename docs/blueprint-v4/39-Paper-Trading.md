# 39. Paper trading

> [Blueprint v4](README.md). Built today: simulated broker and exchange, reconciliation, paper ceiling enforced in several places. Authority: paper only.

## Purpose

To measure the gap between expected and real behaviour, on real prices, without money. It is a test of the plumbing and of the costs. It is weak evidence of profit.

## Paper boundary, as found

| Layer | Holds? |
|---|---|
| Terraform refuses live ceilings | Yes, by reading; never applied |
| Programs refuse to start with a live ceiling | Yes, by reading and by tests in the tree |
| Types allow only a paper ceiling in the cell | Yes |
| Orders go only to the simulator: the loop accepts no other gateway | Yes, by type and by a test in the tree |
| The REST venue adapter signs in only at sandboxes | **No, unproven.** No orders reach it. See [document 02](02-Existing-Architecture-Audit.md) |

Until the last row is fixed, only a sandbox credential should ever be placed near the edge node.

## Minimum honest run

1. Real end-of-day prices from a licensed source.
2. One index-tracking baseline and at most two strategies.
3. Orders written before the prices that fill them are known.
4. Fills from the simulator, compared each week with a broker sandbox once that login is hardened.
5. Ninety days without changing a rule. A change starts the count again.

```mermaid
sequenceDiagram
  participant S as Strategy
  participant R as Risk rules
  participant X as Simulator
  participant B as Paper books
  participant L as Event log
  S->>R: intended order
  R-->>S: refused, or passed
  R->>X: order
  X->>B: fill at next price less costs
  B->>L: posting
  L->>L: daily: positions equal fills?
```

## Measures

Difference between expected and simulated cost, orders refused by reason, days with stale data, reconciliation differences (target zero), and result against the baseline with its range. Ninety days of returns prove nothing about skill: with 15% yearly volatility, the range around a 90-day return is about ±15 points. The report prints that range next to the return.

## Labels

Every screen shows `PAPER TRADING`. Simulated money is never added to real money in any total, including the owner's net worth page.

## Failure

Prices missing: no fill, no invention. The process restarts: state is rebuilt from the log and compared. A mismatch stops new paper orders too, since a habit of ignoring it would carry over.
