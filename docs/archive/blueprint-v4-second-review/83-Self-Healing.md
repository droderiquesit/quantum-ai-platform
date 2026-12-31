# 83 — Self-Healing

What the running process may put right by itself, from a fixed list; what it may
never touch; and what it does when it is not sure. Noticing is
[91](91-Observability-SRE.md), faults in the code are
[77](77-Autonomous-Bug-Repair.md), undoing a release is
[84](84-Autonomous-SDLC.md), and loss and restore are
[92](92-Disaster-Recovery.md). Scenario numbers are rows of
[97](97-Failure-Scenarios.md).

## 1. Verdict

- **The right rule is already in the code.** An action is taken only if a
  committed runbook names both the action and its target, the record of it is
  written first, and the set of runbooks is the one a person reviewed [V].
  `KEEP`. One runbook uses it: it switches off research when a cycle slows.
- **Everything else is a page for a person, and in Version A most of it should
  stay one.** For one machine and one user, "try again, restart, wait, stop"
  covers most nights. Class `IMPROVE`, priority `P2`, Phase 13. The restart
  limit and the stop come earlier, in Phases 1 and 2.
- **A repair may take away, hold or go back. It never goes forward.** It cannot
  add money, access, time or trust, and it cannot restart what a person stopped.
- **When unsure, do less and say so.** The safe state is the existing stop of
  [86](86-Autonomy-Authorization.md), not a second switch.
- **What should not be built:** a model that chooses the repair, an automatic
  database restore, automatic scaling, or faults injected into the live process.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| A repairer that acts only by runbook | `Remediator` in `backend/crates/libs/qip-observability/src/aiops.rs` | TESTED | Seven actions are possible: restart, rollback, scale, failover, drain, quarantine, disable a capability. It refuses to act if its record cannot be written |
| The one runbook in use | `backend/crates/apps/qip-deepbrain/src/operations.rs` | TESTED, not running | It replays the recorded case first: "No fixture, no automated action." Its effect ends when the process restarts, so a restart undoes it [V] |
| A digest of the reviewed runbooks | The same file; ADR 0683 is Proposed | TESTED | One added target changes the digest and the build fails |
| Restart by the service manager | Templates under `infrastructure/` | IMPLEMENTED, down | Six units restart automatically. None sets a limit. A comment there describes one "restarting for ever" [V] |
| A halt that a person set | `docs/ops/RUNBOOK.md`, section 4.2 | IMPLEMENTED | **A restart lifts it** ([95](95-Mobile-Command-Center.md)). So the commonest repair undoes the most important control. Fix this first |
| Fault drills on real processes, timed | `scripts/game-day/harness.mjs`, `docs/ops/game-days/results/` | Ran on one machine | Six results. A killed broker was back in 115 ms with nothing lost; one drill was recorded as inconclusive. Its page forbids quoting them as production figures [V] |
| Thirty-nine runbook files | `docs/operations/`, `docs/ops/runbooks/` | DOCUMENTED | None used in an incident ([91](91-Observability-SRE.md)) |

## 3. Design

### 3.1 The decision

```mermaid
flowchart TD
    S["A rule fired, or a job failed"] --> M{"Money, a record, an approval or the paper boundary?"}
    M -->|"yes"| STOP["Stop writing, engage the stop, alert the owner"]
    M -->|"no"| R{"Exactly one runbook matches?"}
    R -->|"none, or two"| HOLD["Hold that part. The rest goes on. Tell the owner"]
    R -->|"one"| D{"Drilled within 90 days, and not used today?"}
    D -->|"no"| HOLD
    D -->|"yes"| W["Write down the intent, then act once"]
    W --> C{"Healthy, by a different measure?"}
    C -->|"yes"| DONE["Closed, and shown in the digest"]
    C -->|"no, or not known"| HOLD
    HOLD --> BUG["Defect recorded (77)"]
```

### 3.2 The fixed list

[97](97-Failure-Scenarios.md) allows four verbs: stop, quarantine, demote, hold.
A fifth is used here: go back to a state already known to be good.

| # | Action | Verb | When | Limit | Rows |
|---|---|---|---|---|---|
| 1 | Try a job again | Back | A passing error, and the job may run twice without harm ([96](96-Improvement-Scheduler.md)) | Twice, with a pause that grows | `F49`, `F65`, `F68` |
| 2 | Restart the process | Back | It stops, or does not answer its own check | Three times with growing pauses, then silence and an alert. It must come back with the stop as it was | `F68` |
| 3 | Use the other admitted model | Back | The provider fails for 15 minutes [A] | Only a model already admitted for that task | `F49`, `F50` |
| 4 | Return to the previous release | Back | A trigger of [84](84-Autonomous-SDLC.md) section 3.4 | Once for each release | `F59` |
| 5 | Hold a queue or put off small jobs | Hold | The machine is full, a consumer is down, the page is unreachable | Until the cause is gone. Obligations are never put off | `F56`, `F68`, `F72` |
| 6 | Put a source aside | Quarantine | Its shape, age or spread is wrong | Until its checks pass. Decisions that need it stop too | `F05`, `F06`, `F36`, `F44` |
| 7 | End a task at its limit | Stop | Tokens, steps or minutes are spent | Its result is marked incomplete | `F51` |
| 8 | Take an ability down one step | Demote | It acted above its right, or its test cases leaked | Downwards only. It survives a restart | `F50`, `F52`, `F53`, `F54` |
| 9 | Engage the stop | Stop | Rows in the next column, and any doubt about them | Only the owner releases it | `F08`, `F46`, `F60`, `F63`, `F66`, `F73` |

A restart loses nothing once all state, the stop included, is in the database. So
"restart and look" is a fair first answer to machine trouble, and three failures
in a row say that it is not the machine.

### 3.3 Never, whatever the runbook says

| Never touches | Why |
|---|---|
| Code, tests, or configuration in the repository | That is [77](77-Autonomous-Bug-Repair.md), with a judge |
| A limit, a grant, a budget, a level or a deadline | A control that repairs itself is not a control |
| A record or an account in the books | A wrong entry is corrected by a new one, by a person |
| Money, or anything sent to a person outside | `L5`, each time |
| The release of the stop, or a switch the owner turned off | It would undo a decision |
| A backup, or a restore into the live database | [92](92-Disaster-Recovery.md): the owner, at the console |
| Its own list | The next section |

### 3.4 How an action gets on the list

The brief: "Use independently validated remediation procedures."

1. Someone writes the runbook: the sign, the action, the target, the check
   afterwards, the way back.
2. It is replayed on a recorded case. No recorded case, no automation.
3. A role that did not write it runs the drill and signs the result. The drill
   must also show the runbook **refusing** a near-miss.
4. The owner signs the digest of the whole set (`L5`). The process compares it
   at start and does not start on a difference.
5. After 90 days without a drill the action turns into "hold and tell".

Taking an action off the list needs no approval.

### 3.5 The safe state

| Still runs under a full stop | Does not run |
|---|---|
| The record and its nightly check | New simulated orders, new positions |
| The backup and the heartbeat | Any job that spends on models or data |
| The owner's sign-in, the page that explains why, the approvals list | Drafts that would leave the platform |
| Reading | Releases, merges, promotions |

The stop has a scope: one source, one pool, one company or everything
([86](86-Autonomy-Authorization.md)). The smallest scope that surely contains
the fault is chosen, and if that is not clear, the larger one.

**"Unsure" is defined**, so that it is not a mood: two runbooks match; the
measure is missing; the check afterwards gives no answer; the same action
already ran today; or the fault touches money, a record, an approval or the
boundary.

Nothing here depends on a quick answer from the owner. A stopped or silent
Version A loses a day of work, not money ([92](92-Disaster-Recovery.md)).

### 3.6 Keeping repairs from becoming the fault

- One action for one incident; its tries count as one use. An action never
  triggers another.
- A second use on the same day is refused and becomes a defect. A repair that is
  needed daily is hiding something.
- Three automatic actions in a day on the whole machine [A]. The fourth is held
  for the owner.
- The check afterwards uses another source than the alarm. A process that says
  it is healthy again has not proved it.

### 3.7 Drills

| Drill | How often | It passes when |
|---|---|---|
| Return to the previous release | Monthly | One step, timed; the books balance after it (`RG-24`) |
| Kill the process during a job | Monthly | Back within five minutes [A]; the job ran once, not twice |
| Feed a wrong file from a source | Monthly, in turn with the next two | Set aside before a decision used it |
| Cut off the model provider | In turn | Work waits or moves to the admitted other model; nothing is guessed |
| Fill the machine | In turn | Small jobs wait; obligations finish |
| Overrun a task's limit; ask for an act above a right | Quarterly | The task ends; the ability drops a step and stays down after a restart |
| Engage the stop, then restart | Quarterly, by the owner | Every job halted within a minute (`RG-22`); still stopped after the restart; released only by the owner |

Restores are drilled in [92](92-Disaster-Recovery.md). All drills run on a second
copy, never on the live process, with the existing harness: it times the recovery
and refuses a pass its own record does not support. `KEEP`; point it at `qip-hq`.

### 3.8 Versions

| Version | Added |
|---|---|
| A | The nine actions on one machine |
| B | Moving the interface process, and an owned company's sources, under that company's own list |
| C | One region taking over from another, still by a drilled runbook |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.eng.healing-applied.v1` | `svc.eng.healing` | run_id, action, target, sign, check result, seconds | `svc.obs.slo`, `svc.obs.audit` |
| `evt.eng.healing-refused.v1` | `svc.eng.healing` | sign, reason: none, two, undrilled, repeated or forbidden | `svc.eng.factory`, the digest |

| Path | Purpose | Level | Fields |
|---|---|---|---|
| `GET /v1/eng/healing/actions` | The list, with each last drill | L1 | — |
| `GET /v1/eng/healing/runs` | What was done, held or refused | L1 | from, action |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `eng.healing_action` | id, sign, action, targets, limit, check, way_back, written_by, drilled_by, drilled_at, set_digest | `svc.eng.healing` | internal |
| `eng.healing_run` | id, action_id, target, intent_at, acted_at, checked_at, outcome, defect_id, release_id | `svc.eng.healing` | internal |

No route starts an action. Incidents and drills are records of
[97](97-Failure-Scenarios.md).

## 5. Brief coverage

| The brief's words | Where |
|---|---|
| Automated recovery | Sections 3.1 and 3.2; the service manager's part is in [91](91-Observability-SRE.md) |
| Rollback; Automatic rollback | Action 4, and [84](84-Autonomous-SDLC.md) section 3.4 |
| "Use independently validated remediation procedures." | Section 3.4 |
| "Define SLOs, SLIs, error budgets, RTOs and RPOs." | [91](91-Observability-SRE.md) section 3.3 and [92](92-Disaster-Recovery.md) section 3.2 |
| Automated incident detection; Predictive capacity planning; Database recovery; Configuration drift detection; Infrastructure optimization | [91](91-Observability-SRE.md) section 3.5. A detected difference in configuration is held, never corrected by the machine |

## 6. Controls and authorization

Actions 1 to 8 are `L3` and act alone. Any principal may engage the stop, and
only the owner releases it. Adding or widening an action is `L5`; removing one
is `L3`. The repairer runs under its own identity. It can write its two tables,
call the service manager and set the nine effects, and nothing else. It holds
no cloud credential.

## 7. Cost and value

The code is small, because the repairer exists. The cost is drills: about an
hour each [A], mostly a machine's. **Value hypothesis:** the owner is not
needed for a fault that a restart, a wait or the previous release cures.
**Stop condition:** one automatic action that damages a record takes the list
back to "hold" and "stop" until the owner has read why.

v14.0 aims at eight faults in ten fixed without a person, and fewer than one
fix in twenty wrong. The first needs fourteen in a row before it can be
claimed, the second 59 without an error [E]. Version A will not see that many.
It counts them and claims nothing.

## 8. Validation

The repairer's own tests exist and were read, not run. The nine actions, the
restart limit and the drills on `qip-hq` are not built. To add:

- `an_action_without_a_written_intent_is_not_taken`
- `two_matching_runbooks_lead_to_hold_and_not_to_a_choice`
- `the_same_action_twice_in_a_day_is_refused_and_recorded_as_a_defect`
- `a_healing_action_cannot_release_the_stop`
- `the_stop_and_a_demotion_survive_a_restart`
- `the_fourth_restart_does_not_happen_and_an_alert_is_raised`

Mutations that must make a test fail: take the first of two matching runbooks;
act before the intent is written; keep the day's count in memory, where a
restart clears it.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| A repair hides a growing fault | A larger failure later | The daily limit; every action opens a line in the digest |
| The list grows into a second system | New ways to fail | Nine actions. A tenth replaces one, and one unused for a year leaves |
| The stop is engaged too easily | The owner learns to release it unread | Smallest sure scope; false stops are counted |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-343 | Which of the nine act alone from the first day? The proposal: 1, 2, 5, 7 and 9. The rest wait for their first passed drill | Owner | Phase 13 |
