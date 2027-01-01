# Tasks: Research Laboratory

**Input**: Design documents from `specs/008-research-laboratory/`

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

## Phase 3: User Story 1 - Fix the test before seeing the data (Priority: P1) 🎯 MVP

**Goal**: nobody can adjust a test to its result.

**Independent Test**: register, unlock, then try to change every field.

- [ ] T001 [US1] Register, lock, release data, record every result and schedule replications in `backend/crates/services/qip-laboratory/` (new), with the admission check of `backend/crates/services/qip-world-model/src/falsification.rs` called through a port
  - Key: ALG-LAB-REGISTER-01
  - Covers: AC-001 to AC-004, AC-007
  - Fields: data-model.md `Experiment.refuting_observation`, `Experiment.stop_rule`, `Experiment.lock_digest`, `Experiment.result`, `Experiment.replicates`
  - Needs: none
  - Risk: High
  - Proof: `cargo test -p qip-laboratory`; a change to every locked field, data before the lock, deletion of a failure, a failed replication
  - Break: let the analysis change after release
- [ ] T002 [US1] Run registered code from its record without network, secrets or writable inputs in `backend/crates/services/qip-laboratory/src/runner.rs` (new), with journeys in `backend/crates/tests/qip-acceptance/tests/laboratory_journeys.rs` (new)
  - Key: ALG-LAB-ISOLATE-01
  - Covers: AC-005, AC-006
  - Fields: data-model.md `Experiment.code_version`, `Experiment.data_versions`
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test laboratory_journeys`; code that opens a connection, reads the environment or writes its input; a rerun gives the same result
  - Break: pass the parent's environment to the experiment

## Phase 4: User Story 2 - Argue against ourselves (Priority: P1)

**Goal**: the best case against an idea is always heard.

**Independent Test**: plant flaws in briefs and count what is found.

- [ ] T003 [P] [US2] Ask another provider for a blind view, then a full one, record objections without a vote, and follow vindication in `backend/crates/services/qip-reasoning-engine/src/redteam.rs`
  - Key: ALG-LAB-CHALLENGE-01
  - Covers: AC-008 to AC-012
  - Fields: data-model.md `Challenge.provider`, `Challenge.blind_view`, `Challenge.severity`, `Challenge.vindicated_by`
  - Needs: ALG-INQUIRY-GATEWAY-01, ALG-BELIEF-CLAIMS-01
  - Risk: High
  - Proof: `cargo test -p qip-reasoning-engine`; the blind request holds neither conclusion nor confidence, same provider refused, a fixed set of planted flaws, where a share below `SC-001` fails the run
  - Break: include the conclusion in the first request

## Phase 5: User Story 3 - Try it before doing it (Priority: P2)

**Goal**: simulations say how far they can be trusted.

**Independent Test**: compare with known formulas and one past episode for each model.

- [ ] T004 [P] [US3] Add validity labels, closed-form and extreme checks, thresholds, ranked inputs and a budget in `backend/crates/services/qip-simulation-engine/src/montecarlo.rs`
  - Key: ALG-LAB-SIMULATE-01
  - Covers: AC-013 to AC-017
  - Fields: data-model.md `Simulation run.label`, `Simulation run.seed`, `Simulation run.drivers`, `Simulation run.quantiles`
  - Needs: ALG-AUTH-BUDGET-01
  - Risk: Standard
  - Proof: `cargo test -p qip-simulation-engine`; known formulas within stated error, zero customers, a run over budget, a V0 result offered for class D2; existing seeds give identical bytes
  - Break: accept a result without a label

## Phase 6: User Story 4 - Ask honestly whether quantum helps (Priority: P3)

**Goal**: quantum claims are honest about cost.

**Independent Test**: solve the published example of 792 choices with every method.

- [ ] T005 [P] [US4] Add noise, equal cost, 20 instances and the kinds of verdict in `backend/crates/libs/qip-quantum/src/benchmark.rs`, and take the classical answer behind a switch for `OD-QUANTUM` in `backend/crates/runtime/qip-kernel/src/compute_routing.rs`
  - Key: ALG-LAB-QUANTUM-01
  - Covers: AC-018 to AC-021
  - Fields: data-model.md `Quantum study.classical_result`, `Quantum study.cost`, `Quantum study.instances`, `Quantum study.verdict`
  - Needs: none
  - Risk: Standard
  - Proof: `cargo test -p qip-quantum -p qip-kernel`; the example of 792 choices, a study without a baseline, a simulated circuit claiming advantage; with the switch off, today's results are unchanged
  - Break: allow the verdict advantage for a simulated circuit

## Phase 7: User Story 5 - Find what we cannot yet understand (Priority: P3)

**Goal**: missing abilities are found, tried and dropped if useless.

**Independent Test**: replay a year of abandoned questions.

- [ ] T006 [P] [US5] Turn abandoned questions and poor decisions into proposals, and propose the removal of a pack without a contribution after two quarters (the decision is made in `ALG-EVOLVE-CAPS-01`), in `backend/crates/services/qip-expansion/src/desk.rs` and `backend/crates/services/qip-expansion/src/promotion.rs`
  - Key: ALG-LAB-DISCOVER-01
  - Covers: AC-022, AC-023
  - Fields: data-model.md `Capability proposal.mechanisms`, `Capability proposal.review_on`
  - Needs: ALG-INQUIRY-QUESTIONS-01
  - Risk: Standard
  - Proof: `cargo test -p qip-expansion`; a replayed year, a gap covered by existing parts, a capability with no measured use
  - Break: propose a new component for a gap that existing parts cover

## Phase 8: Polish & Cross-Cutting Concerns

None. Each task documents its own behavior.

## Phase 9: User Story 6 - Keep the working rules of earlier designs (Priority: P2)

**Goal**: no useful old rule is lost.

**Independent Test**: one made-up case for each rule.

- [ ] T007 [US6] Enforce 4 working rules, each with its own made-up case, in `backend/crates/services/qip-world-model/src/working_rules.rs` (new)
  - Key: ALG-LAB-KEPT-01
  - Covers: AC-024, AC-025
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-world-model working_rules`; rules `RR-L19`, `RR-L20`, `RR-L21`, `RR-L47`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked

## Dependencies & Execution Order

- T001 comes first for experiments. T002 needs it.
- T003, T004, T005 and T006 do not need the register.
- The rule tasks come last and need T001.

## Parallel Example

```text
At the start:   T001, T004, T005 (separate crates)
Later:          T003 after the gateway; T006 after questions
```

## Implementation Strategy

**First useful result**: T001 with one existing strategy family registered in shadow.
**Then** T002 and T003, then T004, T005 and T006.
