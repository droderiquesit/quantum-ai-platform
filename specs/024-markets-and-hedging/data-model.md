# Data model: Markets, Hedging and Goods

Common fields are in `SD-05`. Retention: market records and lots 7 years; personal limits while in use plus 7 years.

| Entity | Key fields | Rules |
|---|---|---|
| **Market record** (`DE-81`) | `class`, `venue`, `fees`, `hours`, `settlement`, `result_source`, `legal_state`, `state` | Missing fact means study only |
| **Exposure** | `risk`, `amount`, `place`, `horizon` | Added across all books before use |
| **Hedge** (`DE-92`) | `exposure`, `method`, `yearly_cost`, `stress[]`, `basis_risk`, `effectiveness`, `ends_at` | Compared with doing nothing |
| **Commerce lot** (`DE-93`) | `product`, `units`, `landed_cost`, `outcomes[]`, `days`, `write_down_on`, `resale_right` | No clean right, no value |
| **Personal limit** | `kind`, `amount`, `set_by`, `waiting_time` | Lower at once; higher only by the person after the wait |
| **Bet card** | `event`, `side`, `site`, `worst_price`, `amount`, `reason`, `ends_at`, `placed` | Amount at most 1% of betting money; `placed` is entered by the person |

Constrained fields, each cited by the task that enforces it: `Bet card.amount`, `Bet card.ends_at`, `Bet card.placed`, `Bet card.worst_price`, `Commerce lot.days`, `Commerce lot.outcomes`, `Commerce lot.resale_right`, `Commerce lot.write_down_on`, `Exposure.place`, `Exposure.risk`, `Hedge.basis_risk`, `Hedge.effectiveness`, `Hedge.stress`, `Market record.legal_state`, `Market record.result_source`, `Market record.state`, `Personal limit.set_by`, `Personal limit.waiting_time`.

## State changes

**Market**: known → studied → simulated. Opening for real use is decided by `ALG-EXECUTE`.

**Lot**: found → qualified → valued → proposed → test lot → sold | written down.
