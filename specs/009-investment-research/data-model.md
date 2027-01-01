# Data model: Investment Research on Paper

Common fields are in `SD-05`. Retention: strategies and paper orders 7 years; fund flows for the life of the fund plus 7 years.

| Entity | Key fields | Rules |
|---|---|---|
| **Strategy** (`DE-32`) | `strategy_id`, `family`, `registration`, `universe_rule`, `costs{}`, `passing_mark`, `state` | `registration` required before any run |
| **Trial** | `strategy_id`, `version`, `data_versions[]`, `outcome`, `counted_at` | Appended at the start of a run, never removed |
| **Verdict** | `score`, `deflated_score`, `trials`, `t_statistic`, `regimes[]`, `result` | `trials` comes from the register only |
| **Paper order** (`DE-33`) | `paper_order_id`, `instrument`, `side`, `size`, `quote_seen`, `fill`, `paper` | `paper` is always true; a fill is never better than the opposite quote |
| **Fund flow** (`DE-41`) | `flow_id`, `fund`, `kind`, `amount`, `currency`, `as_of`, `source`, `corrects` | Commitment, call, distribution or value; values carry their date |

Constrained fields, each cited by the task that enforces it: `Fund flow.as_of`, `Fund flow.corrects`, `Fund flow.kind`, `Paper order.fill`, `Paper order.paper`, `Paper order.quote_seen`, `Strategy.costs`, `Strategy.registration`, `Strategy.state`, `Strategy.universe_rule`, `Trial.counted_at`, `Verdict.deflated_score`, `Verdict.regimes`, `Verdict.result`, `Verdict.t_statistic`, `Verdict.trials`.

## State changes

**Strategy**: registered → tested → passed | not established → forward paper → retired. No state leads to live.

**Paper book**: open → frozen → open, when a price or repair is recorded.
