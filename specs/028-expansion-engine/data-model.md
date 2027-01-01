# Data model: Expansion Engine and Mandate

Common fields are in `SD-05`. Retention: items, mandates and verdicts are kept permanently; public ticket text follows the work list.

| Entity | Key fields | Rules |
|---|---|---|
| **Expansion item** (`DE-104`) | `trigger`, `kind`, `evidence[]`, `buyer_or_saving`, `disproof`, `cap`, `date`, `number`, `state`, `predicted_gain`, `cause_of_death` | All but the last needed before a ticket; `state` as below |
| **Way to earn** | `name`, `first_test`, `end_rule`, `last_result`, `origin` | `origin` is *listed* or *found*; the first three are required |
| **Ticket** | `item`, `key`, `public_text`, `private_ref`, `state` | `public_text` never holds strategy, names or figures; starts *on hold* |
| **Mandate** (`DE-105`) | `kinds[]`, `acts[]`, `cap_first`, `cap_item`, `cap_total`, `loss_limit`, `loss_basis`, `wind_down`, `ends_on`, `rule`, `signature` | All required; `acts[]` refuses owner-only acts |
| **Round** | `item`, `cap`, `date`, `number`, `change`, `result`, `verdict`, `judge` | First four fixed at the start and checked by the judge; `judge` shares no identity, model family or vendor with the builder |
| **Kind record** | `kind`, `clean_run`, `refusals`, `last_used`, `state` | *asking*, *automatic* or *closed*; only the owner sets *automatic* |

Constrained fields, each cited by the task that enforces it: `Expansion item.cause_of_death`, `Expansion item.disproof`, `Expansion item.kind`, `Expansion item.predicted_gain`, `Expansion item.trigger`, `Kind record.clean_run`, `Kind record.state`, `Mandate.acts`, `Mandate.cap_total`, `Mandate.ends_on`, `Mandate.loss_basis`, `Mandate.loss_limit`, `Mandate.signature`, `Mandate.wind_down`, `Round.change`, `Round.judge`, `Round.number`, `Ticket.key`, `Ticket.public_text`, `Ticket.state`, `Way to earn.end_rule`, `Way to earn.first_test`, `Way to earn.origin`.

## State changes

**Item**: noticed → named → ticketed → on hold → in a round → scaled | stopped. Stopped → named when the cause changed.

**Round**: fixed → running → judged → doubled | repeated once | stopped.
