# Data model: Capital Manager and Global Treasury

Common fields are in `SD-05`. Retention: sheets, movements and offers are kept for 7 years.

| Entity | Key fields | Rules |
|---|---|---|
| **Road sheet** (`DE-106`) | `from`, `to`, `currencies[]`, `sizes`, `cutoffs[]`, `closed_days`, `fee`, `rate_gap`, `terms`, `read_on`, `real_costs[]`, `real_times[]` | `read_on` at most 30 days old for prices and 90 for terms; a missing fact is stored as missing |
| **Currency sheet** (`DE-106`) | `code`, `decimals`, `group`, `deciding_fact`, `read_on` | `group` is *open*, *care*, *controlled*, *closed* or *coin*; software may only lower it |
| **Place file** | `type`, `operator`, `custodian`, `steps[]`, `exit_road`, `legal_answer`, `range` | `steps[]` in order; `exit_road` and `legal_answer` needed from step 4 on |
| **Movement** (`DE-107`) | `number`, `reason`, `entity`, `from`, `to`, `amount`, `roads[]`, `state`, `expected`, `real`, `official_rate`, `approval` | `number` never changes; `state` as below; `reason` is one of eight signs or a person's order |
| **Loan offer** (`DE-108`) | `lender`, `amount`, `currency`, `yearly_cost`, `security`, `guarantee`, `call_right`, `answers[]`, `purpose` | four `answers[]`; `guarantee` and `call_right` are never folded into `yearly_cost`; `purpose` from the allowed list |
| **Money limit** | `danger`, `value`, `set_by`, `act` | software may only lower `value` |
| **Flow mandate** | `sum`, `places[]`, `coins[]`, `chains[]`, `limits`, `cost_budget`, `ends_on`, `signed_by` | at most 30 days the first time, then 90; software may only narrow it |
| **Flow plan** | `moment`, `windows[]`, `moves[]`, `refused[]`, `cost`, `gain` | each of `moves[]` has its own movement number; `refused[]` keeps its reasons |
| **Coin and chain sheet** (`DE-106`) | `issuer`, `price`, `health`, `blocks_to_wait`, `fee_store`, `readers[]` | two `readers[]` must agree; an empty `fee_store` closes the chain |
| **Pool sheet** (`DE-106`) | `address`, `changeable_by`, `size`, `examined_by[]`, `failures[]` | not listed means not used |
| **Call for money** | `strategy`, `why`, `place`, `by_when`, `ends`, `chance`, `gain`, `loss`, `room` | refused without proof, `loss` or `ends`; part of the movement record `DE-107` |
| **Size decision** | `caps[6]`, `winner`, `giver`, `reserved_until`, `cost`, `tax` | never above the smallest of `caps[6]`; one dollar has one reservation until `reserved_until` |
| **Risk setting** | `name`, `per_idea`, `per_day`, `halve_at`, `stop_at`, `kept_free`, `chosen_by` | upward only if `chosen_by` is the owner, after 24 hours; empty means zero real money |
| **Tax sheet** | `owner`, `country`, `asset`, `account_type`, `rate`, `source`, `read_on`, `adviser` | an empty `adviser` or an old `read_on` means the cautious rate |
| **Ready purse** | `place`, `size`, `last_use`, `refill_from` | part of working money; `size` never above three times the loss cap of one idea; all purses under 10% of working money and inside the envelope |
| **Chain** | `number`, `links[]`, `worst_case`, `state` | `worst_case` adds all `links[]` as lost |
| **Vault** | `share`, `holds`, `banked`, `opened_by` | `opened_by` can only be the owner; `share` from 0% to 100% |
| **Asset profile** | `kind`, `hours`, `free_after`, `stress_loss`, `trap`, `source` | an empty `stress_loss` counts as everything; an empty `free_after` as never |
| **Live picture** | `places[]`, `trips[]`, `reserved[]`, `age` | an `age` over the limit puts that place at rest |
| **Lead** | `copy`, `number`, `ends_at` | `number` only rises; one `copy` at a time |
| **Connection** | `job`, `rights[]`, `opened_by` | `rights[]` never holds both paying out and adding addresses; empty `opened_by` means invented only |
| **Arrival** | `place`, `sum`, `movement` | without a `movement` it is not usable |
| **Service sheet** | `questions[]`, `read_on`, `spare` | a filled `questions[]` or a `read_on` older than one day blocks opening; older than 90 days leaves the list |
| **Venue line** | `level`, `family` | `level` is one of four and moves up one step at a time; level 4 needs the owner's signature; an unknown `family` stays at level 1 |

Constrained fields, each cited by the task that enforces it: `Arrival.movement`, `Asset profile.free_after`, `Asset profile.stress_loss`, `Call for money.ends`, `Call for money.loss`, `Chain.worst_case`, `Coin and chain sheet.fee_store`, `Coin and chain sheet.readers`, `Connection.opened_by`, `Connection.rights`, `Currency sheet.deciding_fact`, `Currency sheet.group`, `Flow mandate.cost_budget`, `Flow mandate.ends_on`, `Flow mandate.limits`, `Flow mandate.signed_by`, `Flow plan.moves`, `Flow plan.refused`, `Flow plan.windows`, `Lead.number`, `Live picture.age`, `Loan offer.answers`, `Loan offer.call_right`, `Loan offer.guarantee`, `Loan offer.purpose`, `Loan offer.yearly_cost`, `Money limit.act`, `Money limit.set_by`, `Money limit.value`, `Movement.approval`, `Movement.number`, `Movement.reason`, `Movement.roads`, `Movement.state`, `Place file.custodian`, `Place file.exit_road`, `Place file.legal_answer`, `Place file.steps`, `Place file.type`, `Pool sheet.address`, `Pool sheet.changeable_by`, `Ready purse.size`, `Risk setting.chosen_by`, `Risk setting.stop_at`, `Road sheet.closed_days`, `Road sheet.cutoffs`, `Road sheet.fee`, `Road sheet.rate_gap`, `Road sheet.read_on`, `Road sheet.real_costs`, `Service sheet.questions`, `Service sheet.read_on`, `Size decision.caps`, `Size decision.reserved_until`, `Size decision.winner`, `Tax sheet.adviser`, `Tax sheet.read_on`, `Vault.opened_by`, `Vault.share`, `Venue line.family`, `Venue line.level`.

## State changes

**Call for money**: asked → refused, or sized → reserved → moving → in use → returned → scored.

**Flow mandate**: drafted → signed → running → narrowed or stopped → ended. It never goes back to running by software.

**Movement**: planned → allowed → sent → on the way → arrived (free) → matched (closed). It replaces `Supply move` of `ALG-LEDGER`: proposed = planned, arrived = arrived, failed = returned. Side states: late, returned, unknown. *Unknown* ends only by a statement of the other side.

**Place file**: named → allowed → read → mapped → practised → opened → tried → ranged | refused. Weak or closed at any time.

**Loan offer**: read → compared → questioned → prepared | refused. A person signs; the loan then lives in `ALG-LEDGER`.
