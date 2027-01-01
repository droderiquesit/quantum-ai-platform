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

## Phase 10: User Story 7 - Close what a full reading found missing (Priority: P2)

**Goal**: parts of the blueprint that no story above covers.

**Independent Test**: the made-up case named in each condition.

- [ ] T008 [US7] Look each quarter for missing kinds of understanding with eleven fixed questions, tried on past decisions, in `backend/crates/services/qip-world-model/src/missing_abilities.rs` (new)
  - Key: ALG-LAB-MISSING-01
  - Covers: AC-026 to AC-028
  - Needs: ALG-LAB-DISCOVER-01
  - Risk: Standard
  - Proof: `cargo test -p qip-world-model missing_abilities`; each condition with its made-up case, once kept and once broken
  - Break: accept an ability that was never tried on past decisions
- [ ] T009 [US7] Score those who object like those who forecast, and look at random for questions nobody thought of, in `backend/crates/services/qip-world-model/src/objector_scores.rs` (new)
  - Key: ALG-LAB-OBJECTORS-01
  - Covers: AC-029 to AC-031
  - Needs: ALG-LAB-CHALLENGE-01
  - Risk: Standard
  - Proof: `cargo test -p qip-world-model objector_scores`; each condition with its made-up case, once kept and once broken
  - Break: count three copies as three opinions
- [ ] T010 [US7] Review every confirmatory study with the nine questions and catch planted false discoveries, in `backend/crates/services/qip-world-model/src/nine_questions.rs` (new)
  - Key: ALG-LAB-NINE-01
  - Covers: AC-032 to AC-035
  - Needs: ALG-LAB-REGISTER-01
  - Risk: Standard
  - Proof: `cargo test -p qip-world-model nine_questions`; each condition with its made-up case, once kept and once broken
  - Break: report the best of many tries alone
- [ ] T011 [US7] Report each quarter what research changed and what a validated finding cost, in `backend/crates/services/qip-world-model/src/research_report.rs` (new)
  - Key: ALG-LAB-REPORT-01
  - Covers: AC-036, AC-037
  - Needs: ALG-LAB-REGISTER-01
  - Risk: Standard
  - Proof: `cargo test -p qip-world-model research_report`; each condition with its made-up case, once kept and once broken
  - Break: leave out studies without a result
- [ ] T012 [US7] Pass each validated finding through a commercialization screen, in `backend/crates/services/qip-world-model/src/finding_screen.rs` (new)
  - Key: ALG-LAB-SCREEN-01
  - Covers: AC-038 to AC-040
  - Needs: ALG-LAB-REGISTER-01
  - Risk: Standard
  - Proof: `cargo test -p qip-world-model finding_screen`; each condition with its made-up case, once kept and once broken
  - Break: publish before the rights are settled
- [ ] T013 [US7] Keep a graph of research relations and find beliefs that rest on one study, in `backend/crates/services/qip-world-model/src/research_graph.rs` (new)
  - Key: ALG-LAB-GRAPH-01
  - Covers: AC-041 to AC-044
  - Needs: ALG-MEMORY-RELATIONS-01, ALG-LAB-REGISTER-01
  - Risk: Standard
  - Proof: `cargo test -p qip-world-model research_graph`; each condition with its made-up case, once kept and once broken
  - Break: count two papers on one data set as two studies
- [ ] T014 [US7] Match methods of one field with problems of another and test the ten listed combinations, in `backend/crates/services/qip-world-model/src/method_matching.rs` (new)
  - Key: ALG-LAB-COMBINE-01
  - Covers: AC-045 to AC-047
  - Needs: ALG-INQUIRY-QUESTIONS-01, ALG-LAB-REGISTER-01
  - Risk: Standard
  - Proof: `cargo test -p qip-world-model method_matching`; each condition with its made-up case, once kept and once broken
  - Break: drop a combination that failed without a record
- [ ] T015 [US7] Keep signed scenario sets for the economy that feed every other model, in `backend/crates/services/qip-world-model/src/economy_scenarios.rs` (new)
  - Key: ALG-LAB-ECONOMY-01
  - Covers: AC-048 to AC-050
  - Needs: ALG-LAB-SIMULATE-01
  - Risk: Standard
  - Proof: `cargo test -p qip-world-model economy_scenarios`; each condition with its made-up case, once kept and once broken
  - Break: serve an overdue set without its mark
- [ ] T016 [US7] Keep one driver model for each owned company and check it against its past and its next month, in `backend/crates/services/qip-world-model/src/company_drivers.rs` (new)
  - Key: ALG-LAB-DRIVERS-01
  - Covers: AC-051 to AC-053
  - Needs: ALG-LAB-SIMULATE-01
  - Risk: Standard
  - Proof: `cargo test -p qip-world-model company_drivers`; each condition with its made-up case, once kept and once broken
  - Break: fit the model on the month it is checked with
- [ ] T017 [US7] Model customers as flows and refuse a forecast above the level they can reach, in `backend/crates/services/qip-world-model/src/customer_flows.rs` (new)
  - Key: ALG-LAB-CHURN-01
  - Covers: AC-054 to AC-056
  - Needs: ALG-LAB-SIMULATE-01
  - Risk: Standard
  - Proof: `cargo test -p qip-world-model customer_flows`; each condition with its made-up case, once kept and once broken
  - Break: let customers grow without a ceiling
- [ ] T018 [US7] Model service queues and staffing by formula and by events, in `backend/crates/services/qip-world-model/src/queues.rs` (new)
  - Key: ALG-LAB-QUEUES-01
  - Covers: AC-057 to AC-059
  - Needs: ALG-LAB-SIMULATE-01
  - Risk: Standard
  - Proof: `cargo test -p qip-world-model queues`; each condition with its made-up case, once kept and once broken
  - Break: plan for the average hour only
- [ ] T019 [US7] Keep daily models of platform cost and of model routes, and publish their error, in `backend/crates/services/qip-world-model/src/cost_models.rs` (new)
  - Key: ALG-LAB-COSTMODEL-01
  - Covers: AC-060 to AC-062
  - Needs: ALG-LAB-SIMULATE-01, ALG-ALLOC-COST-01
  - Risk: Standard
  - Proof: `cargo test -p qip-world-model cost_models`; each condition with its made-up case, once kept and once broken
  - Break: correct the forecast after the month ends
- [ ] T020 [US7] Require enough simulated paths for a stated precision before a large decision, in `backend/crates/services/qip-world-model/src/enough_paths.rs` (new)
  - Key: ALG-LAB-PATHS-01
  - Covers: AC-063 to AC-065
  - Needs: ALG-LAB-SIMULATE-01
  - Risk: Standard
  - Proof: `cargo test -p qip-world-model enough_paths`; each condition with its made-up case, once kept and once broken
  - Break: round the needed number down to what was run

## Phase 11: User Story 8 - Bring its brains to life (Priority: P2)

**Goal**: each brain answers from its own inputs, keeps its own memory, is judged from outside and fails as written.

**Independent Test**: made-up inputs, a planted case and a switched-off brain.

- [ ] T021 [US8] Build the Scientific Research brain, whose purpose is written as "Ask and test scientific questions with possible value", with the inputs "Literature, data sets, instruments of partners", the outputs "Findings, null results, inventions" and a memory of its own: "Experiment registry", in `backend/crates/services/qip-mesh/src/brains/scientific_research.rs` (new)
  - Key: ALG-LAB-BRAIN-32
  - Covers: AC-066 to AC-069
  - Needs: ALG-REGION-BRAINS-01, ALG-LAB-REGISTER-01
  - Risk: Standard
  - Proof: `cargo test -p qip-mesh brains::scientific_research`; the planted case, an input removed, the brain switched off, a case from its memory found again; measure: replication, citations by decisions; fastest path `EP-7`; first methods to try: Simulation, active learning, domain models
  - Break: search until something looks like an effect
- [ ] T022 [US8] Build the Simulation brain, whose purpose is written as "Build worlds to try decisions in", with the inputs "Distributions, agents, rules", the outputs "Simulated outcomes with uncertainty" and a memory of its own: "Validation results", in `backend/crates/services/qip-mesh/src/brains/simulation.rs` (new)
  - Key: ALG-LAB-BRAIN-36
  - Covers: AC-069 to AC-072
  - Needs: ALG-REGION-BRAINS-01, ALG-LAB-SIMULATE-01
  - Risk: Standard
  - Proof: `cargo test -p qip-mesh brains::simulation`; the planted case, an input removed, the brain switched off, a case from its memory found again; measure: coverage of real outcomes; fastest path `EP-5`; first methods to try: Monte Carlo, agent-based, discrete event
  - Break: return the average without the warning

## Phase 12: User Story 9 - Prove this feature against the blueprint's own lists (Priority: P2)

**Goal**: failures are survived, forms and records keep their rules, and worked examples come out the same.

**Independent Test**: each entry of the lists once, with made-up data.

- [ ] T023 [US9] Plant the failures `FM-029` to `FM-040` (scientific and research) one at a time and check signal, first response, warning and recovery, in `backend/crates/tests/qip-acceptance/tests/drills_lab_01.rs` (new)
  - Key: ALG-LAB-DRILL-01
  - Covers: AC-073, AC-074
  - Needs: ALG-LAB-REGISTER-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test drills_lab_01`; each entry of §47.4 once, on a test copy with made-up data; a silent failure
  - Break: let one failure pass without its signal and still report the drill as good
- [ ] T024 [US9] Test the interfaces `IF-20`, `IF-21`, `IF-23`, `IF-24` and the record kinds `DE-17`, `DE-18`, `DE-21`, `DE-22`, `DE-23` against Appendices B and C, in `backend/crates/tests/qip-acceptance/tests/forms_lab.rs` (new)
  - Key: ALG-LAB-FORMS-01
  - Covers: AC-075, AC-076
  - Needs: T002, T003, T004, T005, T006
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test forms_lab`; each message right, wrong, old and twice; each record kind written, changed and ended
  - Break: let a changed record overwrite the one before it
- [ ] T025 [US9] Run the figures of `WE-09` through the finished parts, in `backend/crates/tests/qip-acceptance/tests/examples_lab.rs` (new)
  - Key: ALG-LAB-EXAMPLES-01
  - Covers: AC-077
  - Needs: ALG-LAB-REGISTER-01
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test examples_lab`; every figure, every refusal and every waiting time of the example, on made-up data
  - Break: round a difference away

## Dependencies & Execution Order

- T001 comes first for experiments. T002 needs it.
- T003, T004, T005 and T006 do not need the register.
- The rule tasks come last and need T001.
- The stories added by the full reading of the blueprint come after the tasks they name in *Needs*.

## Parallel Example

```text
At the start:   T001, T004, T005 (separate crates)
Later:          T003 after the gateway; T006 after questions
```

## Implementation Strategy

**First useful result**: T001 with one existing strategy family registered in shadow.
**Then** T002 and T003, then T004, T005 and T006.
