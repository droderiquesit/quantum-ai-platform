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

## Dependencies & Execution Order

- T001 comes first. T002, T004 and T005 need only it.
- T003 also waits for lineage and for approvals that can be revoked.
- T006 needs nothing from this feature.
- The rule tasks come last and need T001.

## Parallel Example

```text
At the start:   T001 beside T006
After T001:   T005 beside T002 or T004 (those two share a crate, one at a time)
```

## Implementation Strategy

**First useful result**: T001 and T004 in shadow. Existing forecasts get a schedule and an overdue list.
**Then** T002 and T003, then T005 and T006.
