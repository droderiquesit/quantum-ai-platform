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

## Dependencies & Execution Order

- T001, T002 and T003 follow each other. T004 is free, then T005. T006 closes.
- The rule tasks come last and need T001.

## Parallel Example

```text
At the start:  T001, T004
Later:         T002 beside T005
```

## Implementation Strategy

**First useful result**: T001 and T002 on decisions that already exist.
**Then** T003 and T004, T005 and T006.
