# 94 — Development Efficiency

How one person changes this repository from a phone, and what each change costs.
The brief says: "I primarily develop using Claude Code cloud agents from my
mobile device." The delivery rules are in [84](84-Autonomous-SDLC.md), what the
pipeline runs in [80](80-Architecture-Optimization.md), and the budget in
[93](93-FinOps.md).

## 1. Verdict

- **Measure cost per merged change, not speed.** 293 changes were merged in
  four months and the income is zero. Faster is not what was missing.
- **First make the default branch green.** It failed 51 of 55 runs in December
  ([02](02-Existing-Architecture-Audit.md), section 2.1). The cause is
  structural. Since the owner's decision of 2026-10-12, taken to save ten
  minutes a run, code scanning waits for the merge [V: `ci.yml`]. A finding is
  first seen as a red branch. Class `IMPROVE`, priority `P0`, Phase 0.
- **The largest saving is a setting only the owner can change.** A fresh
  session opens with 117,072 tokens. The repository's own rules are about 7% of
  that [E]. Most of the rest is tools: 412 listed, two of them asked for by this
  repository [V]. `REMOVE` the connections development does not use, `P0`.
- **Keep the setup as built this week.** Twelve commands, a quick check, a
  handoff note and a pinned bootstrap are the right size. `KEEP`.
- **A private repository is affordable only with a smaller gate.** The two
  decisions belong together (section 3.5).
- **Do not add** another agent, a model cascade, a code index or a local
  model.

## 2. What exists today

All from `docs/claude/CLOUD_SESSIONS.md`, measured on 2026-12-30, or counted in
the tree for this review [V].

| Thing | State | Note |
|---|---|---|
| Standing instructions, 33,626 bytes, halved that day | IN USE | One rule of 31,766 bytes now loads only with its files |
| Thirteen roles and twenty skills, twelve of them typed only; two subagents at most | IN USE | Their descriptions are about 3,400 bytes, so roles are not where the tokens go. A role starts at about 20,000 tokens, the general agent at about 84,000 |
| Bootstrap: toolchain, crates, test runner, Terraform, each checked by digest | IN USE | 8 to 12 seconds in a fresh container |
| A quick check that prints evidence lines and names what it skipped | IN USE | `scripts/validate.sh`, 333 lines |
| Typed commands from a phone | IMPLEMENTED | "The first use from a phone is the first live run" |
| The gate on a pull request | IN USE | 16 to 17 minutes, about 104 job-minutes. 21 of 331 suites reference no crate and 203 read source as text ([80](80-Architecture-Optimization.md)) |
| One suite of 957 seconds in a debug build | IN USE | `manifest_wiring` walks the deployments again for every row of an allow-list |
| Sessions stopped by the vendor's limit twice in one day | — | Commit `5ab680f8` |

## 3. Design

### 3.1 The path of one change

```mermaid
flowchart TB
    PH["Phone: one command, one story"] --> S["Cloud session: opening context, small"]
    S --> Q["Quick check: gates the change touches"]
    Q -->|"red three times"| STOP["Stop, write the handoff note"]
    Q -->|"green"| PR["Pull request: core and boundary suites"]
    PR --> J{"Judge, and the owner where protected"}
    J -->|"yes"| M["Merged: the same gate, nothing new"]
    M --> N["Night: everything else"]
    N -->|"red"| B["First job of the next session"]
    S --> R["Record: tokens, minutes, result"]
    M --> R
```

1. **One story a session**, and it ends with five lines and a record.
2. **The gate before the merge and after it are the same.** A check that can
   only fail afterwards is moved forward or becomes a nightly report (`Q-373`).
3. **A red night comes first.** Its repair is the next session's first story.
   Releases wait for it and merges do not ([84](84-Autonomous-SDLC.md)).
4. **Every crate is open to work**, and a change runs the tests of what it
   touches. The class of a crate decides only what else runs that day
   ([80](80-Architecture-Optimization.md)).

### 3.2 What a session costs

Prices are the list prices of `R-25` and the caching terms of `R-26`. The
sessions run on a subscription whose price is unknown (`R-43`), so this is a
yardstick and not a bill [E].

| Item | Balanced tier | Large tier |
|---|---|---|
| Opening context, once, uncached | 0.23 dollars | 0.47 |
| Reading it again on every turn, cached | 0.023 | 0.047 |
| 100 turns of that [A] | 2.34 | 4.68 |
| Two measured days of sessions, 575 million tokens of which 94.7% cache reads: the cache reads alone | 109 | 218 |
| One full run of the gate, if it were billed (`R-20`) | 0.62 | 0.62 |

Two days at list price are more than the month's build ceiling of 100 dollars
([93](93-FinOps.md)). The subscription hides that, and a change in its limits
would reveal it. Halving the opening context halves the second and third rows.

### 3.3 Choosing a model

**One capable model at a lower effort, before any cascade.** A cache belongs to
one model, so switching gives the reuse away (`R-26`). A small model does a broad
look-up, as today. The large one is for architecture, an incident and protected
code. Reviewers keep models of their own, so that their errors differ.

### 3.4 When not to use an agent

- A one-line change the owner can make in the code host's editor.
- Anything without a check that could fail. Write the check first.
- A judgement about money, law or a person, or a fourth attempt after three
  failures. The task is wrong, not the wording.
- Reading a deal, a bank figure or a mail. A session works in a public
  repository and may hold outside connections
  ([89](89-Security-Architecture.md)).

### 3.5 The price of a private repository

| | Today's gate | A gate a quarter the size [A] |
|---|---|---|
| Job-minutes a run | 104 | 26 |
| Runs inside the free allowance of 12 dollars | 19 | 77 |
| Runs inside the 18 dollars of the paid individual plan | 29 | 115 |
| 73 merges a month, the recent rate, one run each | 46 dollars | 11 dollars |

Each merge runs the gate again on the default branch, and each correction
once more, so double these figures before believing them [E]. Lost on both
plans: hosted code scanning. Rules on the branch need a paid plan (`R-20`).
Recommendation: cut the gate first, then go private on the individual paid
plan. If the identifiers or the templates cannot wait, go private first and
accept a month over the allowance (`OD-10`).

### 3.6 Caches

| Cache | State | Do |
|---|---|---|
| Pipeline: Rust build cache. Session: crates and tools | In use | `KEEP`. The owner can put the second set in the environment's image |
| A built target directory in that image | Absent; this checkout's is 6.7 GB [V] | `RESEARCH`: measure the first build with and without (`Q-372`) |
| The slowest suite | 957 seconds, one repeated walk | `IMPROVE`, `P0`: walk once, check every row |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.eng.build-session-closed.v1` | `svc.eng.factory` | session id, story, tokens by kind, job-minutes, result (merged, handed over, abandoned) | `svc.acct.finops`, `svc.obs.slo` |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/eng/build-sessions` | Sessions with cost and result; the median cost of a merged change | L1 | month |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `eng.build_session` | id, story_ref, branch, model_tier, opened_at, closed_at, opening_tokens, cache_read_tokens, output_tokens, job_minutes, owner_minutes, result | `svc.eng.factory` | internal |

Filled from `scripts/session-usage.sh` and the pipeline's record. No transcript
is stored.

## 5. Brief coverage

### 5.1 Goals

| Goal | How |
|---|---|
| Low token consumption; Fast development | Section 3.2; fewer connected tools; a quick check in the session, a small gate before the merge |
| Minimal manual intervention | One command starts a story; the owner answers only for protected paths |
| Persistent repository configuration; Cross-session continuity | Files in the tree; the handoff note, checked against the tree on resuming |
| Automated validation; Economical AI model selection | `validate.sh`, the gate, the night; section 3.3 |

### 5.2 Tools, with the verdicts of [100](100-Technology-Selection.md)

| Tool | Verdict | Reason |
|---|---|---|
| RTK | HOLD | It folds the `test result:` lines the rules require to be quoted, and approves its own rewrites |
| Context Mode | HOLD | No measured gain; it runs code where the guard cannot see it |
| Serena | HOLD | About 3 GB, 74 packages, 8.9 to 16.8 seconds for a look-up |
| Context7; Playwright; ccusage; GitHub Actions | KEEP | Library questions, never code; behaviour a person would notice; usage on demand, through `scripts/session-usage.sh`; the smaller path |
| Semgrep | ASSESS | Only for a class of defect the present scanners both miss; again if code scanning is lost |
| Lefthook | HOLD | The agent hooks and `scripts/validate.sh` already gate |

### 5.3 Files

| File | Today | Change |
|---|---|---|
| CLAUDE.md | 99 lines | Keep under 100. One line per rule, with a link |
| .claude/settings.json | Limits, denials, hooks | Deny the connected tools by name, once `Q-357` is answered |
| .claude/agents/; .claude/skills/ | Thirteen roles, twenty skills | Three more commands, below. Drop a role no session used in a quarter |
| .claude/hooks/; scripts/bootstrap-cloud.sh | Guard, format, session start; pinned tools | Keep. The guard is a control: the owner approves changes |
| scripts/validate.sh | Works | Add the crate classes, so that it names the tests left for the night |

"Verify current cloud compatibility." Checked by the repository on 2026-12-30:
instructions, rules, roles, skills, hooks and the documentation server load. The
`allow` list, plugin marketplaces, telemetry export and the temporary-directory
setting do not. Not checked: whether effort is honoured.

### 5.4 Commands

| Command | Where it runs | State |
|---|---|---|
| `/build` `/feature` `/bugfix` `/test` `/security` `/optimize` `/architecture` `/resume-work` | A session | Exist |
| `/review` | A session | The tool's own; a project command would hide it |
| `/status` | A session | Exists as `/mobile-status`, five lines |
| `/research` `/evolve` | A session | Add. The first may read the web and cannot push; the second drafts one proposal for [75](75-Autonomous-Evolution.md) |
| `/health` | Both | Add: open alerts, last night, last restore |
| `/cost` `/risk` `/portfolio` `/accounts` `/data` `/agents` | The command center's search bar | A stored view. No session, no model, no tokens |
| `/acquisitions` `/deals` `/valuation` `/financing` `/investors` `/lenders` `/companies` `/operations` | The same | The same. Refused in a session, with this reason |

Fourteen of the twenty-seven are questions about the business. A database answers
them for nothing, and private figures stay out of a session.

## 6. Controls and authorization

Starting a session is `L2` inside the build ceiling. A merge follows
[84](84-Autonomous-SDLC.md). No command merges, deploys, spends or approves. The
guard hook, the settings and the gate scripts are protected paths and `L5`. When
the month's build ceiling is reached, no new session starts.

## 7. Cost and value

The build line is 100 dollars of the 250. At list prices, 3 to 6 dollars of
tokens and 0.62 of runner for each change, it would buy 15 to 28 changes a
month [E], against 73 today. That is enough for Version A if they are the right
ones. Stop condition: two months in which the cost of a merged change rises
while no phase exits.

## 8. Validation

The setup exists and was measured by the repository. The smaller gate and the
record of section 4 have not been built. To add:

- `the_gate_before_and_after_a_merge_runs_the_same_checks`
- `a_change_to_a_dormant_crate_runs_that_crates_own_tests`
- `an_enterprise_command_typed_in_a_session_is_refused_with_a_reason`
- `a_closed_session_leaves_a_record_with_its_tokens`

Measures: fitness functions 5 and 6 of [80](80-Architecture-Optimization.md), and
the median cost of a merged change. Targets [A]: half of 117,072 tokens, a
quarter of 104 job-minutes, a green default branch for 14 days.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| One vendor's sessions carry all delivery | A limit or a price change stops work | Handoff notes; a full clone; the platform keeps running without sessions |
| A smaller gate lets a defect through | It is found at night | Boundary suites never leave the gate; a red night is the next day's first job |
| Cost per change is gamed with tiny changes | More overhead, better number | Read it with phases exited |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-372 | How long is the first build in a fresh session, and does a cached target directory repay its size? | The Phase 0 session, by measurement | Phase 0 |
| Q-373 | Does code scanning move before the merge, become a nightly report, or end with the move to private? | Owner, with `OD-10` | Phase 0 |
