# Data model: Opportunity and Allocation

Common fields are in `SD-05`. Retention: opportunities 5 years, allocation runs, costs and value records 7 years.

| Entity | Key fields | Rules |
|---|---|---|
| **Opportunity** (`DE-30`) | `opportunity_id`, `class`, `criteria[16]`, `net_value{}`, `comparator`, `state`, `reason` | Each criterion is a value or `unknown`; `comparator` always includes doing nothing |
| **Allocation run** (`DE-31`) | `run_id`, `candidates[]`, `limits{}`, `best`, `near_ties[]`, `limit_prices{}`, `gap`, `missing[]` | Immutable; every plan within 5% is listed |
| **Cost record** (`DE-42`) | `line_id`, `provider`, `amount`, `owner`, `measurement` | `owner` is a question, capability, company, obligation or `unattributed`; append-only |
| **Value record** | `value_id`, `evidence`, `amount`, `shares{}` | Shares add up to one; recorded where cash changed |
| **Department card** | `department`, `as_of`, `earned`, `spent`, `needs[]`, `spare[]`, `environment`, `verified` | Derived, never typed |
| **Earmark** | `source_payment`, `purpose`, `minor`, `use_by`, `state` | Amounts of one payment add up to it |

Constrained fields, each cited by the task that enforces it: `Department card.environment`, `Department card.verified`, `Earmark.minor`, `Earmark.source_payment`, `Earmark.use_by`, `Allocation run.gap`, `Allocation run.limit_prices`, `Allocation run.missing`, `Allocation run.near_ties`, `Cost record.measurement`, `Cost record.owner`, `Opportunity.comparator`, `Opportunity.criteria`, `Opportunity.reason`, `Opportunity.state`, `Value record.shares`.

## State changes

**Opportunity**: signal → candidate → screened → briefed → studied → proposed → approved | refused → tracked; any open state → expired.
