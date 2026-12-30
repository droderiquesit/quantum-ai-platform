# 77 — Autonomous Bug Repair

From a failure to a verified fix, and what is remembered afterwards. This is
about faults in the code. A process that has fallen over is
[83](83-Self-Healing.md), an incident is [97](97-Failure-Scenarios.md), the
judge that accepts the fix is [81](81-Autonomous-Testing.md), and the way out
to a release is [84](84-Autonomous-SDLC.md).

## 1. Verdict

- **The method is already written down and is right: reproduce first, find the
  cause, prove the fix by undoing it.** What is missing is memory. No list of
  defects exists anywhere in the repository [V]. Past failures sit in commit
  messages, decision records and comments, where nobody can count them.
- **So the first deliverable is a table, not an agent.** One row for each
  defect, searched before any repair starts. Class `ADD`, priority `P1`,
  Phase 13, and useful from its first day without any automation.
- **The loudest signal is ignored today.** The default branch failed its own
  gate on 51 of 55 runs in December, code scanning being the usual cause [V,
  [02](02-Existing-Architecture-Audit.md) 2.1]. That is defect number one, and
  where the scan runs is `Q-373`.
- **Three attempts, then stop.** The last good version comes back, the part
  stays off, and the owner gets what was ruled out.
- **What should not be built:** repair without a reproduction, a retry that
  hides a fault, a repair and a feature in one change, or v14.0's claim that
  "eight in ten faults are fixed without a person" before there are enough
  faults to count.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| The repair procedure | `.claude/skills/bugfix/SKILL.md` | DOCUMENTED, started by hand | Failing test first, cause and not symptom, undo the fix to see the test fail. `KEEP` |
| The diagnosis procedure | `.claude/skills/incident-diagnosis/SKILL.md` | DOCUMENTED | "Never guess at a fix and push it." A flake "is not a root cause". `KEEP` |
| A case replayed before an automatic act | `ReplayFixture` in `backend/crates/apps/qip-deepbrain/src/operations.rs` | TESTED | "No fixture, no automated action." It shows that a runbook would have worked on the recorded case |
| Memory of what an act did | `backend/crates/services/qip-agency/src/memory.rs` | TESTED, in memory only | Refuses a record without a prediction, an observation and a no-act comparison. About acts on the world, not faults in code |
| Unstable tests | History: merges named for two performance flakes | Operating | They happen here [V]. They are fixed one at a time and not counted |
| A defect record, a search over past defects, a limit on attempts | — | Absent after a search of `backend`, `scripts`, `.github`, `.claude` and `docs` [V] | |

## 3. Design

### 3.1 The life of a defect

```mermaid
stateDiagram-v2
    [*] --> Recorded: a signal, with its evidence
    Recorded --> Waiting: cannot be reproduced yet
    Waiting --> Reproduced: seen again, with more recorded
    Waiting --> Closed: not seen for ninety days
    Recorded --> Reproduced: one command that fails
    Reproduced --> Explained: a cause that predicts when it fails and when it does not
    Explained --> Red: the failing test is stored
    Red --> Repaired: the smallest change that passes
    Repaired --> Explained: refused, with a new cause to try
    Repaired --> Handed: third refusal, or the budget is spent
    Repaired --> Released: passed by the judge
    Released --> Recorded: it came back
    Released --> Closed: quiet for thirty days
    Handed --> Closed: the owner decides
    Closed --> [*]
```

| Step | What must exist before the next | The trap it avoids |
|---|---|---|
| Contain | If harm continues, a fixed action of [83](83-Self-Healing.md) first: roll back, pause, stop | Studying a fire |
| Search | The table, asked three ways: same symptom, same file, same kind of cause. The answer goes into the work packet | Fixing the same thing a third time |
| Reproduce | One command, on a copy, with no live data | A fix for a story |
| Explain | A cause that also says when the fault does **not** occur. For a change that broke something, halving the history finds it: ten steps for a thousand commits | A patch near the symptom |
| Write the test | It fails for the stated reason, and is stored with the judge before the repair | A test shaped by the fix |
| Repair | The smallest change. Its class follows [84](84-Autonomous-SDLC.md) | A rewrite in disguise |
| Prove | The judge. Undoing the repair must make the test fail again | The author's word |
| Release | Alone, never beside a feature | Two suspects at the next failure |
| Remember | Cause, the gate that missed it, and where else the same cause lives | Paying twice |

Halving the history needs a history that passes. With the default branch red,
that tool is lost. It is one more reason to make it green first.

**Faults that come and go.** If a fault shows in one run of ten, 29 clean runs
are needed before "fixed" means anything: 0.9 to the power 29 is 0.047 [E]. An
unstable test is a defect of its own and never gets a second try as a cure.

### 3.2 Bounds

| Bound | Value | Basis |
|---|---|---|
| Attempts | Three, each with a different cause in mind | v14.0 section 55.2. At even odds each, three attempts fix 87.5% and a fourth adds six points [E on A] |
| Spend | Three sessions, about 15 dollars at list price | Section 7 |
| Size | One packet, one branch. Larger means the cause is a design fault: it becomes a gap ([74](74-Capability-Expansion.md)) | [76](76-Autonomous-Engineering.md) |
| In work at once | One | The second slot of [74](74-Capability-Expansion.md) |

**A repair never touches** a test's expectation, a limit, a tolerance, a
timeout, a record, or an error it would silence. If the test itself is wrong,
that is a separate change of class 3 with its own reason.

### 3.3 Where defects come from

| Source | Since |
|---|---|
| The owner writes one line | Now |
| The gates on the default branch, code scanning included | Now, and unread |
| The nightly full set ([109](109-Testing-Strategy.md)) | Phase 0 |
| A job that failed; books that do not balance; a broken record chain | Phase 1; Phase 10 for real books |
| A dry-run difference nobody predicted ([84](84-Autonomous-SDLC.md)) | Phase 13 |
| A planted fault the judge missed ([81](81-Autonomous-Testing.md)) | Phase 13 |
| A runbook action that ran twice in a day ([83](83-Self-Healing.md)) | Phase 13 |
| A document that says what the code does not do (`F86`) | Now, by reading |

### 3.4 Which first

| Order | Defect | Handling |
|---|---|---|
| 1 | Reaches money, a record, a limit, an approval or the paper boundary | At once. The release identity stops until it is closed. The repair is `L5` where it touches control code |
| 2 | Blocks something used every day | Next free slot |
| 3 | The rest | Scored with the formula of [74](74-Capability-Expansion.md), beside features |
| 4 | A nuisance | Listed. Fixed when the file is open for another reason |

### 3.5 The defect knowledge base

| Rule | Reason |
|---|---|
| One row for one defect. A repeat adds a count, not a row | A list of 400 rows for 40 causes is not searched |
| Every closed row names its test, its cause and the commit that brought it in | Without a test it is an opinion |
| Every row names **the gate that should have caught it** | That is what improves the factory |
| The cause comes from a closed list | Free text cannot be counted |
| Never deleted. A correction is a new version of the row | History is not edited |
| Not exported to the repository while open | The repository is public (`OD-10`), and a row may describe a weakness |

**The closed list of causes:** wrong idea of the data; missing case; wrong unit
or sign; time and order; two things at once; a check that could not fail;
configuration; a dependency changed; a limit of the machine; the request was
misread; an outside service changed; unknown.

**The third time the same cause appears, the answer is not a third patch.** It
is a change that makes the cause impossible: a type, a check at the door or a
gate. That proposal goes to [74](74-Capability-Expansion.md). Lessons go to
[26](26-Institutional-Memory.md) as hypotheses with an expiry, because a wrong
lesson is worse than none (`F55`).

**An escaped defect** is one found after the merge by anything other than the
gates of that change. The monthly count, by class of change and by the gate
that missed it, is what lowers a class in [84](84-Autonomous-SDLC.md).

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.eng.defect-recorded.v1` | `svc.eng.factory` | defect_id, source, harm, symptom digest, release_id | `svc.ctl.scheduler`, `svc.ctl.command` |
| `evt.eng.repair-attempted.v1` | `svc.eng.factory` | defect_id, attempt, supposed cause, outcome, spend | `svc.acct.finops` |
| `evt.eng.defect-closed.v1` | `svc.eng.factory` | defect_id, cause, escaped_from, test, commit | `svc.know.memory`, `svc.eng.quality` |

| Path | Purpose | Level | Fields |
|---|---|---|---|
| `POST /v1/eng/defects` | Record one | L2 | symptom, evidence, release |
| `GET /v1/eng/defects` | Search | L1 | symptom, file, cause, state |
| `POST /v1/eng/defects/{id}/attempts` | Record an attempt and its result | L2 | supposed cause, change_id, spend |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `eng.defect` | id, first_seen, count, release_id, symptom, symptom_digest, place, harm, cause_class, cause, brought_in_by, escaped_from, test_ref, fixed_by, siblings_checked, state, closed_at | `svc.eng.factory` | confidential while open, then internal |
| `eng.repair_attempt` | id, defect_id, n, supposed_cause, change_id, judge_run_id, outcome, tokens, dollars | `svc.eng.factory` | internal |

## 5. Brief coverage

"Maintain a permanent defect knowledge base.": section 3.5, table `eng.defect`.

| "Create capabilities for" | Where |
|---|---|
| Autonomous bug discovery | Section 3.3 |
| Root cause analysis | "Explain" in 3.1 |
| Reproduction of defects | "Reproduce" in 3.1, and the rule for faults that come and go |
| Regression test generation | "Write the test". One test per defect, kept for good |
| Proposed repairs | "Repair", inside 3.2 |
| Automated validation; Independent code review | [81](81-Autonomous-Testing.md), with the reader of [85](85-Independent-Challenge.md) |
| Controlled deployment; Automatic rollback | [84](84-Autonomous-SDLC.md) |
| Production monitoring | [91](91-Observability-SRE.md) |
| Institutional learning | [26](26-Institutional-Memory.md), fed by 3.5 |

## 6. Controls and authorization

Recording, reproducing and testing are `L2`. Merging a repair of ordinary code
is `L3` once the conditions of [84](84-Autonomous-SDLC.md) section 3.5 hold,
and the owner's until then. A repair in control code is `L5`. The author of the
fault may repair it but never judges the repair. When the budget is spent, or
the attempts are, nothing continues by itself.

## 7. Cost and value

| Driver | Unit | Figure |
|---|---|---|
| A session | One attempt | About 5 dollars at list price [E on A: 60 turns that re-read 150,000 tokens at 0.40 a million, 0.59 to load them once, 48,000 tokens written at 20; `R-25`, `R-26`]. What the owner's plan charges is unknown (`R-43`) |
| A defect | Three attempts at most | About 15 dollars. The build line of 100 dollars holds six of those and nothing else |
| The table | One row | A minute, written by the agent that did the repair |

**Value hypothesis:** the same cause does not return. **Stop condition:** if,
over twenty defects, fewer than half are fixed within three attempts, agents
diagnose and a person decides on the repair. A claim that eight in ten are
fixed needs at least fourteen in a row, all fixed (0.8 to the power 14 is
0.044) [E].

## 8. Validation

Nothing in section 3 is built. It works when:

- `a_repair_without_a_test_that_failed_first_is_refused`
- `a_repair_that_changes_an_expected_value_is_refused_as_a_repair`
- `the_search_result_is_attached_before_an_attempt_starts`
- `a_fourth_attempt_is_refused_and_the_part_stays_switched_off`
- `the_same_symptom_adds_a_count_and_not_a_second_row`
- `a_closed_defect_names_its_test_and_that_test_fails_without_the_fix`

Mutations that must make a test fail: let an attempt start with an empty
search result; count attempts per session instead of per defect; accept a
closing row without a test.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| A repair hides the symptom | The fault returns, harder to see | The cause must predict when it does not fail; thirty quiet days before closing |
| The table is written and never read | Work without value | The packet is refused without the search result |
| Repairs eat the build line | No new value | One at a time; the scoring of 3.4 |
| The default branch is made green by lowering the scan's baseline | A finding is hidden, not repaired | A baseline is control code: class 11, `L5` |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-332 | Is the owner told of each escaped defect at once? The proposal: only when it reached money, a record or a control. The rest is monthly | Owner | Phase 13 |
