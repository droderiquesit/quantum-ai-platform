# 83. Self-healing

> [Blueprint v4](README.md). Built today: supervisor and restart logic; healing blueprint in v14.0 §55; nothing deployed. Authority: known, reversible steps only.

## Ladder

| Step | Action | Alone? |
|---|---|---|
| 1 | Retry with a pause | Yes |
| 2 | Restart the process | Yes, three times an hour |
| 3 | Use the last good data, age shown | Yes |
| 4 | Switch source or model vendor from the tested list | Yes |
| 5 | Roll back the last release | Yes, within an hour of it |
| 6 | Restore data | Person |
| 7 | Anything not listed | Person |

```mermaid
flowchart TB
  A[Alert] --> K{Known signature?}
  K -->|no| S[Stop the affected part] --> P((Owner))
  K -->|yes| M{Money or authority<br/>involved?}
  M -->|yes| S
  M -->|no| R[Run tested step]
  R --> C{Healthy in 5 min?}
  C -->|yes| L[(Logged, counted)]
  C -->|no| S
```

A remedy counts as known after it has worked in a drill. Use independently validated remediation procedures: the drill is run by the reviewer role, not by the author.

## Capabilities asked for

| Capability | Version A |
|---|---|
| Automated incident detection | Five alerts ([91](91-Observability-SRE.md)) |
| Predictive capacity planning | Straight line on disk and spend |
| Automated recovery | Ladder above |
| Database recovery | Rebuild from the event log, drilled monthly |
| Configuration drift detection | Nightly compare of host and repository |
| Infrastructure optimization | Monthly cost look |

## Too much healing

A process restarted 40 times a day is ill, and self-healing hides it. Every automatic step counts against a weekly allowance of ten. Above it, the part is switched off and a defect opened. Healing also never touches the evidence: logs of the failed state are copied first.

## Company systems

For owned companies the platform detects and tells. It heals nothing there until a year of joint operation has passed and the company's manager agrees.

## Failure

The healer fails: it runs outside the main process and pings an outside uptime service. Silence of that ping is itself an alert to the phone.
