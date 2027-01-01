# Data model: Phone, Tablet and Outside Portals

Common fields are in `SD-05`. Retention: receipts 13 months; device history and room views 7 years.

| Entity | Key fields | Rules |
|---|---|---|
| **Device** | `person`, `key`, `proof`, `last_seen`, `state` | The key never leaves the hardware; lost is final |
| **Notice receipt** | `notice`, `device`, `sent_at`, `arrived_at`, `opened_at` | Missing arrival counts as not delivered |
| **Waiting action** | `kind`, `object`, `made_at`, `checked_at`, `result` | Questions, refusals and requests only |
| **Room** (`DE-99`) | `audience`, `matter`, `people[]`, `extracts[]`, `ends_at` | One matter; closes by itself |

Constrained fields, each cited by the task that enforces it: `Device.key`, `Device.proof`, `Device.state`, `Notice receipt.arrived_at`, `Notice receipt.sent_at`, `Room.audience`, `Room.ends_at`, `Room.extracts`, `Room.matter`, `Waiting action.checked_at`, `Waiting action.kind`, `Waiting action.made_at`, `Waiting action.result`.

## State changes

**Device**: invited → registered → active → lost or replaced (final).

**Waiting action**: made → sent → accepted or refused, once.

**Room**: open → ended. An investor room has the one state *closed*.
