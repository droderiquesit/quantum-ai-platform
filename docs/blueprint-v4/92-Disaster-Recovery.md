# 92. Disaster recovery

> [Blueprint v4](README.md). Built today: six local drills; central plane keeps nothing durable; never restored for real. Authority: restore started by a person.

## What must survive

| Thing | Loss allowed | Back within | Copy |
|---|---|---|---|
| Event log and books | 1 hour | 24 hours | Hourly, second provider, cannot be deleted by the host |
| Deal files | 1 day | 3 days | Daily, encrypted |
| Secrets | None | 1 day | Reissued, not copied; list of accounts on paper |
| Code | None | Hours | GitHub and a weekly mirror |
| Raw feeds | A week | Weeks | Fetched again |
| Models | n/a | Hours | Rented |

Maximum tolerable disruption: seven days in normal times, one day during a closing, and hours for the payroll of an owned company, whose own systems must therefore not depend on this platform.

## Restore drill, monthly, 30 minutes

```mermaid
flowchart LR
  N[New empty host] --> C[Code from mirror]
  C --> D[Data from backup]
  D --> R[Replay the log]
  R --> V{Chain valid,<br/>books balance,<br/>last deal opens?}
  V -->|yes| T[Time recorded,<br/>host deleted]
  V -->|no| F[Defect, top priority]
```

An agent may run it, and the owner opens the last deal to confirm. **A backup is a hope until it has been restored.**

## Events

| Event | Answer |
|---|---|
| Host lost | Drill, for real |
| Provider closes the account | Second provider holds data; other host |
| Bad data written for days | Replay to the day before, corrected entries added |
| Ransom attack | Copies that cannot be deleted; rebuild, do not pay |
| Model vendor gone | Second vendor; tested yearly for 72 hours |
| GitHub account locked | Mirror |
| **Owner unavailable** | Letter below |

## The letter

The only person who can approve is also the only one who knows. A sealed letter with a trusted person says: what exists, what must be paid, whom to call, how to stop everything, where the recovery codes are. After 14 days without an owner sign-in the platform stops spending and sends only reminders. Any purchase of a company adds: who can sign payroll. Lenders usually ask for life insurance; it answers part of the question.

## Failure

The encryption key is lost with the host. It is kept by the owner in two places, neither of them the host, and tested in the drill.
