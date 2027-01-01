# Data model: Fast Paths and Compiled Knowledge

Common fields are in `SD-05`. Retention: packs and speed records for their life plus 7 years; raw messages by feed licence.

| Entity | Key fields | Rules |
|---|---|---|
| **Instrument version** (`DE-81`) | `instrument_id`, `from`, `terms`, `tick`, `lot`, `fees`, `settlement`, `result_rule`, `same_as[]` | Read by date; `same_as` needs a proof |
| **Pack** (`DE-85`) | `digest`, `parents[]`, `input_range`, `longest_time`, `ends_at`, `stop_rule`, `signature` | All required; the signer is not the compiler |
| **Strategy state** (`DE-91`) | `pack`, `stock`, `result`, `drift`, `stage` | `stage` never rises here |
| **Speed record** | `path`, `hardware`, `load`, `median`, `tail`, `far_tail`, `measured_at` | `tail` is p99 and `far_tail` p99.9. Missing means *not measured* |

Constrained fields, each cited by the task that enforces it: `Instrument version.from`, `Instrument version.result_rule`, `Instrument version.same_as`, `Pack.ends_at`, `Pack.input_range`, `Pack.longest_time`, `Pack.parents`, `Pack.signature`, `Speed record.hardware`, `Speed record.load`, `Speed record.measured_at`, `Speed record.tail`, `Strategy state.stock`.

## State changes

**Book**: building → live → silent (gap) → building.

**Pack**: candidate → bounded → signed → loaded → expired or withdrawn.
