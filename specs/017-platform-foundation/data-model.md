# Data model: Platform Foundation

Common fields are in `SD-05`. Retention: workflow runs 7 years; dead letters 90 days; accounts 7 years after closing; operational logs 30 days.

| Entity | Key fields | Rules |
|---|---|---|
| **Workflow definition** | `name`, `version`, `trigger`, `owner`, `prerequisites[]`, `budget`, `steps[]`, `escalation`, `stop_when` | Every step has `key`, `timeout`, `retries` and, where an effect exists, `compensation` |
| **Workflow run** (`DE-76`) | `run_id`, `definition_version`, `step`, `timer_at`, `outcomes[]` | `definition_version` never changes during a run; `timer_at` is an instant in UTC |
| **Message** (its shape is `DE-75`) | `event_id`, `type`, `schema_version`, `subject`, `causation_id`, `payload_digest` | Unknown `schema_version` is refused |
| **Dead letter** | `message_ref`, `reason`, `owner`, `first_seen` | `owner` required; older than 2 days is reported; money topics, 4 hours; authority and effect messages, 1 hour |
| **Account** (`DE-71`) | `provider`, `holder`, `administrators[]`, `recovery_via[]`, `renews_on`, `scope`, `tier` | No field can hold a secret; tier A has a way of recovery outside its own circle |
| **Secret reference** (`DE-72`) | `name`, `account_ref`, `consumer`, `created_at`, `overlap_until`, `canary` | One `consumer` each |
| **Objective** | `indicator`, `target`, `owner`, `runbook`, `measured_by` | `measured_by` is not the part it describes |
| **Copy** (`DE-74`) | `store`, `taken_at`, `location`, `checked_at` | `location` differs from the original's project and region |
| **Drift finding** | `setting`, `reviewed_digest`, `live_digest`, `owner` | Reported only |
| **Elevation** | `person`, `reason`, `started_at`, `ends_at`, `notified_ways[]`, `actions[]` | `ends_at` is at most 60 minutes after `started_at`; two ways in `notified_ways` |
| **Resource forecast** | `resource`, `limit`, `use_7`, `use_30`, `use_90`, `error`, `owner` | `owner` required; an unknown `limit` is kept as unknown, never as unlimited |
| **Listed repair** | `fault`, `action`, `undo`, `check`, `permission_ref`, `attempts` | `undo` and `check` required; `attempts` at most 3 |

Constrained fields, each cited by the task that enforces it: `Account.administrators`, `Account.holder`, `Account.recovery_via`, `Account.renews_on`, `Account.tier`, `Copy.checked_at`, `Copy.location`, `Dead letter.first_seen`, `Dead letter.owner`, `Drift finding.live_digest`, `Drift finding.owner`, `Drift finding.reviewed_digest`, `Message.causation_id`, `Message.event_id`, `Message.payload_digest`, `Message.schema_version`, `Message.subject`, `Objective.measured_by`, `Objective.owner`, `Objective.runbook`, `Secret reference.canary`, `Secret reference.consumer`, `Secret reference.overlap_until`, `Workflow definition.owner`, `Workflow definition.steps`, `Workflow definition.stop_when`, `Workflow run.definition_version`, `Workflow run.timer_at`, `Elevation.ends_at`, `Elevation.notified_ways`, `Resource forecast.limit`, `Resource forecast.owner`, `Listed repair.undo`, `Listed repair.check`, `Listed repair.attempts`.

## State changes

**Workflow run**: waiting → running → (waiting) → done, compensated or escalated.

**Account**: requested → approved → opened by a person → active → rotating → expired → closed.
