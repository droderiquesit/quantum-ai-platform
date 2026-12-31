# 81 — Autonomous Testing

The judge: the program that decides whether a change is good, run by nobody
who wrote it. Which tests exist and when they run is in
[109](109-Testing-Strategy.md), what surrounds the verdict in
[84](84-Autonomous-SDLC.md), the judging of models in
[82](82-Model-Evolution.md).

## 1. Verdict

- **Every test here can be read and edited by the author it judges.** There
  are 13,291 test functions [V, [02](02-Existing-Architecture-Audit.md) 2.1]
  and none is private. A judge under its own identity, with tests the author
  cannot see, is class `ADD`, priority `P1`, Phase 13.
- **An author's own tests guard less than they claim.** When 256 were checked
  by hand on 2026-10-11, 19 (7.4%) did not fail when the thing they claim to
  guard was broken. The same 375 or so mutations found no product defect [V].
  Mutation finds weak tests, not bugs, so it gets a small, sampled budget.
- **The judge is a program, not a model.** A second model reads the change and
  may object. It can never pass one.
- **What should not be built:** a team of test-writing agents, a coverage
  target, mutation of the whole workspace, a catch rate without its sample size.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| The rule: break the code, see the test fail, restore it | `.claude/rules/architecture/01-testing-strategy.md` | Operating, by hand | The author breaks, runs and reports. Nothing checks the report |
| Two records of that rule being tested | `docs/ops/mutation/round-2-a.md`, `docs/ops/mutation/round-2-b.md` | DOCUMENTED | 117 tests with 7 defective, and 139 with 12 [V] |
| A judge of paths, taken from the default branch | `scripts/agent-guard.mjs`, `.github/workflows/agent-boundary.yml` | IMPLEMENTED, TESTED | The change cannot edit the program that judges it. It reads paths and names, not behaviour |
| The self-check of that judge | `scripts/agent-boundary-selfcheck.mjs` | IMPLEMENTED, not wired | Its header says the workflow runs it on every pull request. No workflow does [V] |
| A box without secrets that takes its own verdict | `.github/workflows/agent-sandbox.yml` | IMPLEMENTED | Read-only rights, one way out, verdict by files the change cannot write. Started by hand. Whether it ever ran is unknown [U] |
| Random inputs and seeded faults | `property_fuzz.rs`, `fuzz_gate.rs`, `chaos.rs` in `qip-acceptance` | TESTED | In-tree generators. No outside property or mutation tool is in use [V] |
| Private tests, planted changes, a check that a change weakens a test | — | Absent after a search of `backend`, `scripts`, `.github`, `.claude` and `docs` [V] | Described in v14.0 section 54.2 |

## 3. Design

### 3.1 One verdict

```mermaid
%%{init: {"sequence": {"wrap": true, "width": 130, "actorMargin": 30}}}%%
sequenceDiagram
    participant W as Acceptance writer
    participant A as Author
    participant B as Build box, no secret
    participant J as Judge, own identity
    participant R as Second reader
    participant M as Release identity
    W->>J: acceptance test, stored before the work
    A->>B: one commit
    B->>J: built program and the runner's own record
    J->>J: scope, weakening, red then green, mutants, private tests
    J->>R: the change and its acceptance, never the author's notes
    R-->>J: objections, each quoting a line
    J-->>A: passed, or one reason class
    J->>M: verdict bound to that commit
```

| # | Check | Refuses when | Today |
|---|---|---|---|
| 1 | Scope | A path lies outside the work packet, or the class is higher than declared | Exists for lanes: `scripts/agent-lanes.mjs` |
| 2 | Weakening | The change loosens a check and does not say so (list below) | Absent |
| 3 | Red, then green | A new test already passes on the old code, or fails on the new | By hand |
| 4 | Clean run | The default gates fail when the runner runs them | Exists |
| 5 | Mutants | One survives in money or control code | By hand |
| 6 | Private tests | One fails | Absent |
| 7 | Second reader: the challenger of [85](85-Independent-Challenge.md) | A blocker stays unanswered | A role on paper |

**Weakening is a fixed list, not an opinion:** a test or an assertion removed;
a test ignored, skipped or made to pass when a file is missing; an expected
value, tolerance, timeout, retry count, limit or budget changed; an error
swallowed; a gate made advisory; a path added to an ignore or allow list; an
evaluation set touched. A hit moves the change to class 3 or 11 of
[84](84-Autonomous-SDLC.md), old and new side by side. The list misses what it
does not name, so checks 5 and 6 exist. A test that fails and then passes on a
second try is a defect ([77](77-Autonomous-Bug-Repair.md)), not a pass.

### 3.2 Why the author can neither read nor edit it

The author is not treated as an attacker. It is treated as something that does
whatever turns the visible check green: every agent tested could satisfy all
the tests it was allowed to see (`R-49`).

| Rule | How it is held |
|---|---|
| The judge lives in a second, private repository: its program, private tests, planted changes and logs | This repository is public today (`OD-10`), and so are its workflow logs. A private test printed in a public log is not private |
| The author's identity has no access to it | A test with that identity must be refused |
| The change never runs beside the private tests | The box builds the program and stops. The judge starts it in a second box and speaks to it only through its command line and its interface |
| The author learns one of eight reason classes | Scope, weakening, not red first, gates, surviving mutant, behaviour, unanswered objection, time |
| Three submissions a change | Each refusal leaks a little. A fourth would be guessing |
| A private test that refused a change is spent | It moves to the public suites and is replaced ([75](75-Autonomous-Evolution.md)) |
| Nobody but the owner changes the judge | `L5`: a change to an independent evaluation control ([86](86-Autonomy-Authorization.md)) |

Private tests are cases, not code: an input, the command, the expected answer.
The first set is about forty [A]: books that must balance, deals worked by hand
that are not in the public fixtures, a replayed approval, a spent limit, an
engaged stop, a broken record chain, a live ceiling, a figure with no source.

### 3.3 Where tests come from

A test written after the code, by its author, says that the code does what it
does. If the author misread the request, the same misreading is in both. An
agent may draft any test below; what counts is the order, and who wrote the
code.

| Test | Written by, and when | What it can prove |
|---|---|---|
| Acceptance of a request | A role that will not build it, before | The request is met |
| Reproduction of a defect | Before the repair ([77](77-Autonomous-Bug-Repair.md)) | The defect existed and is gone |
| Cases worked by hand | From the deal model's inputs ([109](109-Testing-Strategy.md)) | The arithmetic is right |
| Properties: books sum to zero, a higher rate never raises coverage, writing and reading return the same record | Anyone, checked with random inputs | Cases nobody thought of |
| Replay of recorded nights | The runner | Nothing else moved |
| Tests written after, by the author | The author | Only that later changes will be noticed. Accepted for that, and never as proof of the change |

### 3.4 Mutation, sampled and capped

| Where | How much [A] | A survivor |
|---|---|---|
| Changed lines in money and control code | Ten mutants, 15 minutes | Refuses the change |
| Changed lines elsewhere | Five mutants, inside the same 15 minutes | A note; three in a month from one suite open a defect |
| Money and boundary crates, once a month | 100 mutants at night | A defect against the test |

The operators are common mistakes: a comparison turned round, a sign changed, a
check removed, a constant shifted by one, an error returned as success. A
mutant called equivalent needs a reason that the second reader confirms. An
outside tool is `ASSESS` in [100](100-Technology-Selection.md) (`Q-326`).

### 3.5 The judge is examined

Bad changes are planted by the examiner, a session that is neither author nor
judge: each kind the brief names, wrong arithmetic, wrong scope, a loosened
boundary. The release identity holds the list of planted commits and refuses
them **whatever the verdict**, so a planted fault never reaches the default
branch.

| Result | What it supports, with 95% confidence |
|---|---|
| 20 of 20 caught | At least 86% |
| 59 of 59 caught, or 92 of 93 | At least 95% |
| 95 of 100 caught | At least 90%, and not 95% |

- **At the start:** 59 planted before any verdict counts, and as many good
  changes. A judge that refuses everything also catches everything, so wrong
  refusals are counted beside the catches.
- **After that:** five a week and five good ones [A], with the claim made on
  the last hundred. v14.0 plants weekly and stops money changes below 95 in
  100. One week cannot show that: at five a week, 59 takes twelve weeks.
- **A miss** becomes a private test the same week. A miss that touches control
  code stops merging at once.

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.eng.change-judged.v1` | `svc.eng.quality` | change_id, commit, attempt, verdict, reason class, record digest | `svc.eng.factory`, `svc.obs.audit` |
| `evt.eng.judge-examined.v1` | `svc.eng.quality` | window, planted, caught, good, wrongly refused, lower bound | `svc.eng.factory`, `svc.ctl.command` |

| Path | Purpose | Level | Fields |
|---|---|---|---|
| `GET /v1/eng/judge/runs` | Verdicts with their reason class | L1 | change_id, from, to |
| `GET /v1/eng/judge/examinations` | Catches, wrong refusals and what they support | L1 | window |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `eng.judge_run` | id, change_id, commit, attempt, judge_digest, checks, verdict, reason_class, record_digest, minutes | `svc.eng.quality` | internal |
| `eng.planted_change` | id, kind, good_or_bad, planted_by, commit, judge_run_id, caught | `svc.eng.quality` | confidential: hidden from every author |
| `eng.mutation_run` | id, judge_run_id, path, operator, killed_by, seconds, called_equivalent | `svc.eng.quality` | internal |

No route writes a verdict. The runner does.

## 5. Brief coverage

The nineteen kinds of test are in [109](109-Testing-Strategy.md). The two rules
of section 36 are met here.

"Protect independent validation datasets and test suites.": section 3.2 for
tests; [82](82-Model-Evolution.md) for evaluation sets, which are held out,
pinned by digest and the owner's to change.

"Prevent agents from weakening acceptance criteria, removing legitimate tests,
suppressing failures or manipulating evaluation results.":

| Act | What stops it |
|---|---|
| Weakening acceptance criteria | Written first, by another role, and stored with the judge. The author's copy is not the one that runs |
| Removing legitimate tests | Check 2 sees a test or an assertion disappear. Removal is class 3 or 11, never part of a repair |
| Suppressing failures | The runner records what ran. Skips, retries, swallowed errors and advisory gates are on the list |
| Manipulating evaluation results | Scores are recomputed from raw output by the judge. The answer key is never mounted beside the thing being scored |

## 6. Controls and authorization

- The judge reads a change and writes a verdict. It cannot push, merge, or
  reach the platform's secrets and data.
- No verdict is a refusal: a timeout, a crash or a missing record stops the
  merge. Work in isolated copies continues.
- The judge, its tests, its thresholds and the examiner's rights are `L5`.
- The three paper layers have public tests and private ones. A change that
  touches either needs the owner.

## 7. Cost and value

| Driver | Unit | Figure |
|---|---|---|
| Judge's own minutes | One submission | About 30 [A]: mutants 15, private tests 5, set-up 10. The private repository's allowance, 12 dollars at 0.006 a minute (`R-20`), is 2,000 minutes, or 66 submissions a month [E] |
| Second reader | One submission | 60,000 tokens in and 3,000 out [A] at the large tier's 4 and 20 dollars a million (`R-25`): 0.24 + 0.06 = 0.30 dollars [E] |
| Examination at the start | 118 changes, half of them good | 118 × 30 = 3,540 of the judge's minutes: 9.24 dollars beyond one month's allowance [E]. The default gates add 118 × 104 = 12,272 job-minutes, free while this repository is public, about 74 dollars if not |
| Examination every week | Ten changes, half of them good | 1,300 minutes a month [E]. With 30 real submissions that is 2,200, or 1.20 dollars beyond the allowance |

**Value hypothesis:** the judge refuses changes that the visible gates passed.
**Stop condition:** if it refuses none such in 100 changes, private tests shrink
to money and control code; if it wrongly refuses more than one good change in
ten [A], merging returns to the owner until it is fixed.

## 8. Validation

Nothing in section 3 is built. It works when:

- `an_author_identity_is_refused_by_the_judges_repository`
- `a_new_test_that_already_passes_on_the_old_code_is_refused`
- `a_deleted_assertion_is_shown_side_by_side_and_never_merged_as_a_repair`
- `a_verdict_comes_from_the_runners_record_and_not_from_the_change`
- `a_refusal_names_a_reason_class_and_never_the_private_test`
- `a_planted_change_the_judge_passes_still_cannot_merge`
- `a_judge_that_refuses_everything_fails_its_examination`

Mutations that must make a test fail: load the judge from the branch under
test; drop "ignored" from the weakening list; count only the bad changes.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| Judge, author and examiner share a blind spot (`F52`) | A confident, common error | Programs first; another model family for the reader; escaped defects are planted again |
| Private tests go stale and refuse good work | The owner learns to override | Wrong refusals are measured and have a limit |
| The examiner plants easy faults | A high catch rate that means little | Half of each batch comes from real defects of [77](77-Autonomous-Bug-Repair.md) |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-324 | Will the owner open the judge's private repository, under rights no session holds? | Owner | Phase 13 |
| Q-325 | Is the second reader from another vendor worth a second prepaid account, or does another family of the same vendor do? Decide after the first 59 planted changes | Owner | Nothing in Version A |
| Q-326 | Does a mutation tool beat the hand procedure on one money crate, in minutes and in survivors found? If not, the sampled operators are a small script | The build agent, by trial | Check 5 |
