# Data model: Global Treasury Desk

Common fields are in `SD-05`. Retention: sheets, movements and offers are kept for 7 years.

| Entity | Key fields | Rules |
|---|---|---|
| **Road sheet** (`DE-106`) | `from`, `to`, `currencies[]`, `sizes`, `cutoffs[]`, `closed_days`, `fee`, `rate_gap`, `terms`, `read_on`, `real_costs[]`, `real_times[]` | `read_on` at most 30 days old for prices and 90 for terms; a missing fact is stored as missing |
| **Currency sheet** (`DE-106`) | `code`, `decimals`, `group`, `deciding_fact`, `read_on` | `group` is *open*, *care*, *controlled*, *closed* or *coin*; software may only lower it |
| **Place file** | `type`, `operator`, `custodian`, `steps[]`, `exit_road`, `legal_answer`, `range` | `steps[]` in order; `exit_road` and `legal_answer` needed from step 4 on |
| **Movement** (`DE-107`) | `number`, `reason`, `entity`, `from`, `to`, `amount`, `roads[]`, `state`, `expected`, `real`, `official_rate`, `approval` | `number` never changes; `state` as below; `reason` is one of eight signs or a person's order |
| **Loan offer** (`DE-108`) | `lender`, `amount`, `currency`, `yearly_cost`, `security`, `guarantee`, `call_right`, `answers[]`, `purpose` | four `answers[]`; `guarantee` and `call_right` are never folded into `yearly_cost`; `purpose` from the allowed list |
| **Money limit** | `danger`, `value`, `set_by`, `act` | software may only lower `value` |

Constrained fields, each cited by the task that enforces it: `Currency sheet.deciding_fact`, `Currency sheet.group`, `Loan offer.answers`, `Loan offer.call_right`, `Loan offer.guarantee`, `Loan offer.purpose`, `Loan offer.yearly_cost`, `Money limit.act`, `Money limit.set_by`, `Money limit.value`, `Movement.approval`, `Movement.number`, `Movement.reason`, `Movement.roads`, `Movement.state`, `Place file.custodian`, `Place file.exit_road`, `Place file.legal_answer`, `Place file.steps`, `Place file.type`, `Road sheet.closed_days`, `Road sheet.cutoffs`, `Road sheet.fee`, `Road sheet.rate_gap`, `Road sheet.read_on`, `Road sheet.real_costs`.

## State changes

**Movement**: planned → allowed → sent → on the way → arrived (free) → matched (closed). It replaces `Supply move` of `ALG-LEDGER`: proposed = planned, arrived = arrived, failed = returned. Side states: late, returned, unknown. *Unknown* ends only by a statement of the other side.

**Place file**: named → allowed → read → mapped → practised → opened → tried → ranged | refused. Weak or closed at any time.

**Loan offer**: read → compared → questioned → prepared | refused. A person signs; the loan then lives in `ALG-LEDGER`.
