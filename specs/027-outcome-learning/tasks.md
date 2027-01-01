# Tasks: Learning from Outcomes

**Input**: Design documents from `specs/027-outcome-learning/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/, quickstart.md

**Tests**: Required. Each task carries its own tests. *Break* names the fault that must make those tests fail before the task is done.

**Organization**: One task is one reviewable change. Tasks are grouped by user story.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: may run at the same time as other open tasks, because files and contracts do not overlap
- **Key**: durable work key, also used by the issue. **Needs**: tasks or work keys that must be finished first

## Phase 1: Setup (Shared Infrastructure)

No separate setup. New code starts in the first task that needs it.

## Phase 2: Foundational (Blocking Prerequisites)

None.

## Phase 3: User Story 1 - Join what was believed with what happened (Priority: P1) 🎯 MVP

**Goal**: decisions are judged by what was known.

**Independent Test**: close 300 past decisions.

- [ ] T001 [US1] Join decisions with outcomes as known then, mark estimates and count the open ones, in `backend/crates/services/qip-learning-engine/src/outcomes.rs` (new)
  - Key: ALG-LEARN-OUTCOMES-01
  - Covers: AC-001 to AC-004, AC-019, AC-020, AC-021
  - Fields: data-model.md `Outcome record.environment`, `Lesson.environment`, `Outcome record.believed`, `Outcome record.versions`, `Outcome record.state`
  - Needs: ALG-MEMORY-ASOF-01
  - Risk: Standard
  - Proof: `cargo test -p qip-learning-engine`; 300 past decisions, a fact that came later, a refused opportunity, open ones; a paper result offered as proof of a real cost; one event with three horizons; a better size that was not chosen
  - Break: use today's knowledge for an old decision

## Phase 4: User Story 2 - Separate skill from luck (Priority: P1)

**Goal**: luck is not taught.

**Independent Test**: plant random winners.

- [ ] T002 [US2] Explain results by parts that add up, with chance as one, and count samples and tries, in `backend/crates/services/qip-learning-engine/src/attribution.rs`
  - Key: ALG-LEARN-CAUSES-01
  - Covers: AC-005 to AC-008, AC-022
  - Fields: data-model.md `Lesson.sample`, `Lesson.tries`
  - Needs: T001, ALG-LAB-REGISTER-01
  - Risk: Standard
  - Proof: `cargo test -p qip-learning-engine`; planted random winners, exact sums; existing attribution tests pass unchanged; an action that was worse than nothing
  - Break: put the remainder into skill

## Phase 5: User Story 3 - Change only through gates (Priority: P1)

**Goal**: nothing changes unseen.

**Independent Test**: offer a lesson that would loosen a limit.

- [ ] T003 [US3] Turn a lesson into a candidate for the gates, keep adaptation in signed bounds, refuse loosening and review promises, in `backend/crates/services/qip-learning-engine/src/lessons.rs` (new)
  - Key: ALG-LEARN-LESSONS-01
  - Covers: AC-009 to AC-012
  - Fields: data-model.md `Lesson.promise`, `Lesson.review_on`, `Adaptation.bounds`, `Adaptation.signer`, `Adaptation.start`
  - Needs: T002, ALG-EVOLVE-PROMOTE-01
  - Risk: High
  - Proof: `cargo test -p qip-learning-engine`; a lesson that changes a rule, a value at its bound, one that loosens a limit, a promise that failed
  - Break: apply a lesson with strong evidence at once

## Phase 6: User Story 4 - Employ agents under contract (Priority: P1)

**Goal**: every agent has bounds and a judge.

**Independent Test**: run one contract from each of 21 families.

- [ ] T004 [P] [US4] Demand a full contract with an outside judge and limit helpers to their starter, in `backend/crates/libs/qip-agents/src/manifest.rs` and `backend/crates/libs/qip-agents/src/budget.rs`
  - Key: ALG-LEARN-CONTRACTS-01
  - Covers: AC-013, AC-014, AC-016
  - Fields: data-model.md `Agent contract.judge`, `Agent contract.budget`, `Agent contract.ends_at`, `Agent run.starter`
  - Needs: ALG-AUTH-BUDGET-01, ALG-INQUIRY-RUN-01
  - Risk: High
  - Proof: `cargo test -p qip-agents`; an agent that writes its own contract, a helper with more rights, a false claim of success
  - Break: give a helper its own new budget
- [ ] T005 [US4] Write contracts for 21 families, end repeating runs and quarantine followers of planted instructions, in `backend/crates/agents/qip-investment-agents/src/families.rs` (new)
  - Key: ALG-LEARN-FAMILIES-01
  - Covers: AC-015, AC-017
  - Fields: data-model.md `Agent contract.family`, `Agent contract.tools`
  - Needs: T004, ALG-INQUIRY-TOOLS-01
  - Risk: High
  - Proof: `cargo test -p qip-investment-agents`; one run for each family, a loop, a page with an instruction; local rules instead of a paid model
  - Break: start an ended run again

## Phase 7: User Story 5 - Show what was learned (Priority: P2)

**Goal**: the owner can read what was learned.

**Independent Test**: read one month in five minutes.

- [ ] T006 [US5] Show lessons, refusals, effects and cost in plain words in `frontend/portal/src/apps/learning/` (new), with journeys in `backend/crates/tests/qip-acceptance/tests/learning_journeys.rs` (new)
  - Key: ALG-LEARN-MONTH-01
  - Covers: AC-018
  - Needs: T003, T005, ALG-SHELL-SUITES-01
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test learning_journeys`; `npx playwright test tests/learning.spec.ts`; a month with a failed change
  - Break: show accepted lessons only

## Phase 8: Polish & Cross-Cutting Concerns

None. Each task documents its own behavior.

## Phase 9: User Story 6 - Keep the working rules of earlier designs (Priority: P2)

**Goal**: no useful old rule is lost.

**Independent Test**: one made-up case for each rule.

- [ ] T007 [US6] Enforce 8 working rules, each with its own made-up case, in `backend/crates/services/qip-learning-engine/src/working_rules_1.rs` (new)
  - Key: ALG-LEARN-KEPT-01
  - Covers: AC-023
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-learning-engine working_rules_1`; rules `RR-L01`, `RR-L02`, `RR-L03`, `RR-L04`, `RR-L05`, `RR-L34`, `RR-L40`, `RR-L41`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked
- [ ] T008 [US6] Enforce 8 working rules, each with its own made-up case, in `backend/crates/services/qip-learning-engine/src/working_rules_2.rs` (new)
  - Key: ALG-LEARN-KEPT-02
  - Covers: AC-024, AC-025
  - Needs: T007
  - Risk: High
  - Proof: `cargo test -p qip-learning-engine working_rules_2`; rules `RR-L50`, `RR-L51`, `RR-L52`, `RR-L56`, `RR-L59`, `RR-L66`, `RR-L67`, `RR-L71`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked

## Phase 10: User Story 7 - Close what a full reading found missing (Priority: P2)

**Goal**: parts of the blueprint that no story above covers.

**Independent Test**: the made-up case named in each condition.

- [ ] T009 [US7] Set review dates when a decision is made, and follow a fixed share of what was passed up, in `backend/crates/services/qip-learning-engine/src/review_dates.rs` (new)
  - Key: ALG-LEARN-REVIEWS-01
  - Covers: AC-026 to AC-029
  - Needs: ALG-LEARN-OUTCOMES-01
  - Risk: Standard
  - Proof: `cargo test -p qip-learning-engine review_dates`; each condition with its made-up case, once kept and once broken
  - Break: let a person choose the cases to follow
- [ ] T010 [US7] Keep each kind of learning to its own pace, and compare like with like, in `backend/crates/services/qip-learning-engine/src/learning_pace.rs` (new)
  - Key: ALG-LEARN-PACE-01
  - Covers: AC-030 to AC-033
  - Needs: ALG-LEARN-CAUSES-01
  - Risk: Standard
  - Proof: `cargo test -p qip-learning-engine learning_pace`; each condition with its made-up case, once kept and once broken
  - Break: compare raw scores of easy and hard tasks
- [ ] T011 [US7] Use a team of agents only where it beats one agent, and hold all agents to one writer and no borrowed rights, in `backend/crates/libs/qip-agents/src/team_or_one.rs` (new)
  - Key: ALG-LEARN-TEAMS-01
  - Covers: AC-034 to AC-037
  - Needs: ALG-LEARN-CONTRACTS-01
  - Risk: Standard
  - Proof: `cargo test -p qip-agents team_or_one`; each condition with its made-up case, once kept and once broken
  - Break: give the team a larger budget than the single agent

## Phase 11: User Story 8 - Bring its brains to life (Priority: P2)

**Goal**: each brain answers from its own inputs, keeps its own memory, is judged from outside and fails as written.

**Independent Test**: made-up inputs, a planted case and a switched-off brain.

- [ ] T012 [US8] Build the Continuous Learning brain, whose purpose is written as "Turn outcomes into verified lessons", with the inputs "Outcomes, decisions, misses, costs", the outputs "Lesson candidates, training sets" and a memory of its own: "Lessons and their tests", in `backend/crates/services/qip-mesh/src/brains/continuous_learning.rs` (new)
  - Key: ALG-LEARN-BRAIN-38
  - Covers: AC-038 to AC-041
  - Needs: ALG-REGION-BRAINS-01, ALG-LEARN-CAUSES-01
  - Risk: Standard
  - Proof: `cargo test -p qip-mesh brains::continuous_learning`; the planted case, an input removed, the brain switched off, a case from its memory found again; measure: lessons that hold on new data; fastest path `EP-5`; first methods to try: Attribution, counterfactual estimation
  - Break: learn from the ten wins

## Phase 12: User Story 9 - Prove this feature against the blueprint's own lists (Priority: P2)

**Goal**: failures are survived, forms and records keep their rules, and worked examples come out the same.

**Independent Test**: each entry of the lists once, with made-up data.

- [ ] T013 [US9] Test the interfaces `IF-88` and the record kinds `DE-102` against Appendices B and C, in `backend/crates/tests/qip-acceptance/tests/forms_learn.rs` (new)
  - Key: ALG-LEARN-FORMS-01
  - Covers: AC-042, AC-043
  - Needs: T006
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test forms_learn`; each message right, wrong, old and twice; each record kind written, changed and ended
  - Break: let a changed record overwrite the one before it
- [ ] T014 [US9] Run the figures of `WE-46` through the finished parts, in `backend/crates/tests/qip-acceptance/tests/examples_learn.rs` (new)
  - Key: ALG-LEARN-EXAMPLES-01
  - Covers: AC-044
  - Needs: ALG-LEARN-LESSONS-01
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test examples_learn`; every figure, every refusal and every waiting time of the example, on made-up data
  - Break: round a difference away

## Dependencies & Execution Order

- T001, T002 and T003 follow each other. T004 is free, then T005. T006 closes.
- The rule tasks come last and need T001.
- The stories added by the full reading of the blueprint come after the tasks they name in *Needs*.

## Parallel Example

```text
At the start:  T001, T004
Later:         T002 beside T005
```

## Implementation Strategy

**First useful result**: T001 and T002 on decisions that already exist.
**Then** T003 and T004, T005 and T006.
