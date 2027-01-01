# Tasks: One Laboratory for AI and Quantum Methods

**Input**: Design documents from `specs/021-hybrid-quantum-ai/`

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

## Phase 3: User Story 1 - One problem, every method (Priority: P1) 🎯 MVP

**Goal**: methods meet on equal terms.

**Independent Test**: send one allocation problem to three methods.

- [ ] T001 [US1] Give all methods one problem by digest and return the classical answer at the deadline in `backend/crates/libs/qip-quantum/src/gateway.rs`
  - Key: ALG-QUANTUM-PROBLEM-01
  - Covers: AC-001, AC-002, AC-003
  - Fields: data-model.md `Problem.digest`, `Problem.budget`, `Problem.deadline`
  - Needs: none
  - Risk: Standard
  - Proof: `cargo test -p qip-quantum`; a step that fails, one that waits, a budget used up; existing gateway tests pass unchanged
  - Break: wait for the quantum step

## Phase 4: User Story 2 - Say what really ran (Priority: P1)

**Goal**: no one mistakes a simulation for hardware.

**Independent Test**: run one circuit in each way available.

- [ ] T002 [US2] Refuse a run without its kind of computation and conditions, and carry the label into every export, in `backend/crates/libs/qip-quantum/src/benchmark.rs` and `backend/crates/services/qip-quantum-profit/src/job.rs`
  - Key: ALG-QUANTUM-LABEL-01
  - Covers: AC-004 to AC-007
  - Fields: data-model.md `Run.computation`, `Run.versions`, `Run.seed`, `Run.imitates`
  - Needs: T001, ALG-LAB-QUANTUM-01
  - Risk: High
  - Proof: `cargo test -p qip-quantum -p qip-quantum-profit`; each condition missing, an export, a hardware request without access
  - Break: label the virtual machine as hardware
- [ ] T003 [US2] Package Google's simulation tools in `backend/images/quantum-lab/` (new) and exchange files with digests, with TensorFlow Quantum in a separate image
  - Key: ALG-QUANTUM-IMAGE-01
  - Covers: AC-004, AC-006
  - Fields: data-model.md `Run.settings`, `Run.repeats`
  - Needs: T002, OD-LANGS
  - Risk: Standard
  - Proof: Build of the image without network at run time; one circuit repeated from its record with the same seed; a changed digest refused
  - Break: read results without checking the digest

## Phase 5: User Story 3 - Compare honestly (Priority: P1)

**Goal**: an advantage is real or not claimed.

**Independent Test**: plant a badly tuned baseline.

- [ ] T004 [US3] Demand a tuned baseline, equal total cost and a repeat by another before an advantage is confirmed in `backend/crates/services/qip-quantum-profit/src/benchmark.rs`
  - Key: ALG-QUANTUM-JUDGE-01
  - Covers: AC-008, AC-009, AC-010
  - Fields: data-model.md `Verdict.repeated_by`, `Verdict.rule_fixed_at`, `Verdict.total_costs`
  - Needs: T002
  - Risk: High
  - Proof: `cargo test -p qip-quantum-profit`; a planted weak baseline, a tie, a rule written late, an author as reviewer
  - Break: count only the time of the circuit

## Phase 6: User Story 4 - Learn from trying (Priority: P2)

**Goal**: each experiment teaches the next.

**Independent Test**: choose methods for ten problems after fifty are known.

- [ ] T005 [US4] Keep wins, ties and losses by kind of problem and suggest methods from them in `backend/crates/services/qip-quantum-profit/src/methods.rs` (new)
  - Key: ALG-QUANTUM-METHODS-01
  - Covers: AC-011, AC-012, AC-013, AC-016, AC-017
  - Fields: data-model.md `Method record.losses`, `Method record.reasons`
  - Needs: T004, ALG-EVOLVE-MODELS-01
  - Risk: Standard
  - Proof: `cargo test -p qip-quantum-profit`; ten problems after fifty, a method that lost before, a hybrid model without a classical copy; one small registered comparison for each family, one hybrid training run stopped and resumed
  - Break: forget the losses

## Phase 7: User Story 5 - Keep it apart from decisions (Priority: P2)

**Goal**: operation never depends on research.

**Independent Test**: remove every quantum part and run the platform.

- [ ] T006 [P] [US5] Prove that nothing outside the laboratory needs a quantum part, and that its agents hold laboratory rights only, in `backend/crates/tests/qip-acceptance/tests/quantum_lab_journeys.rs` (new)
  - Key: ALG-QUANTUM-REMOVE-01
  - Covers: AC-014, AC-015, AC-018
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test quantum_lab_journeys`; all quantum parts removed, an agent asking for customer data; today's path behind the `OD-QUANTUM` switch is reported, not hidden; eleven contracts, one without a limit, a validator from the same team
  - Break: treat an unavailable provider as a passed test

## Phase 8: Polish & Cross-Cutting Concerns

None. Each task documents its own behavior.

## Phase 9: User Story 6 - Keep the working rules of earlier designs (Priority: P2)

**Goal**: no useful old rule is lost.

**Independent Test**: one made-up case for each rule.

- [ ] T007 [US6] Enforce 2 working rules, each with its own made-up case, in `backend/crates/libs/qip-quantum/src/working_rules.rs` (new)
  - Key: ALG-QUANTUM-KEPT-01
  - Covers: AC-019, AC-020
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-quantum working_rules`; rules `RR-L22`, `RR-L39`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked

## Dependencies & Execution Order

- T001 first, then T002. T004 follows T002, T005 follows T004.
- T003 waits for the owner's answer on languages. T006 needs only T001.
- The rule tasks come last and need T001.

## Parallel Example

```text
After T001:  T002 and T006
Later:       T004 and T003
```

## Implementation Strategy

**First useful result**: T001 and T002 over the methods that already exist.
**Then** T004, T005 and T006. T003 when `OD-LANGS` is answered.
