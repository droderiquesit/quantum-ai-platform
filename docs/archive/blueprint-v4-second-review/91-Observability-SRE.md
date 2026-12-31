# 91 — Observability and Site Reliability

How one person finds out that something is wrong, and what is allowed to
interrupt them. Measures and their definitions are in
[98](98-Performance-Metrics.md), repair in [83](83-Self-Healing.md), loss and
restore in [92](92-Disaster-Recovery.md), releases in
[84](84-Autonomous-SDLC.md).

## 1. Verdict

- **The platform cannot tell anyone that it is unwell.** Twelve alert policies
  are written. All twelve are switched off by a flag that is false in every
  environment, the list of people to notify is empty, and the budget notice
  beside them is off by default [V]. The operator's own runbook says: "Do not
  describe this platform as observable."
- **Meanwhile two checks shout every day and are ignored.** The branch-rule
  check failed on all 61 runs and the drift check on all 60
  ([02](02-Existing-Architecture-Audit.md), section 2.1). Silence where it
  matters and noise where it does not is what alert fatigue looks like.
- **At most ten kinds of alert, each with an action and a runbook.** Everything
  else waits on the Today screen and in the weekly digest. Class `REPLACE` for
  the alert set, priority `P1`, Phases 1 and 2.
- **Nobody is on call.** The platform must be safe when nobody looks. One alert
  may break the night: a sign-in or a key the owner did not start.
- **Keep the types; leave the second store off.** `qip-observability` is good
  and stays. The telemetry store waits: it has no front door, and it would be a
  second service to run, secure and back up on one small machine. `DEFER` to
  Version B.
- **Do not build** dashboards nobody opens, distributed tracing across one
  process, or a status page.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| Metrics, logs, traces and objectives in one library | `backend/crates/libs/qip-observability`, 5,521 lines | TESTED | Follows the OpenTelemetry formats |
| Objectives for eight critical paths | `slo.rs`, `critical_paths.rs` | TESTED | Five service binaries refer to them. Most describe things Version A does not run |
| A gate on the error budget | `aiops.rs`, `release_gate` | TESTED | An objective nobody measured passes it ([84](84-Autonomous-SDLC.md)) |
| Repair by runbook only, with an audit trail | `aiops.rs`, `Remediator` | TESTED | Used by the deep brain. The best idea here; see [83](83-Self-Healing.md) |
| Twelve alert policies and a budget notice | `modules/observability` | IMPLEMENTED, switched off | `workload_metrics_exist` and `billing_budget_enabled` are false by default and set nowhere; `notification_channels` is `[]` [V] |
| A collector for metrics | A sidecar image | Absent in every environment | Its scanned versions carry a critical flaw; the runbook forbids an exception [V] |
| A telemetry store | `modules/openobserve`, ADR 0028, ADR 0033 | Applied in development, now down | The record says it is "reachable by nobody", because no sign-in was built in front of it [V] |
| Runbooks | `docs/operations/` (22 files), `docs/ops/runbooks/` (17) | DOCUMENTED | None has been used in an incident; its own page says so [V] |

## 3. Design

### 3.1 Three outlets

```mermaid
flowchart TB
    S["Jobs, API, database, machine"] --> M["Measures and log lines, on the machine"]
    M --> R{"Does the owner have to act within a day?"}
    R -->|"no"| D["Today screen, and the weekly digest"]
    R -->|"yes, and a runbook exists"| A["Alert: one of ten kinds"]
    R -->|"yes, and no runbook"| W["Write the runbook first"]
    H["Heartbeat, once a minute"] --> X["Outside watcher"]
    X -->|"silent for 30 minutes"| A
    A --> P["Owner's phone: a subject, no content"]
    P --> K{"Useful?"}
    K -->|"no, twice"| FIX["Fix the rule or delete it"]
    K -->|"yes"| REC["Incident record"]
```

An alert is admitted if a person must act within a day, the platform cannot act
by itself, a runbook says what to do, and it has fired in a drill. An alert or a
check that has been red for seven days is a defect in the check: it is repaired
or removed, and it is not allowed to stay red.

### 3.2 The ten

| # | Alert | Fires when | First action | Runbook |
|---|---|---|---|---|
| 1 | The machine is silent | No heartbeat for 30 minutes, seen from outside | Restart; then rebuild (`F62`) | New |
| 2 | A sign-in, key or grant the owner did not start | At once, day or night | Engage the stop, end sessions (`F46`) | `break-glass.md` |
| 3 | The stop is engaged | Any principal but the owner engaged it, including on a fill that claims to be real | Read the reason; release or leave | `kill-switch.md` |
| 4 | The approval path fails | The synthetic check fails twice (`F72`) | Use the second device | New |
| 5 | The backup is older than 24 hours, or a restore test failed (`F64`) | Daily | Run it by hand; no release until it passes | `disaster-recovery.md` |
| 6 | The record does not add up | The hash chain breaks, or the books disagree with a statement (`F66`, `F73`) | Writing has already stopped; compare the last good point | `reconciliation-break.md` |
| 7 | Money is going faster than planned | A daily cap was hit, or the forecast passes the month's budget (`F51`, `F56`) | Work above the cap has already stopped; choose what continues | New |
| 8 | Something tried what it may not | An act above its authority, or a refused connection (`F53`, `F60`) | Read the request; suspend the role | `permission-violation.md` |
| 9 | A date is about to pass | 48 hours before a covenant, filing, renewal or legal finding ends | Do it, or let it lapse on purpose (`F39`) | The register that holds the date |
| 10 | Last night's work is missing | Jobs incomplete by 07:00 (`F06`, `F68`) | See which; data shows its age meanwhile | New |

The existing twelve: the kill switch, a live fill, an ungranted act and a
reconciliation break map to rows 3, 8 and 6. A persistent limit breach, an
uncomputable risk figure, a withheld sign-off, the outcome backlog and poor
calibration go to the digest. The cell, its reconciliation and the event fabric
do not run in Version A.

### 3.3 Objectives, indicators and error budgets

| Service, as the owner sees it | Indicator | Objective in Version A | Error budget a month |
|---|---|---|---|
| I can stop it | Synthetic stop request accepted within a minute | 99% [A] | 7 hours |
| I can approve | The check of the approval path, every five minutes | 99% [A] | 7 hours |
| It answers | 95% of pages under two seconds | 95% of days [A] | One day |
| Morning is ready | Nights complete by 07:00 | 28 of 30 [A] | Two nights |
| The record is whole | Daily verification of the chain | Every day | **None** |
| It can be restored | Age of the last good backup and of the last good restore | Under 24 hours; under 31 days | **None** |
| Simulated is labelled | Pages showing money without its kind | Zero | **None** |

The numbers are proposals. The first month measures and the owner then sets
them (`RG-25`). Rules: an objective with no measurement counts as missed. When a
budget is spent, the next merged change must repay it. When one with no budget
fails, writing stops. Recovery time and recovery point are one day and 24 hours
in Version A ([92](92-Disaster-Recovery.md)).

### 3.4 What is kept, and for how long

| Kind | Where in Version A | Kept |
|---|---|---|
| Log lines, structured, with a run id | The machine's journal | 30 days |
| About forty measures, one value a day or an hour | PostgreSQL, through [98](98-Performance-Metrics.md) | 13 months, then monthly values |
| Traces: one per deal case or job, slow or failed ones first | PostgreSQL | 14 days |
| Alerts and what was done | PostgreSQL | For good |
| Decisions, approvals, findings | The event chain, which is not telemetry | For good |

A log line never holds a secret, a document's text, a prompt or a personal
name. It holds identifiers that lead to the record. The library's OpenTelemetry
format is kept, so a store can be attached later without touching the code.

### 3.5 From detection to repair

| Item of the brief | Version A | Class |
|---|---|---|
| Automated incident detection | The ten rules above. No learned anomaly detector: there is no history to learn from | REPLACE |
| Predictive capacity planning | A straight line through 30 days of disk, memory, length of the night and spend. It warns in the digest when the line meets its limit within 30 days | ADD |
| Automated recovery | The service manager restarts a process three times with growing pauses, then stops and raises alert 1 or 10. No restart lifts the stop; today one does ([95](95-Mobile-Command-Center.md)). Other repairs follow [83](83-Self-Healing.md) | ADD |
| Database recovery | A restore into a second database, checked, then switched by the owner ([92](92-Disaster-Recovery.md)) | ADD |
| Configuration drift detection | The machine reports each night a hash of its image, settings, firewall and exits; a difference is alert 8. The daily workflow, 60 failures in 60 runs, is switched off until it can pass | REPLACE |
| Infrastructure optimization | Once a quarter: for each cost line, what would break if it were halved ([93](93-FinOps.md)) | KEEP |

### 3.6 One person, no rota

- **Severity has three steps**: stopped, today, digest. More steps are for
  teams.
- **Safe when idle.** With nobody looking for 14 days, the platform spends no
  more than its fixed costs and daily caps, sends nothing, approves nothing and
  loses nothing. This is tested, because `F84` is a matter of time.
- **One incident, one page**: what happened, what it cost, what would have
  caught it sooner, one change or none. It uses `ops.incident`
  ([97](97-Failure-Scenarios.md)).
- **Ten runbooks for ten alerts.** The other pages stay for the versions that
  need them and leave the index ([106](106-Repository-Structure.md)).

| Version | Observability |
|---|---|
| A | The above |
| B | The store returns, on the interface process's sign-in; one trace across three processes; alerts for each owned company's feeds |
| C | A second person and a rota, only when a customer has been promised hours |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.obs.alert-raised.v1` | `svc.obs.slo` | alert id, kind (1 to 10), subject, first seen, runbook, action already taken | the approvals inbox, the notifier |
| `evt.obs.budget-spent.v1` | `svc.obs.slo` | objective id, window, budget used, last change released | `svc.eng.factory`, the digest |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/obs/alerts` | Open alerts and the last 90 days | L1 | state, kind |
| `POST /v1/obs/alerts/{alert_id}/acknowledgement` | Say it was seen, what was done and whether it was useful | L1, owner only | note, useful |
| `GET /v1/obs/objectives` | Each objective, its value and the budget left | L1 | window |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `obs.objective` | id, service, indicator, target, window, budget_left, measured_at, state | `svc.obs.slo` | internal |
| `obs.alert` | id, kind, subject, first_seen, last_seen, acknowledged_at, action_taken, useful, incident_id | `svc.obs.slo` | internal |

## 5. Brief coverage

Section 37 asks: "Define SLOs, SLIs, error budgets, RTOs and RPOs." Section
3.3 does, with recovery figures by version in [92](92-Disaster-Recovery.md). It
also asks: "Use independently validated remediation procedures." A runbook step
that a machine may take needs a validator that did not write it
([83](83-Self-Healing.md)). The six operating items are in section 3.5. The
lifecycle, the tools and the release items are in
[84](84-Autonomous-SDLC.md).

## 6. Controls and authorization

Reading is `L1`. Muting an alert for up to seven days is `L3` and expires by
itself. Deleting one of the ten, raising the limit of ten or loosening an
objective without budget is the owner's, `L5` where a control depends on it. A
role cannot mute an alert about itself.

## 7. Cost and value

Log storage is inside the 7 dollar line of [87](87-Cloud-Infrastructure.md).
The outside watcher and notifier are the one new supplier, at an unknown price
[U] (`Q-365`). Not running the store saves its machine time and the work of
putting a sign-in before it. Value: fewer interruptions, and none missed. The
measure is the share of alerts marked useful. Below half for a month, rules are
removed until it recovers.

## 8. Validation

The library's tests exist and were not run here. No alert in section 3.2 has
been built and no objective has a measured value. To add:

- `an_alert_without_a_runbook_is_refused`
- `an_eleventh_kind_of_alert_is_refused`
- `an_objective_with_no_measurement_counts_as_missed`
- `a_check_red_for_seven_days_is_reported_as_a_broken_check`
- `a_silent_machine_is_reported_from_outside`
- `fourteen_idle_days_spend_only_fixed_costs_and_caps`
- `no_log_line_carries_a_planted_secret_or_document_text`

Each alert is fired once by a drill before it counts as existing (`RG-26`). The
first drill unplugs the heartbeat.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| The outside watcher itself stops | Silence reads as health | It sends one "still watching" line in the weekly digest; its absence is noticed |
| Too few alerts miss something slow | A drift found late | The digest shows trends; each incident asks what would have caught it |
| A notice tells a stranger too much | A leak on a lock screen | Kind and time only ([95](95-Mobile-Command-Center.md)) |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-365 | Which outside service receives the heartbeat and reaches the phone, at what price, and what does it learn about the platform? | Owner | Phase 1 |
| Q-366 | Which hours are quiet, and may anything other than alert 2 break them? | Owner | Phase 2 |
| Q-367 | Do the drift and branch-rule workflows stop now, or does the owner make them pass within a week? | Owner (`OD-11`, `Q-358`) | Phase 0 |
