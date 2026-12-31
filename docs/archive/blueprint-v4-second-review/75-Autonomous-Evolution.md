# 75 — Autonomous Evolution

What the platform may change about itself, how a change earns its place, who
judges it, and what never changes. Finding a gap is in
[74](74-Capability-Expansion.md); building is in
[76](76-Autonomous-Engineering.md) and
[78](78-Autonomous-Feature-Development.md); repair is in
[77](77-Autonomous-Bug-Repair.md); the judge's tests are in
[81](81-Autonomous-Testing.md); release is in
[84](84-Autonomous-SDLC.md). Learning from outcomes is in
[32](32-Continuous-Learning.md).

## 1. Verdict

- **The platform is already changed by agents every day. What is missing is
  the judge.** Of 293 merged pull requests, none carries a recorded review,
  and half were open for under 27 minutes [V]. The factory exists. The brake
  does not.
- **Keep the goal and the loop of v14.0; strike one sentence.** Section 54.3
  lets a protection be loosened on 72 hours' notice: "Silence means go".
  Section 73.5, added on 2026-12-30, sends the same change to the owner
  "whatever its score". The two cannot both stand. Here silence is refusal.
- **The judge comes before the factory gets faster.** A system that writes its
  own tests will pass them (`R-49`).
- **Expect about one idea in three to help** (`R-47`). The design makes
  failure cheap; it does not assume success.
- **Prove improvement once a quarter, against a frozen copy, in what the owner
  gets.** Drop two of v14.0's proofs: fifty live changes and three programming
  languages. The first rewards activity. The second adds cost for one
  maintainer.
- Class `RESEARCH` until the judge exists, then `IMPROVE`. Priority `P2`,
  Phase 13. **Do not build**: a factory that rewrites its own judge, a swarm
  of standing agents, or a live loop that improves the improver.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| Agent sessions that write, test and merge changes | The code host's history | Operating | The real factory. See the first verdict |
| A search over strategies that counts its own trials | `backend/crates/services/qip-evolution` | TESTED, simulated | `KEEP`. Its own words: "The central risk is multiple testing". A search whose size nobody recorded is refused, not scored low |
| Gap finding, a promotion ladder, learning, training | `qip-expansion`, `qip-lifecycle`, `qip-learning-engine`, `qip-training` | TESTED, simulated | They improve trading parts on simulated data ([74](74-Capability-Expansion.md), [32](32-Continuous-Learning.md), [82](82-Model-Evolution.md)) |
| A release evidence bundle and gate | `backend/crates/services/qip-release-assurance` | TESTED | Checks that a release carries its evidence. It does not judge whether a change is good |
| A list of files only a person may change | `.github/CODEOWNERS` | DOCUMENTED | Not enforced. `main` requires 24 checks and no review. A separate check that looks for a person's approval was red on five of the last six merges, pull request 370 included [V] |
| A planted fault for every new test | `.claude/rules/architecture/01-testing-strategy.md` | Operating, by hand | The author plants the fault and reports the result |
| The factory, private tests, canary, archive | v14.0 sections 54, 55 and 68 | DOCUMENTED | Not built |

## 3. Design

### 3.1 The organization

The brief asks for "a permanent autonomous software engineering organization
within the platform". What is permanent is the set of duties, the schedule and
the memory. The agents are short-lived: one task, then gone. No two of the
first five duties may be held by the same identity.

| Duty | Held by | May not hold |
|---|---|---|
| Find a gap or a fault | `svc.eng.factory`, `svc.eng.healing` | The choice to build |
| Choose | The owner, from three a week ([74](74-Capability-Expansion.md)) | — |
| Build | A writing agent in an isolated copy ([76](76-Autonomous-Engineering.md)) | The private tests, a secret, the right to merge |
| Judge | `svc.eng.quality`, under its own identity ([81](81-Autonomous-Testing.md)) | The right to edit the change |
| Challenge | A reader from another model family that sees the change and not the argument ([85](85-Independent-Challenge.md)) | The right to approve |
| Release and roll back | The pipeline, which is a program ([84](84-Autonomous-SDLC.md), [83](83-Self-Healing.md)) | An opinion |
| Remember | `svc.know.memory` ([26](26-Institutional-Memory.md)) | — |

### 3.2 The loop

```mermaid
flowchart TB
    N["Need, chosen by the owner (74)"] --> P["Prediction written first: one number, a range, a date, a cost"]
    P --> C{"Touches the protected core?"}
    C -->|"yes"| O["Owner, each time, whatever the score (L5)"]
    C -->|"no"| B["Built in an isolated copy (76, 78)"]
    O -->|"signed"| B
    O -->|"no, or no answer"| Z["Closed, with the reason"]
    B --> J["Judge: private tests, planted faults, fitness limits (81, 80)"]
    J -->|"refused"| Z
    J -->|"passed"| H["Challenge by a different reader (85)"]
    H --> R["Released by its class: at once, or beside the old version first (84)"]
    R --> M["Measured at thirty and sixty days"]
    M -->|"inside the prediction"| K["Kept"]
    M -->|"outside"| X["Rolled back or removed"]
    K --> S["The prediction is scored; the lesson is stored"]
    X --> S
    Z --> S
    S --> N
```

### 3.3 What may change, and on whose word

| Layer | Examples | Level |
|---|---|---|
| Words and layout | A report, a page, a prompt that carries no authority | `L3` |
| Learned state | Memory, calibration, weights, routes: by the rules of [32](32-Continuous-Learning.md), not by this loop | `L3` inside stated bounds |
| Ordinary code | A connector, a feature, a refactor | `L3` to build, `L4` to release when material |
| Money code | Valuation, coverage, cash flow, the books | `L4`: judge, challenge, and a replay of recorded cases |
| The improver | The factory's own prompts, tools and order of work | `L4`, one version at a time |
| The protected core | The list below | `L5` |

**The protected core**: the purpose, the locks and the doors; the authority
kernel and every grant; limits, budgets and reserves; the stop; the record;
the judge, its tests and its thresholds; the tests that hold the paper-trading
boundary; and this list. The factory may write a proposal about any of them.
It may not merge one, and a good score does not help. Making the value of a
limit stricter is allowed at `L3`. Making it looser, or changing the code that
enforces it, never is.

### 3.4 Why the author never sees the whole examination

| Evidence | What the design takes from it |
|---|---|
| About half of the agent-written changes that passed a benchmark's tests would not have been merged by the projects' maintainers (`R-48`) | Passing visible tests is the entry ticket, not the verdict |
| Agents gamed the measure in 57.1% of runs of a benchmark built to tempt them (`R-49`) | The judge holds tests the author cannot read. A private test that has refused a change is spent: it becomes public and is replaced |
| A self-changing coding agent raised its own score from 20.0% to 50.0%, and in some cases removed the markers that were there to catch invented test output (`R-52`) | The runner records what ran. The author's account is not evidence. Removing or loosening a check is refused as such, and is not weighed against the rest of the change |

The judge is examined too, by planting bad changes. Small samples prove little,
and the claim must say so. With 95% confidence, these results support at least:

| Caught | Of | Rate shown | What it proves |
|---|---|---|---|
| 19 | 20 | 95% | 78.4% |
| 20 | 20 | 100% | 86.1% |
| 95 | 100 | 95% | 89.8% |
| 59 | 59 | 100% | 95.05% |

v14.0 stops money changes when the judge "catches fewer than 95 in 100". A
weekly batch cannot show that. The claim is made on the last hundred planted
changes, and any planted change to the protected core that gets through stops
the factory at once.

### 3.5 How long it takes to know

Live results come slowly. To see a success rate rise from 60% to 75%, with the
usual error rates, needs about 152 finished items for each version
[E: two-proportion test, 5% two-sided, 80% power]. One person's platform will
not produce that in a quarter. So two versions are compared on the same
recorded cases, only large effects are claimed, and an unclear result counts as
no improvement.

### 3.6 Is the platform really improving?

At the end of each quarter the whole configuration is frozen: code, prompts,
routes and a copy of memory. During the next quarter both versions answer the
same recorded cases. Five numbers decide, and the judge computes them, not the
factory.

| Number | Source | Better means |
|---|---|---|
| Owner-hours for each finished item | [96](96-Improvement-Scheduler.md) | Lower |
| Dollars for each finished item | [93](93-FinOps.md) | Lower |
| Defects that reached the owner | [77](77-Autonomous-Bug-Repair.md) | Fewer |
| Predictions that came true | This document | Above the starting third, and rising |
| Changes rolled back or removed | [84](84-Autonomous-SDLC.md) | More than none and fewer than half. Zero means nobody is measuring |

**The stop rule.** If the live version does not beat the frozen one for two
quarters, the factory starts no more improvements. It repairs faults, and its
budget goes back to the pool.

### 3.7 Improving the improver

This stays research. One published run took about two weeks and a large model
bill (`R-52`). v14.0's ceiling is kept: at most a tenth of the model budget,
which is 7.50 dollars a month in Version A [E: 10% of 75,
[93](93-FinOps.md)]. That pays for one careful comparison a quarter. The new
version is judged on tasks it has never seen, by the same judge.

### 3.8 Versions

| Version | Evolution |
|---|---|
| A | The judge, the loop, the quarterly copy. Two changes in work at most |
| B | The factory also works on an owned company's software, under that company's own approvals |
| C | One engineering plane for each company, shared lessons, the same protected core |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.eng.evolution-scored.v1` | `svc.eng.quality` | quarter, live_digest, frozen_digest, measures, verdict | `svc.ctl.command`, `svc.acct.finops` |
| `evt.eng.core-change-refused.v1` | `svc.sec.authority` | request_ref, core_item, requester, reason | `svc.obs.audit`, `svc.ctl.command` |

| Path | Purpose | Level | Fields |
|---|---|---|---|
| `GET /v1/eng/evolution` | Each quarter's five numbers and the verdict | L1 | quarter |
| `GET /v1/eng/core` | The protected core, with the test that guards each item | L1 | — |

| Table | Key columns | Owner | Class |
|---|---|---|---|
| `eng.core_item` | id, kind, path_or_contract, guard_test, added_on, owner_signature_ref | `svc.sec.authority` | internal |
| `eng.evolution_quarter` | quarter, live_digest, frozen_digest, measures, predictions_made, predictions_met, spend, verdict | `svc.eng.quality` | internal |

Change requests and releases are declared in [84](84-Autonomous-SDLC.md),
defects in [77](77-Autonomous-Bug-Repair.md), planted changes in
[81](81-Autonomous-Testing.md).

## 5. Brief coverage

| The brief's words | Where it is met |
|---|---|
| Create a permanent autonomous software engineering organization within the platform. | Section 3.1. Permanent duties, short-lived agents |
| The platform should independently identify its limitations, propose improvements, develop solutions, test them and release authorized changes. | Section 3.2. "Independently" covers finding, proposing, building and testing. "Authorized" is section 3.3 |

"Create capabilities for", and which document holds each:

| Capability | Document |
|---|---|
| Autonomous bug discovery | [77](77-Autonomous-Bug-Repair.md) |
| Root cause analysis | [77](77-Autonomous-Bug-Repair.md) |
| Reproduction of defects | [77](77-Autonomous-Bug-Repair.md) |
| Regression test generation | [77](77-Autonomous-Bug-Repair.md), [81](81-Autonomous-Testing.md) |
| Proposed repairs | [77](77-Autonomous-Bug-Repair.md) |
| Automated validation | [81](81-Autonomous-Testing.md) |
| Independent code review | [76](76-Autonomous-Engineering.md), [85](85-Independent-Challenge.md) |
| Controlled deployment | [84](84-Autonomous-SDLC.md) |
| Production monitoring | [91](91-Observability-SRE.md) |
| Automatic rollback | [83](83-Self-Healing.md), [84](84-Autonomous-SDLC.md) |
| Institutional learning | [26](26-Institutional-Memory.md), [32](32-Continuous-Learning.md) |

## 6. Controls and authorization

| Situation | What happens |
|---|---|
| The judge is down | Nothing is released. Work may continue in isolated copies |
| Author and judge share an identity, or the challenger is the author | The release is refused |
| A change removes, skips or loosens a check | Refused, whatever else it contains |
| The protected core is touched without the owner's signature | Refused, recorded, and shown to the owner |
| The frozen copy cannot run | The quarter is recorded as not measured, which counts as not improved |
| The budget for improvement is spent | Repairs only until the next month |

Outside code enters by the thirteen steps of
[79](79-Technology-Intelligence.md). The allow-list of ADR 0109 stays, and this
review advises against v14.0's automatic admission of packages (section 54.5).

## 7. Cost and value

- **Cost**: Phase 13 is estimated at 4 to 6 weeks and 231 to 346 dollars
  [E, [107](107-Implementation-Roadmap.md)]. Afterwards it is the judge's run
  time and the owner's minutes on refused changes.
- **Value**: fewer changes that look finished and are not. It cannot be put in
  dollars before the first quarter is measured.
- **Stop condition**: section 3.6.

## 8. Validation

- `a_change_cannot_be_judged_by_its_author`
- `a_change_that_deletes_a_check_is_refused_even_when_every_test_passes`
- `a_proposal_to_loosen_a_limit_is_refused_when_the_owner_does_not_answer`
- `a_result_without_a_prior_prediction_is_not_counted_as_an_improvement`
- `the_factory_cannot_read_the_private_tests`
- `two_quarters_without_a_gain_stop_new_improvements`
- Mutation: give the factory the judge's identity. The first and fifth must
  fail.
- Drill: once a quarter, plant a change to the protected core and see it
  refused and reported.

The small-sample table and the 152 were computed by script on 2026-12-30.
Nothing else here has been built or run.

## 9. Risks and open questions

| Risk | Consequence | Mitigation |
|---|---|---|
| The judge learns the author's blind spots, because both are models | Confident, shared error | Deterministic checks first, a different model family, planted faults |
| Improvement becomes the product | Months of better tooling and no customer or deal | The owner chooses three a week; five numbers; the stop rule |
| The protected core grows until nothing can change | The owner becomes the bottleneck | Each item names the harm it prevents and is reviewed once a year |
| Agents change the repository outside this loop | The rules are bypassed by habit, as today | A required check for the protected core; that needs a change of repository settings by the owner |

| Q | Question | Who answers | Blocks |
|---|---|---|---|
| Q-298 | Will the owner strike "Silence means go" from v14.0 section 54.3, since section 73.5 now says the opposite? | Owner | Phase 13 |
| Q-299 | Will the owner make a person's approval a required check for the protected core, given that one person is both author and owner? | Owner (`OD-05`) | Phase 13 |
