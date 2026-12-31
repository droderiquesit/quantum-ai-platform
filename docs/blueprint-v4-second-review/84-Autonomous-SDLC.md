# 84 — Autonomous SDLC

The life of one change, from request to measured effect, and who may let it
through. The judge is in [81](81-Autonomous-Testing.md), the authors in
[76](76-Autonomous-Engineering.md), repair of the running process in
[83](83-Self-Healing.md), pipeline cost in
[80](80-Architecture-Optimization.md).

## 1. Verdict

- **The gate is strong and nobody stands at it.** 24 checks are required and
  no review is. 293 pull requests were merged in four months, none with a
  recorded review, half of them open for under 27 minutes [V,
  [02](02-Existing-Architecture-Audit.md) 2.1]. Class `IMPROVE`, priority
  `P1`, Phase 13.
- **The separation asked for here was decided on 2026-12-10 and never
  applied.** Decisions 33.166 and 33.167, taken under the owner's delegation,
  give merging to a separate integrator with its own credential [V].
- **Green comes before autonomy.** Nothing is deployed. In December the
  default branch passed its own gate on 4 of 55 runs [V, 02].
- **One table of change classes decides the level.** A change takes the
  highest class of any path it touches. A path no class names is the owner's.
- **What should not be built:** traffic-split or blue-green release for one
  process, a promotion tool, a flag service, a second coding agent, or v14.0's
  "Silence means go" for loosening a protection. Silence is a refusal.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| The pull-request gate | `.github/workflows/ci.yml` | IMPLEMENTED, running | 24 jobs on a pull request, counted in the file. Code scanning runs only after the merge, by a recorded decision of 2026-10-12 [V] |
| Rules for the default branch | `.github/rulesets/`, `.github/CODEOWNERS` | DOCUMENTED; the review half is not applied | The daily check that looks for it has failed on all 61 runs [V, 02] |
| A boundary for agent changes | `scripts/agent-guard.mjs`, `scripts/agent-policy.json`, `.github/workflows/agent-boundary.yml` | IMPLEMENTED, TESTED | 24 protected path patterns. Of 47 merged pull requests visible in this clone, 2 touched one; the second changed a guard suite among 486 files, with no recorded review [V]. Red does not stop a merge: the check was red on five of the last six ([75](75-Autonomous-Evolution.md)) [V]. Making it required is `Q-358`. The policy's table of 13 roles has judged nothing: none of the 800 or so commits visible here declares one [V] |
| Changes waiting for a person | `docs/blueprint/lanes/` | DOCUMENTED | 102 patch files marked protected, and one release note listing 191 protected decisions [V]. An approval that covers 191 decisions is not an approval |
| The deployment gate; canary and revert for a request service | `.github/workflows/deploy.yml`; ADR 0452 (Accepted), ADR 0763 (Proposed) | IMPLEMENTED; the canary TESTED as text only | Refuses production on every trigger; signs and attests by digest. The canary's own suites say no controller has evaluated it [V] |
| Release checks and switches | `backend/crates/services/qip-release-assurance` | IMPLEMENTED, TESTED; run by hand as `qip release check` since 2026-12-30 | It blocks a release on an objective nobody measured. `release_gate` in `qip-observability` lets the same objective pass [V]. [91](91-Observability-SRE.md) sides with the first |

## 3. Design

### 3.1 One change

```mermaid
flowchart TB
    REQ["Request, acceptance and class"] --> BUILD["Built in isolation, default gates"]
    BUILD --> JUDGE{"Judge"}
    JUDGE -->|"refused, three times at most"| BUILD
    JUDGE -->|"L3"| MERGE["Release identity merges"]
    JUDGE -->|"L4: challenge record, owner notified"| MERGE
    JUDGE -->|"L5: the owner signs this change"| MERGE
    MERGE --> REL["Dry run, release, one day's watch"]
    REL -->|"unhealthy"| BACK["Previous digest, defect opened"]
    REL -->|"healthy"| EFFECT["Effect measured: kept, changed or removed"]
```

The author, the judge and the release identity are three principals, and none
holds another's credential (`BP4-D17`). The thirteen stages are in section 5.

### 3.2 Change classes

The class is computed from the diff; a lower label by the author is refused.
New behaviour lands switched off. Switching it on is a second act, as the owner
ruled on 2026-12-30 ([decision register](decision-register.md)).

| # | Class | Covers | Level | Let through by | Way back |
|---|---|---|---|---|---|
| 1 | Text and records | `docs/**`; a new decision record marked Proposed | L3 | Document gates | Revert |
| 2 | New tests | New files under `tests/`; new tests beside code | L3 | The judge, and a mutation that makes each one fail | Revert |
| 3 | Tests changed or removed | Any assertion, threshold or fixture outside class 11 | L4 | The judge shows old and new side by side; the reason is recorded | Revert |
| 4 | Ordinary code, same behaviour | Repairs and clean-up in any crate or the portal | L3 | The judge | Previous digest |
| 5 | Ordinary code, new behaviour | A new job, screen, public type or outside integration | L4 | The judge and the challenge record | Its switch, then previous digest |
| 6 | Data and prompts | Prompts, extraction rules, routing entries, source schemas | L3 if fixed cases score no worse; L4 if new | Evaluation sets ([82](82-Model-Evolution.md)) | Previous version, which is data |
| 7 | Database structure | `backend/migrations/` (proposed) | L4 | A restore that passed; add before remove ([105](105-Database-Design.md)) | None for data; removal waits one release |
| 8 | Dependencies | Manifests and lockfiles | L5 for a new package, by decision record; L4 for a version of an admitted one | Licence, advisories, origin, exact version (ADR 0109) | Previous lockfile |
| 9 | Infrastructure | `infrastructure/**` | L4 with the plan shown; L5 if it adds spend, access or an environment; production always L5 | The plan, and proof that a rule fires and admits | Previous configuration, applied |
| 10 | Money arithmetic | Valuation, coverage, cash flow, the books | L4 | The judge, the challenge record, and a replay of recorded cases in which every changed figure was predicted | Previous digest |
| 11 | Control code | Limits and what enforces them, authority, the stop, the record, the three paper layers, gates, workflows, agent rules, evaluation sets, and every test that guards one of these | L5 | The judge first, then the owner's signature on this change | The owner |

### 3.3 Which gates run when

| Runs | Gates | Why there |
|---|---|---|
| On every change | Format and lint; tests of the `CORE` crates ([106](106-Repository-Structure.md)), of those touched and of those that depend on them; boundary suites ([109](109-Testing-Strategy.md)); dependency policy; secret scan; agent boundary; rule citation | The answer depends on this change |
| When its paths are touched | Portal, landing, infrastructure, scripts, hooks, attestation check | The same, narrower |
| Nightly, on the default branch | The full set (`OD-09`); doctests; simulation and performance gates; release build; code scanning (`Q-373`); advisory, licence and vulnerability scans | The answer depends on the clock, a quiet machine or the outside world |
| Off until something is deployed | Image publishing on merge; the daily infrastructure comparison, which has not passed once in 60 runs [V, 02] | Phase 0 switches both off (`US-0.1.2.2`) |

A red night opens a defect and stops releases, not merges. No saving is
claimed: the budget is set after the first measured week.

### 3.4 Releasing one process

Two copies of a process that runs jobs do every job twice over one set of
books: "A singleton is never canaried by traffic" (ADR 0452) [V]. So the
canary of Version A is a rehearsal.

| Step | What happens | Stopped or undone when |
|---|---|---|
| Build once | The record holds the digest, the configuration's digest, the migrations and the change requests inside | A second build gives another digest |
| Dry run | Last night's jobs again, on a restored copy of the database, with recorded model answers | A difference that no change request predicted |
| Switch | Migrations that only add; the old process stopped between jobs, the new one started | The health check fails: previous digest |
| Watch | One full day of jobs | A job fails that passed the night before: previous digest. The books do not balance or the record chain breaks: previous digest, and the stop |

A rollback restores the program, not the data. Each job run carries its
release identifier ([96](96-Improvement-Scheduler.md)), so a bad write is
found and corrected by a new entry.

### 3.5 When an agent-written change may merge without the owner

An agent never merges its own change, in any version. ADR 0124, decision 2,
allows it today; this review recommends replacing it, which only the owner can
do. What may return is a merge by the release identity, for `L3` classes only,
while all six hold:

| # | Condition | Evidence | Today |
|---|---|---|---|
| 1 | The author's identity cannot merge, and the release identity cannot write code (`Q-358`) | The code host refuses it, in a test | Decided, not applied [V] |
| 2 | The judge caught 59 of 59 planted bad changes, or 92 of 93 | [81](81-Autonomous-Testing.md) | Not built |
| 3 | The default branch passed its own gate for 14 days running [A] | The pipeline's record | 4 of 55 runs in December [V] |
| 4 | A rollback drill succeeded in the last 31 days | `ops.drill`, by [83](83-Self-Healing.md) | Nothing is deployed to roll back |
| 5 | The class caused no escaped defect in the last 30 days | [77](77-Autonomous-Bug-Repair.md) | No record exists |
| 6 | A decision record amends ADR 0124 | Accepted by the owner | Not written |

Losing any of 2 to 5 returns the class to the owner the same day. Two escaped
defects from one class in 30 days, or one that reached money, a record or a
control, move it one step towards the owner [A]. Only the owner gives it back.

**Until all six hold, every release is the owner's**: one tap on one digest,
after the checks have run. Today none holds, so today that is every release.

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.eng.change-requested.v1` | `svc.eng.factory` | change_id, source, class, level, prediction | `svc.ctl.scheduler` |
| `evt.eng.change-merged.v1` | `svc.eng.factory` | change_id, commit, class, judge_run_id, approval_id, merged_by | `svc.obs.audit` |
| `evt.eng.release-completed.v1` | `svc.eng.factory` | release_id, digest, change_ids, differences seen in the dry run | `svc.obs.telemetry`, `svc.ctl.command` |
| `evt.eng.release-rolled-back.v1` | `svc.eng.factory` | release_id, trigger, minutes to restore, defect_id | The approvals inbox, `svc.eng.healing` |
| `evt.eng.class-tightened.v1` | `svc.eng.factory` | class, from, to, defect_ids | The approvals inbox, `svc.sec.authority` |

| Path | Purpose | Level | Fields |
|---|---|---|---|
| `POST /v1/eng/changes` | Open a change request | L2 | source, acceptance, prediction, paths; class and level out |
| `GET /v1/eng/changes/{id}` | One change with every gate, verdict and approval | L1 | — |
| `PUT /v1/eng/change-classes/{id}` | Change a row of 3.2 | L5 to loosen; automatic to tighten | level, paths, reason |
| `POST /v1/eng/releases` | Start a release | L4 | digest, change_ids |
| `POST /v1/eng/releases/{id}/rollback` | Return to the previous digest | L3 | trigger |
| `PUT /v1/eng/release-flags/{name}` | Turn one switch off or on | L3 off; L4 on; L5 on if it acts outside | state, reason |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `eng.change_class` | id, name, paths, level, changed_by_approval | `svc.eng.factory` | internal |
| `eng.change_request` | id, source_ref, class, level, author, acceptance_ref, predicted, measured, state, commit, judge_run_id, approval_id | `svc.eng.factory` | internal |
| `eng.release` | id, digest, config_digest, change_ids, migrations, started_at, ended_at, state, trigger, minutes_to_restore | `svc.eng.factory` | internal |
| `eng.release_flag` | name, state (off when created), acts_outside, change_id, review_on, set_by | `svc.eng.factory` | internal |

## 5. Brief coverage

| Design a complete development lifecycle | What happens | Done by | Ends when |
|---|---|---|---|
| DISCOVERY | A gap, a defect or the owner's line is recorded | [74](74-Capability-Expansion.md), [77](77-Autonomous-Bug-Repair.md) | It has a source and a count |
| RESEARCH | What exists is searched first: code, lessons, outside tools | [26](26-Institutional-Memory.md), [79](79-Technology-Intelligence.md) | "Build" beat "use what exists" |
| REQUIREMENTS | One page: who will use it, the number it moves, the acceptance test | A role that will not build it; the owner accepts | The test exists and fails |
| ARCHITECTURE | The class is computed; a decision record if a boundary moves | The architect role; the owner accepts records | The level is known |
| PLANNING | One packet a session, with paths and a budget | [76](76-Autonomous-Engineering.md), [96](96-Improvement-Scheduler.md) | The packet fits one page |
| DEVELOPMENT | Built in an isolated workspace | The author | The author's own gates pass |
| TESTING | Default gates, from a clean checkout | `svc.eng.quality` | A runner recorded the result |
| INDEPENDENT REVIEW | Private tests, weakening check, a second reader | The judge ([81](81-Autonomous-Testing.md)) | A verdict is on record |
| AUTHORIZATION | By the level in 3.2 | The class, the challenge record or the owner | The approval is bound to this commit |
| DEPLOYMENT | Section 3.4 | The release identity | The new digest runs |
| MONITORING | One full day of jobs, then as usual | [91](91-Observability-SRE.md), [83](83-Self-Healing.md) | No trigger fired |
| EVALUATION | Predicted against measured | [78](78-Autonomous-Feature-Development.md) | Kept, changed or removed |
| LEARNING | The estimate is scored; a cause seen three times becomes a lesson | `svc.know.memory` | The next estimate uses it |

| Evaluate | Verdict, from [100](100-Technology-Selection.md) | Why, for this platform |
|---|---|---|
| GitHub | KEEP | In place |
| GitHub Actions | KEEP, improve | In place; the pull-request path is too expensive |
| Claude Code | KEEP | The delivery engine; its cost is measured |
| OpenHands, SWE-agent | HOLD | A second coding agent means a second permission model and no measured gain |
| Kubernetes | HOLD | A control plane to operate. Deferred until several services need independent scaling |
| Terraform | KEEP | In place, pinned to 1.9.8 |
| Argo CD, Kargo | HOLD | Meaningful only once Kubernetes exists; promotion tooling for stages that do not exist |
| Feature flags | ADOPT | Typed configuration, and release flags in a table. No flag service |
| OpenTelemetry | KEEP | The wire format the telemetry drain already speaks |

| Implement architecture for | Design | Class and phase |
|---|---|---|
| Isolated development workspaces; Automated branch creation | One container a session, no secret inside; one branch per packet ([76](76-Autonomous-Engineering.md)) | KEEP |
| Automated testing; Continuous integration | The existing pipeline, split as in 3.3 | IMPROVE, Phase 0 |
| AI-supported peer review | A second reader with its own principal and context. Its word is input, never a vote | IMPROVE, Phase 13 |
| Canary deployment | A dry run in A; staging and a traffic share for the interface process in B | ADD, Phase 13 |
| Blue-green deployment | Only for the interface process, once it is separate | DEFER, Version B |
| Rollback | One step to the previous digest, drilled monthly | ADD, Phase 13 |

The list's other six items, objectives and error budgets are in
[91](91-Observability-SRE.md); recovery times are in [92](92-Disaster-Recovery.md).

## 6. Controls and authorization

Requests, builds and branches are L2. Merging an `L3` class while 3.5 holds,
rolling back and switching off are L3. Releasing, merging an `L4` class and
applying a migration are L4, the owner notified (`Q-16`). Changing control
code, a class, a private test or the release identity's rights is L5. If the
judge cannot run, nothing merges. If the class cannot be computed, it is class
11. An approval binds one commit. The three paper layers are not touched.

## 7. Cost and value

The unit is one merged change: about 104 job-minutes [V, 02], one judge run a
submission, and the owner's minutes on `L5` requests, the scarce input.
Runners are free while the repository is public (`R-20`); private, 104 × 0.006
= 0.62 dollars a run [E]. **Value hypothesis:** the owner reads fewer changes,
those that touch control code, and escaped defects do not rise. **Stop
condition:** they rise two months in a row; merging returns to the owner.

## 8. Validation

Nothing in section 3 is built. Tests that will hold it:

- `a_change_takes_the_highest_class_of_any_path_it_touches`
- `a_path_no_class_names_needs_the_owner`
- `the_author_identity_cannot_merge_and_the_release_identity_cannot_push_code`
- `an_approval_does_not_survive_a_later_push`
- `a_release_that_unbalances_the_books_returns_to_the_previous_digest_and_engages_the_stop`
- `a_dry_run_difference_nobody_predicted_blocks_the_release`

Mutations that must make a test fail: give a mixed diff its lowest class; let
an unmatched path default to class 4; drop the books check from 3.4. Phase 13
exits after a month of judged changes and one successful rollback drill.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| A large pull request hides a control change | It has happened: one guard suite among 486 files | Class is computed per file; class 11 is split out |
| The owner approves without reading (`F58`) | The last control is a habit | Few requests, one act each; `Q-321` |
| Red becomes normal again (`F70`) | The gate is ignored | Condition 3 counts days; a red night stops releases |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-320 | Does the owner suspend decision 2 of ADR 0124 until the six conditions hold, and accept a record that replaces it? | Owner | Phase 13 |
| Q-321 | In what order are the 191 waiting protected decisions read? The proposal is a few at a time, those the next release needs first | Owner | The first release |
