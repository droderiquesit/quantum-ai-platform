# Data model: Command Center

Common fields are in `SD-05`. Retention: requests and notices 2 years; attention entries 2 years; home state on the phone until the next one or sign-out.

| Entity | Key fields | Rules |
|---|---|---|
| **Home state** | `posture`, `decisions`, `cash`, `limits[3]`, `duties`, `spending`, `attention`, `as_of` | Every part carries its own `as_of`; a missing part is named |
| **Request** | `command_id`, `words`, `kind`, `interpretation`, `cost`, `result_ref` | `command_id` unique; `kind` is one of read, question, task, draft |
| **Notice** (`DE-78`) | `record_ref`, `severity`, `ways[]`, `acknowledged_at` | No content field exists |
| **Attention entry** (`DE-79`) | `item_ref`, `minutes_asked`, `minutes_spent`, `value` | Weekly sum against 300 minutes |
| **Summary** | `text`, `citations[]`, `numbers_checked` | Shown only when `numbers_checked` is true |

Constrained fields, each cited by the task that enforces it: `Attention entry.minutes_asked`, `Home state.as_of`, `Home state.limits`, `Home state.posture`, `Notice.acknowledged_at`, `Notice.severity`, `Notice.ways`, `Request.command_id`, `Request.cost`, `Request.kind`, `Summary.citations`, `Summary.numbers_checked`.

## State changes

**Request**: typed → interpreted → confirmed → done or drafted; unconfirmed requests end.

**Notice**: queued → sent → acknowledged, or escalated.
