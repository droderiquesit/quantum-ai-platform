# 91. Observability and reliability

> [Blueprint v4](README.md). Built today: twelve alert policies in Terraform on metrics marked as not existing. Authority: none.

## Five alerts that must fire

| Alert | Condition | Tested by |
|---|---|---|
| Platform silent | No outside ping for 10 minutes | Stopping it monthly |
| Books or chain broken | Any mismatch | Planting one in a copy |
| Money cap | 80% and 100% of day or month | Lowering the cap for a minute |
| Backup old | Last good copy over 26 hours | Skipping one |
| Something expires | Certificate, key, card, agreement within 14 days | A dummy entry |

An alert that has never fired is not known to work. The existing twelve are parked until something is deployed that emits their numbers.

## What is recorded

One structured line for each run: what, for whom, how long, cost, result, link to the event. No secrets, no document content. Kept 90 days on the host, with a monthly summary forever.

```mermaid
flowchart LR
  P[Processes] --> L[(Local log)]
  P --> M[Numbers page]
  M --> A[Alert rules] --> PH[Phone]
  UP[Outside check] --> PH
  L --> D[Daily digest]
  D --> PH
```

## Two kinds of message

*Now*: the five above, at any hour. *Digest*: everything else, once at 07:30, at most ten lines. If a "now" alert does not need action, it is moved to the digest. An owner who mutes the phone has no monitoring at all.

## Reliability work

Objectives and error budgets are in [document 84](84-Autonomous-SDLC.md). Incidents get a half-page review within three days: what the owner saw, cause, what would have shown it earlier. No blame, and one change.

## Watching the intelligence

Beside technical health the numbers page shows calibration by topic, cost per accepted answer, share of figures corrected by hand, and objections that proved right ([98](98-Performance-Metrics.md)). A service can be up all month and wrong all month.

## Tools

Log files, an outside uptime service with a free plan, and phone notifications. Prometheus, Grafana and OpenTelemetry become useful with the second host. Error text sent to outside monitoring products may contain deal data, so none is used in Version A.

## Failure

The monitor and the monitored share a host. Hence the outside check, which knows only one thing: is it alive?
