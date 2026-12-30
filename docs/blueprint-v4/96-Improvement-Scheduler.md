# 96 — Improvement Scheduler

The clock, the queue and the weekly plan: what starts work here, in which order,
and what never starts by itself. How a gap is scored is
[74](74-Capability-Expansion.md), how a change is made is
[76](76-Autonomous-Engineering.md), and the phases are
[107](107-Implementation-Roadmap.md).

## 1. Verdict

- **The machine's time is not scarce. The owner's is.** The schedule is built
  around one page on Monday, not around filling idle hours. Class `ADD`,
  priority `P1`, Phase 1.
- **A timer without a reader is worth nothing.** Two of the three daily checks
  here have failed on every run, 61 and 60 times, and the runs went on [V,
  [02](02-Existing-Architecture-Audit.md) 2.1].
- **Of the brief's 31 recurring tasks, thirteen run as asked, ten run when
  something happens, and eight run less often.** Section 5 decides each one.
- **Protection never waits for a clock.** A limit is checked when money is
  spent. If the scheduler dies, the platform is idle and safe.
- **What should not be built:** a workflow engine, a second queue, an agent that
  plans its own week, or work invented to use up a budget.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| Three daily checks | `rules.yml`, `drift.yml`, `codeql-analysis.yml` in `.github/workflows/` | IN USE | The first two have never passed. Whether the third's daily runs pass was not checked [U] |
| The decision cycle's own timer | `backend/crates/apps/qip-deepbrain/src/config.rs` | TESTED, down | Every five minutes. A cycle that takes longer is reported and the next starts at once [V]. Version A needs one a night (`Q-53`) |
| A ranked queue with a budget | `ResearchQueue` in `backend/crates/services/qip-expansion/src/curriculum.rs` | TESTED, down | Marks what fits the budget, puts off the rest by name, refuses at 1,024 entries [V]. It runs nothing itself. `KEEP` the rule |
| A job table, a record of missed runs, a weekly plan | — | Absent | Searched in `backend`, `scripts`, `.github` and the operations documents [V]. Two providers, for training and for quantum jobs, keep a list in memory |

## 3. Design

### 3.1 One table, one loop

```mermaid
flowchart LR
    T["Its time has come"] --> Q[("Jobs: one row for each name and period")]
    E["Something happened"] --> Q
    P["The owner or an open case asks"] --> Q
    Q --> G{"Stop off, budget left, week signed if needed?"}
    G -->|"no"| N["Recorded as refused or put off, with the reason"]
    G -->|"yes"| R["One worker locks the row and runs it to its ceiling"]
    R --> O{"Finished?"}
    O -->|"yes"| D["Result, dollars, minutes, release"]
    O -->|"no, and safe to run twice"| Q
    O -->|"no, and not safe"| F["Failed: today screen, or an alert"]
```

A worker takes a job by locking its row, so no two hold the same one, and a
worker that dies lets go. That is enough for some forty jobs [A]; workflow
engines are judged in [100](100-Technology-Selection.md). It waits for `OD-19`.
If that is declined, the rows live on the journal and one process takes jobs.

### 3.2 What a job must state

| Field | Rule |
|---|---|
| Name and period | Unique together. Asked twice, it runs once |
| Purpose | A duty it meets or a number it moves. Neither: it is not admitted |
| Ceiling | Dollars, tokens and minutes. At the ceiling it ends (`F51`) |
| Safe to run twice? | If not, it is never retried by software |
| If missed | Run late, skip, or ask the owner |
| Reader | Who reads the result. Unread for a month, it runs half as often. Unread for a quarter, it leaves the list |

### 3.3 The order

| Rank | Work | Paid from | When money or time is short |
|---|---|---|---|
| 1 | Obligations, a closed list: backup and its check, the chain, reconciliation, known flaws, dates in the registers | Needs no model | Never put off |
| 2 | What the owner asked for; open cases with a date | Runtime models, 75 dollars a month | Waits for tomorrow's cap |
| 3 | Evidence: the paper cycle, forecasts that have come due, evaluations | The same line | Put off, and recorded |
| 4 | Improvement: the two works of the signed week | The build line, 100 dollars | Does not start |

Within a rank the nearest date goes first. One heavy job runs at a time. If the
night's work is not done by 07:00, an alert says so ([91](91-Observability-SRE.md)).

### 3.4 The week

- **Ranking.** [74](74-Capability-Expansion.md) gives each candidate a net value.
  A queue needs value for what is used up: `rank = score ÷ (B + h × W)`, the money
  to build plus the owner's hours at their price. In that document's example the
  scores are close, 176 and 195. Ranked this way they are 0.40 and 1.44: the
  plain cash alarm is worth over three times the mail reader.
- **The reserve.** A fifth of the build line, 20 dollars a month, is offered only
  to work that lowers a risk or a cost (`Q-347`). If nothing qualifies, it is not
  spent. Money left over is not a reason to start something.
- **The page.** Ten lines: what finished and what it changed; what is due; at
  most two works; at most one experiment; the ceiling, about 23 dollars; what was
  left out, and why. The owner signs it.
- **No signature, no improvement.** Ranks 1 to 3 go on. Rank 4 does not start.
  Silence is a refusal here, as in [84](84-Autonomous-SDLC.md).

### 3.5 A clock or an event

The brief: "Use event-driven execution when more economical."

- **An event, when a model has to look.** One look by a mid-size model costs
  about 6.5 cents [E: 20,000 tokens in and 2,500 out, `R-25`]. Every hour, that
  is 47 dollars a month of a 75 dollar line. At 25 failures a month [A] it is
  about 1.60. So no model is ever started by an hourly clock.
- **A clock, when silence is the signal.** A backup that did not run sends no
  event. Also when the look is a query on a machine already paid for.
- **One sweep a night**, because events get lost. It compares the day's records
  with the jobs that should have followed.

### 3.6 Idle, and what never starts by itself

An idle machine costs what a busy one costs. Idle time is used only for work on
the list that is already paid for, reversible and silent: replaying old
decisions, or checking old files against their hashes. Otherwise it rests.

| Never starts by itself | What must come first |
|---|---|
| A feature, an experiment, a technology trial | The signed week |
| A new source, account or subscription; a cap raised; a switch turned on; a message sent outside | The owner, for that one thing |
| A strategy or experiment that was stopped | A new proposal, counted as a new trial |
| A job invented by a job | A person adds it to the list |
| Anything while the stop is engaged, except the backup, the chain check and the heartbeat | The owner's release |

### 3.7 When it stops

Nothing that protects money runs on this clock. Limits hold when money is spent,
approvals lapse by their own date, and an outside watcher reports silence after
30 minutes. After a restart each missed obligation and intake runs once for the
whole gap, and old letters are skipped. Daily caps stay daily, so three missed
days cannot spend three days' money in an hour.

### 3.8 File or records (`Q-68`)

**Recommendation: records, but not on the first day of Phase 1.** Until four weeks
in a row were planned and signed from the records, the file stays the truth. It
should move because the repository is public (`OD-10`), later stories will name
deals, and a file cannot show what a story cost.

### 3.9 Versions

**A**: one process, one table, one signed week. **B**: several workers, and a list,
a budget and a signed week for each owned company. **C**: one table for each region,
which works on inside its own list and budget when the centre is away (ADR 0008).

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.ctl.job-finished.v1` | `svc.ctl.scheduler` | job, period, outcome, dollars, minutes, release_id | `svc.acct.finops`, `svc.obs.slo` |
| `evt.ctl.job-missed.v1` | `svc.ctl.scheduler` | job, period, reason, what was done | `svc.obs.slo`, the weekly letter |
| `evt.ctl.week-planned.v1` | `svc.ctl.scheduler` | week, items, ceiling, left out, approval_id | `svc.eng.factory`, `svc.obs.audit` |
| `evt.ctl.phase-changed.v1` | `svc.ctl.scheduler` | phase, from, to, evidence refs, approval_id | `svc.eng.factory`, `svc.obs.audit` |

| Path | Purpose | Level | Fields |
|---|---|---|---|
| `GET /v1/ctl/schedules` | The list: when, reader, last result | L1 | — |
| `PUT /v1/ctl/schedules/{name}` | Change one job | L3 if rarer or cheaper; the owner if new, dearer or more often | fields of 3.2 |
| `GET /v1/ctl/jobs` | Waiting, running, finished, missed, refused | L1 | state, day |
| `POST /v1/ctl/jobs/{id}/cancel` | End one job | Any principal; an obligation: the owner | reason |
| `GET /v1/ctl/week` | The page | L1 | week |
| `POST /v1/ctl/week/approval` | Sign it | The owner | signature |
| `GET /v1/ctl/backlog` | Stories with rank, state and cost | L1 | phase, state |
| `POST /v1/ctl/backlog` | Propose a story | L2 | story, acceptance, evidence_ref |
| `POST /v1/ctl/phases/{id}/state` | Record that a phase was entered or left | The owner | evidence refs |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `ctl.schedule` | name, purpose, trigger, ceiling, safe_twice, if_missed, reader, last_read_at, enabled | `svc.ctl.scheduler` | internal |
| `ctl.job` | id, name, period, rank, due_at, state, reason | `svc.ctl.scheduler` | internal |
| `ctl.job_run` | id, job_id, attempt, started_at, ended_at, outcome, usd, minutes, release_id | `svc.ctl.scheduler` | internal |
| `ctl.week_plan` | week, items, ceiling_usd, left_out, approval_id | `svc.ctl.scheduler` | confidential |
| `ctl.backlog_item` | id, level, parent_id, phase, story, acceptance, rank, state, usd, owner_minutes | `svc.ctl.scheduler` | confidential |
| `ctl.phase` | id, state, entered_at, left_at, evidence, step | `svc.ctl.scheduler` | internal |

## 5. Brief coverage

| The brief asks | As asked? | In this design | Phase |
|---|---|---|---|
| Continuously: Monitor platform health; Detect operational failures | Yes | A heartbeat each minute, read from outside ([91](91-Observability-SRE.md)); a job that fails, or does not end | 1 |
| Monitor financial exposure; Monitor information streams | Event | When a balance, a price or a deal changes ([42](42-Financial-Risk.md)); when data arrives, and at night for what did not | 10; 3 |
| Detect model drift | Less | Weekly, once outcomes are known. The third signal is `Q-179` | 14 |
| Enforce resource limits | Yes | At every charge, and not by this scheduler | 1 |
| Hourly: Evaluate failures | Event | At the failure, by rule. Grouped weekly | 1 |
| Assess data freshness; Validate reconciliation | Event | When a value is read; after each import. Both again each night | 3; 10 |
| Identify performance bottlenecks | Less | Weekly: the length of the night, the slowest pages | 1 |
| Daily: Evaluate model performance | Less | Weekly on real tasks. The full set each quarter ([82](82-Model-Evolution.md)) | 14 |
| Evaluate investment strategies; Review operating expenses | Yes | In the nightly paper cycle, judged at their horizon and not by the day; against the caps | 12; 1 |
| Discover businesses for sale; Discover financing opportunities | Event | When a listing arrives by mail; when a deal needs money. Lender profiles lapse after 90 days | 3; 7 |
| Evaluate new technologies; Generate executive summaries | Less | Five lines a week, with known flaws checked daily ([79](79-Technology-Intelligence.md)); a weekly letter, beside a Today screen that is always current ([95](95-Mobile-Command-Center.md)) | 13; 1 |
| Weekly: Run controlled experiments; Benchmark new models | Event | When the owner accepts one, and it ends on its own date; when there is a candidate | 8; 14 |
| Review technical debt | Yes | Nine fitness functions ([80](80-Architecture-Optimization.md)) | 0 |
| Review acquisition opportunities; Evaluate portfolio companies; Review business development opportunities | Yes | The shortlist on Monday's page; one page for each company; one card ([70](70-Business-Creation.md)) | 3; 18; 8 |
| Assess capital allocation | Less | Monthly after the close, or when a proposal arrives | 6 |
| Monthly: Conduct architecture reviews; Evaluate platform evolution | Less | Each quarter: also when a fitness function breaks; against a frozen copy ([75](75-Autonomous-Evolution.md)) | 0; 13 |
| Evaluate financial sustainability; Assess portfolio company transformations | Yes | Runway and the stop rules of [97](97-Failure-Scenarios.md) 3.3; each initiative against its first baseline | 1; 19 |
| Review technology adoption | Event | 30, 60 and 180 days after each adoption | 13 |
| Review identities and account permissions; Validate disaster recovery | Yes | Accounts against the providers, and access rights each quarter; a full restore, and a light check each night ([92](92-Disaster-Recovery.md)) | 2; 1 |

## 6. Controls and authorization

A job on the list, inside its ceiling, runs at `L3`. Signing the week, adding a
job, raising a ceiling, changing the reserve and leaving a phase are the owner's.
The scheduler has its own identity. It starts what is on the list and writes
`ctl`. It cannot approve, raise a limit or read a document, and it reads the stop
before each job.

## 7. Cost and value

The scheduler is a loop inside `qip-hq` and adds no bill. What it starts is
bounded by [93](93-FinOps.md). The unit is one finished item. The measure owned
here is **owner-hours for each finished item**: the time in `ctl.view_use` and
`acct.owner_time` over the items still in use after 30 days. Today unknown [U].
**Value hypothesis:** less started and more finished, against 1,459 rows built and
none running. **Stop condition:** after four unsigned Mondays the page is no
longer sent, and rank 4 rests until the owner asks.

## 8. Validation

Nothing here is built. It works when:

- `a_job_asked_for_twice_in_one_period_runs_once`
- `a_worker_that_dies_releases_its_job`
- `a_restart_after_three_days_runs_each_obligation_once_and_starts_no_burst`
- `no_improvement_starts_in_an_unsigned_week`
- `every_limit_holds_while_the_scheduler_is_stopped`
- `a_job_over_its_ceiling_is_ended_and_the_refusal_is_a_record`

Mutations that must make a test fail: drop the unique name and period; read a
missing signature as consent; let ordinary work spend the reserve. The quarterly
review also records which step of [01](01-Platform-Mission.md) has been reached.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| Everything is called an obligation | The order means nothing | A closed list. The owner adds to it |
| The page is signed unread (`F58`) | The control is a habit | Ten lines, and what was left out is one of them |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-346 | In which time zone does the night end at 07:00, and on which day is the week signed? A period is a date, so a change of the clocks cannot run a night twice | Owner | Phase 1 |
| Q-347 | Is a fifth of the build line the right reserve for risk and cost work? The proposal is to start with it and look again after a quarter | Owner | Phase 1 |
