# Tasks: Belief and Calibration

**Input**: Design documents from `specs/007-belief-and-calibration/`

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

## Phase 3: User Story 1 - Know what a belief rests on (Priority: P1) 🎯 MVP

**Goal**: a decision can see the weakest thing it rests on.

**Independent Test**: record claims of every grade and ask for decisions of every class.

- [ ] T001 [US1] Keep claims with state, grade by weakest link, dependencies without circles and the grade needed for each decision class in `backend/crates/services/qip-belief/` (new)
  - Key: ALG-BELIEF-CLAIMS-01
  - Covers: AC-001 to AC-005, AC-015, AC-026
  - Fields: data-model.md `Claim.grade`, `Claim.evidence`, `Claim.depends_on`, `Claim.available_at`, `Claim.class_ok`, `Claim.state`
  - Needs: none
  - Risk: High
  - Proof: `cargo test -p qip-belief`; every grade against every class, a model's statement, a circle through three claims, the record down; a true passage cited for a false claim
  - Break: use the average grade

## Phase 4: User Story 2 - Compute confidence (Priority: P1)

**Goal**: confidence can be taken apart and checked.

**Independent Test**: use worked cases with copied sources and poor past accuracy.

- [ ] T002 [US2] Compute confidence from stored parts, with copies, repetition, calibration cap and age, in `backend/crates/services/qip-belief/src/confidence.rs` (new), using `backend/crates/libs/qip-evidence/src/fabric.rs` and `backend/crates/services/qip-world-model/src/lattice.rs`
  - Key: ALG-BELIEF-CONFIDENCE-01
  - Covers: AC-006 to AC-010, AC-027
  - Fields: data-model.md `Claim.confidence_parts`, `Calibration record.count`
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-belief confidence`; ten copies, the same claim again, 90% that came true 70%, 29 and 30 scored forecasts, half-life by kind; one wrong source behind both
  - Break: count each copy as new evidence

## Phase 5: User Story 3 - Correct everything downstream (Priority: P1)

**Goal**: one correction reaches everything.

**Independent Test**: retract planted sources and count what is found.

- [ ] T003 [US3] Carry a retraction to every dependent claim, proposal and unused approval, and annotate past decisions, in `backend/crates/runtime/qip-kernel/src/evidence_removal.rs` with journeys in `backend/crates/tests/qip-acceptance/tests/belief_journeys.rs` (new)
  - Key: ALG-BELIEF-CORRECT-01
  - Covers: AC-011 to AC-014, AC-031
  - Needs: T001, ALG-MEMORY-LINEAGE-01, ALG-AUTH-WARRANT-01, ALG-EVIDENCE-DELETE-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test belief_journeys`; dependents at depth 1, 2 and 10, an open proposal, an approval in use at that moment, time to the last one, which fails the run above the target of the specification; an assumption that fails overnight
  - Break: stop after the first level

## Phase 6: User Story 4 - Forecast and be scored (Priority: P1)

**Goal**: every forecast meets its outcome.

**Independent Test**: replay a year of forecasts with known endings.

- [ ] T004 [P] [US4] Issue, lock, score once and list overdue forecasts against a fixed dull alternative, and retire weak types, in `backend/crates/services/qip-belief/src/forecast.rs` (new), fed by `backend/crates/services/qip-prediction/src/scoring.rs` and `backend/crates/services/qip-learning-engine/src/evaluation.rs`
  - Key: ALG-BELIEF-FORECAST-01
  - Covers: AC-016 to AC-020, AC-028, AC-029, AC-030
  - Fields: data-model.md `Forecast.distribution`, `Forecast.resolves_on`, `Forecast.truth_source`, `Forecast.baseline`, `Forecast.cutoff`, `Forecast.score`
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-belief forecast`; a replayed year, an edit after cutoff, a missing outcome, a corrected outcome, a type without skill; a point forecast offered to a D2 decision; another reader who asks for it; a set of short questions beside two long ones
  - Break: choose the dull alternative at scoring

## Phase 7: User Story 5 - Keep contradictions in the open (Priority: P2)

**Goal**: conflicts are visible and have a next step.

**Independent Test**: plant differences of unit, period, name and fact.

- [ ] T005 [P] [US5] Type contradictions, keep them open and block decisions of class D3 and above in `backend/crates/services/qip-reasoning-engine/src/contradiction.rs`
  - Key: ALG-BELIEF-CONFLICT-01
  - Covers: AC-021, AC-022
  - Fields: data-model.md `Contradiction.type`, `Contradiction.resolution`
  - Needs: T001
  - Risk: Standard
  - Proof: `cargo test -p qip-reasoning-engine`; planted differences of unit, period, definition, subject and time, one real conflict
  - Break: resolve a real conflict by averaging

## Phase 8: User Story 6 - Say what we caused (Priority: P2)

**Goal**: credit needs a design.

**Independent Test**: use simulated histories with a known effect and with none.

- [ ] T006 [P] [US6] Require a design, give an interval and run placebo and negative-control tests in `backend/crates/services/qip-agency/src/causal.rs`
  - Key: ALG-BELIEF-CAUSE-01
  - Covers: AC-023, AC-024, AC-025
  - Fields: data-model.md `Causal estimate.design`, `Causal estimate.interval`, `Causal estimate.refutations`, `Causal estimate.status`
  - Needs: none
  - Risk: Standard
  - Proof: `cargo test -p qip-agency causal`; simulated data with a known effect, with none, and with a hidden cause; coverage printed
  - Break: keep the effect when the placebo also shows one

## Phase 9: Polish & Cross-Cutting Concerns

None. Each task documents its own behavior.

## Phase 10: User Story 7 - Keep the working rules of earlier designs (Priority: P2)

**Goal**: no useful old rule is lost.

**Independent Test**: one made-up case for each rule.

- [ ] T007 [US7] Enforce 7 working rules, each with its own made-up case, in `backend/crates/services/qip-belief/src/working_rules_1.rs` (new)
  - Key: ALG-BELIEF-KEPT-01
  - Covers: AC-032
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-belief working_rules_1`; rules `RR-L14`, `RR-L15`, `RR-L16`, `RR-L25`, `RR-L30`, `RR-L42`, `RR-L43`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked
- [ ] T008 [US7] Enforce 7 working rules, each with its own made-up case, in `backend/crates/services/qip-belief/src/working_rules_2.rs` (new)
  - Key: ALG-BELIEF-KEPT-02
  - Covers: AC-033, AC-034
  - Needs: T007
  - Risk: High
  - Proof: `cargo test -p qip-belief working_rules_2`; rules `RR-L44`, `RR-L45`, `RR-L46`, `RR-L60`, `RR-L61`, `RR-L62`, `RR-L72`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked

## Phase 11: User Story 8 - Close what a full reading found missing (Priority: P2)

**Goal**: parts of the blueprint that no story above covers.

**Independent Test**: the made-up case named in each condition.

- [ ] T009 [US8] Show how good the thinking is: regret, coverage, cost for each right decision, speed of correction, in `backend/crates/services/qip-belief/src/thinking_quality.rs` (new)
  - Key: ALG-BELIEF-REGRET-01
  - Covers: AC-035 to AC-037
  - Needs: ALG-BELIEF-FORECAST-01
  - Risk: Standard
  - Proof: `cargo test -p qip-belief thinking_quality`; each condition with its made-up case, once kept and once broken
  - Break: give a figure for three cases
- [ ] T010 [US8] Mark a conclusion as not to be trusted on any of twelve signs, and hold it for a person, in `backend/crates/services/qip-belief/src/distrust.rs` (new)
  - Key: ALG-BELIEF-DISTRUST-01
  - Covers: AC-038 to AC-041
  - Needs: ALG-BELIEF-CONFIDENCE-01
  - Risk: High
  - Proof: `cargo test -p qip-belief distrust`; each condition with its made-up case, once kept and once broken
  - Break: show the mark and still let it act

## Phase 12: User Story 9 - Bring its brains to life (Priority: P2)

**Goal**: each brain answers from its own inputs, keeps its own memory, is judged from outside and fails as written.

**Independent Test**: made-up inputs, a planted case and a switched-off brain.

- [ ] T011 [US9] Build the Causal brain, whose purpose is written as "Separate causes from coincidence; advise on interventions", with the inputs "Graph, experiments, natural tests", the outputs "Effect estimates, intervention plans" and a memory of its own: "Causal graph versions", in `backend/crates/services/qip-mesh/src/brains/causal.rs` (new)
  - Key: ALG-BELIEF-BRAIN-22
  - Covers: AC-042 to AC-045
  - Needs: ALG-REGION-BRAINS-01, ALG-BELIEF-CAUSE-01
  - Risk: Standard
  - Proof: `cargo test -p qip-mesh brains::causal`; the planted case, an input removed, the brain switched off, a case from its memory found again; measure: predicted against measured effects; fastest path `EP-6`; first methods to try: Structural causal models, instruments, difference in differences
  - Break: report the correlation as an effect
- [ ] T012 [US9] Build the Behavioral brain, whose purpose is written as "Understand how people decide: crowds, customers, counterparties and ourselves", with the inputs "Flows, surveys, aggregate behavior, own decisions", the outputs "Crowding, sentiment, own biases" and a memory of its own: "Bias log of the enterprise", in `backend/crates/services/qip-mesh/src/brains/behavioral.rs` (new)
  - Key: ALG-BELIEF-BRAIN-23
  - Covers: AC-045 to AC-048
  - Needs: ALG-REGION-BRAINS-01, ALG-BELIEF-CLAIMS-01
  - Risk: Standard
  - Proof: `cargo test -p qip-mesh brains::behavioral`; the planted case, an input removed, the brain switched off, a case from its memory found again; measure: predictions of crowd moves, fewer repeated biases; fastest path `EP-4`; first methods to try: Choice models, sequence models
  - Break: build a profile of one named customer
- [ ] T013 [US9] Build the Geopolitical brain, whose purpose is written as "Follow conflict, elections, sanctions, trade and regulation", with the inputs "News, official acts, expert sources", the outputs "Event probabilities, exposure by country" and a memory of its own: "Timelines of events", in `backend/crates/services/qip-mesh/src/brains/geopolitical.rs` (new)
  - Key: ALG-BELIEF-BRAIN-24
  - Covers: AC-045, AC-049 to AC-051
  - Needs: ALG-REGION-BRAINS-01, ALG-BELIEF-FORECAST-01
  - Risk: Standard
  - Proof: `cargo test -p qip-mesh brains::geopolitical`; the planted case, an input removed, the brain switched off, a case from its memory found again; measure: event calibration; fastest path `EP-3`; first methods to try: Event coding, scenario trees, language models with citations
  - Break: treat the first report as a fact

## Phase 13: User Story 10 - Prove this feature against the blueprint's own lists (Priority: P2)

**Goal**: failures are survived, forms and records keep their rules, and worked examples come out the same.

**Independent Test**: each entry of the lists once, with made-up data.

- [ ] T014 [US10] Plant the failures `FM-041` to `FM-050` (intelligence and epistemics) one at a time and check signal, first response, warning and recovery, in `backend/crates/tests/qip-acceptance/tests/drills_belief_01.rs` (new)
  - Key: ALG-BELIEF-DRILL-01
  - Covers: AC-052, AC-053
  - Needs: ALG-BELIEF-CORRECT-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test drills_belief_01`; each entry of §47.5 once, on a test copy with made-up data; a silent failure
  - Break: let one failure pass without its signal and still report the drill as good
- [ ] T015 [US10] Test the interfaces `IF-19`, `IF-22` and the record kinds `DE-16`, `DE-19`, `DE-20`, `DE-24` against Appendices B and C, in `backend/crates/tests/qip-acceptance/tests/forms_belief.rs` (new)
  - Key: ALG-BELIEF-FORMS-01
  - Covers: AC-054, AC-055
  - Needs: T002, T003, T004, T005, T006
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test forms_belief`; each message right, wrong, old and twice; each record kind written, changed and ended
  - Break: let a changed record overwrite the one before it

## Dependencies & Execution Order

- T001 comes first. T002, T004 and T005 need only it.
- T003 also waits for lineage and for approvals that can be revoked.
- T006 needs nothing from this feature.
- The rule tasks come last and need T001.
- The stories added by the full reading of the blueprint come after the tasks they name in *Needs*.

## Parallel Example

```text
At the start:   T001 beside T006
After T001:   T005 beside T002 or T004 (those two share a crate, one at a time)
```

## Implementation Strategy

**First useful result**: T001 and T004 in shadow. Existing forecasts get a schedule and an overdue list.
**Then** T002 and T003, then T005 and T006.
