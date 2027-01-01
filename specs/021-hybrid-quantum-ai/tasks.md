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

## Phase 10: User Story 7 - Close what a full reading found missing (Priority: P2)

**Goal**: parts of the blueprint that no story above covers.

**Independent Test**: the made-up case named in each condition.

- [ ] T008 [US7] Calibrate the quantum laboratory each month and refuse runs that do not fit in memory, in `backend/images/quantum-lab/calibration/` (new)
  - Key: ALG-QUANTUM-CALIBRATE-01
  - Covers: AC-021 to AC-023
  - Needs: ALG-QUANTUM-IMAGE-01
  - Risk: Standard
  - Proof: `python3 -m unittest discover backend/images/quantum-lab/calibration`; each condition with its made-up case, once kept and once broken
  - Break: mark a miss of 12% as good
- [ ] T009 [US7] Watch four quantum triggers and open a technology evaluation when one fires, in `backend/crates/libs/qip-quantum/src/four_triggers.rs` (new)
  - Key: ALG-QUANTUM-WATCH-01
  - Covers: AC-024 to AC-026
  - Needs: ALG-QUANTUM-JUDGE-01
  - Risk: Standard
  - Proof: `cargo test -p qip-quantum four_triggers`; each condition with its made-up case, once kept and once broken
  - Break: fire on a claim at a toy size
- [ ] T010 [US7] Keep code breaking and sensitive data out of the quantum laboratory, in `backend/crates/libs/qip-quantum/src/no_code_breaking.rs` (new)
  - Key: ALG-QUANTUM-NOCODES-01
  - Covers: AC-027, AC-028
  - Needs: ALG-QUANTUM-PROBLEM-01
  - Risk: High
  - Proof: `cargo test -p qip-quantum no_code_breaking`; each condition with its made-up case, once kept and once broken
  - Break: accept the problem under another name
- [ ] T011 [US7] Hold a verdict for each of the seven further quantum domains and forbid a win with a missing entry, in `backend/crates/libs/qip-quantum/src/seven_domains.rs` (new)
  - Key: ALG-QUANTUM-SEVEN-01
  - Covers: AC-029 to AC-032
  - Needs: ALG-QUANTUM-JUDGE-01, ALG-QUANTUM-METHODS-01
  - Risk: Standard
  - Proof: `cargo test -p qip-quantum seven_domains`; each condition with its made-up case, once kept and once broken
  - Break: write advantage while the queue time is unknown

## Phase 11: User Story 8 - Bring its brains to life (Priority: P2)

**Goal**: each brain answers from its own inputs, keeps its own memory, is judged from outside and fails as written.

**Independent Test**: made-up inputs, a planted case and a switched-off brain.

- [ ] T012 [US8] Build the Quantum brain, whose purpose is written as "Decide where quantum methods may help, and find out", with the inputs "Formulations, baselines, access state", the outputs "Experiments, verdicts, quantum-inspired methods" and a memory of its own: "Circuit and verdict history", in `backend/crates/services/qip-mesh/src/brains/quantum.rs` (new)
  - Key: ALG-QUANTUM-BRAIN-35
  - Covers: AC-033 to AC-036
  - Needs: ALG-REGION-BRAINS-01, ALG-QUANTUM-METHODS-01
  - Risk: Standard
  - Proof: `cargo test -p qip-mesh brains::quantum`; the planted case, an input removed, the brain switched off, a case from its memory found again; measure: advantage claims that survive review; fastest path `EP-6`; first methods to try: Section 56.4
  - Break: plan a run because one is possible

## Phase 12: User Story 9 - Prove this feature against the blueprint's own lists (Priority: P2)

**Goal**: failures are survived, forms and records keep their rules, and worked examples come out the same.

**Independent Test**: each entry of the lists once, with made-up data.

- [ ] T013 [US9] Plant the failures `FM-069` to `FM-073` (quantum) one at a time and check signal, first response, warning and recovery, in `backend/crates/tests/qip-acceptance/tests/drills_quantum_01.rs` (new)
  - Key: ALG-QUANTUM-DRILL-01
  - Covers: AC-037, AC-038
  - Needs: ALG-QUANTUM-JUDGE-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test drills_quantum_01`; each entry of §47.7 once, on a test copy with made-up data; a silent failure
  - Break: let one failure pass without its signal and still report the drill as good
- [ ] T014 [US9] Test the interfaces `IF-75`, `IF-76` and the record kinds `DE-86` against Appendices B and C, in `backend/crates/tests/qip-acceptance/tests/forms_quantum.rs` (new)
  - Key: ALG-QUANTUM-FORMS-01
  - Covers: AC-039, AC-040
  - Needs: T003, T005, T006
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test forms_quantum`; each message right, wrong, old and twice; each record kind written, changed and ended
  - Break: let a changed record overwrite the one before it
- [ ] T015 [US9] Run the figures of `WE-08`, `WE-38`, `WE-47` through the finished parts, in `backend/crates/tests/qip-acceptance/tests/examples_quantum.rs` (new)
  - Key: ALG-QUANTUM-EXAMPLES-01
  - Covers: AC-041
  - Needs: ALG-QUANTUM-JUDGE-01
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test examples_quantum`; every figure, every refusal and every waiting time of the example, on made-up data
  - Break: round a difference away

## Dependencies & Execution Order

- T001 first, then T002. T004 follows T002, T005 follows T004.
- T003 waits for the owner's answer on languages. T006 needs only T001.
- The rule tasks come last and need T001.
- The stories added by the full reading of the blueprint come after the tasks they name in *Needs*.

## Parallel Example

```text
After T001:  T002 and T006
Later:       T004 and T003
```

## Implementation Strategy

**First useful result**: T001 and T002 over the methods that already exist.
**Then** T004, T005 and T006. T003 when `OD-LANGS` is answered.
