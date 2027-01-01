# Contract: record, read, retract, forecast, score

Descriptive. The code written later is the authority on exact types. Names follow the blueprint.

| Operation | Input | Output | Refuses |
|---|---|---|---|
| `record_claim` | statement, evidence, dependencies | `claim_id`, grade, confidence | no evidence, no time, a circle |
| `supports` | `claim_id`, decision class | yes, or what is missing | nothing; unknown means no |
| `retract` | source or claim, reason | dependents flagged, proposals returned, approvals revoked | nothing |
| `issue_forecast` | distribution, date, source, baseline | `forecast_id` | any part missing |
| `score_due` | date | scores and the overdue list | a second score for the same outcome |
| `estimate_effect` | design, data | effect with interval, or unknown | no design |
