# Tasks: Fast Paths and Compiled Knowledge

**Input**: Design documents from `specs/020-fast-paths/`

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

## Phase 3: User Story 1 - See the market exactly (Priority: P1) 🎯 MVP

**Goal**: nobody acts on a broken picture.

**Independent Test**: replay a recorded day with planted gaps.

- [ ] T001 [P] [US1] Carry silence after a gap to every reader and prove replay byte for byte in `backend/crates/edge/qip-orderbook/src/book.rs`
  - Key: ALG-REFLEX-BOOKS-01
  - Covers: AC-001, AC-002
  - Needs: none
  - Risk: Standard
  - Proof: `cargo test -p qip-orderbook`; a recorded day with planted gaps, two replays; existing book tests pass unchanged
  - Break: keep the last price after a gap
- [ ] T002 [P] [US1] Keep instrument terms by date and demand a proof for equality in `backend/crates/libs/qip-financial/src/instrument_versions.rs` (new)
  - Key: ALG-REFLEX-TERMS-01
  - Covers: AC-003, AC-004
  - Fields: data-model.md `Instrument version.from`, `Instrument version.same_as`, `Instrument version.result_rule`
  - Needs: none
  - Risk: Standard
  - Proof: `cargo test -p qip-financial`; a change of lot size, near-twin contracts
  - Break: match contracts by name

## Phase 4: User Story 2 - Turn slow knowledge into a pack (Priority: P1)

**Goal**: each pack states its own limits.

**Independent Test**: compile one teacher and plant an input outside its range.

- [ ] T003 [US2] Wrap an artifact with range, longest time, parents, end date and an outside signature in `backend/crates/edge/qip-strategy/src/pack.rs` (new)
  - Key: ALG-REFLEX-PACK-01
  - Covers: AC-006, AC-007, AC-008
  - Fields: data-model.md `Pack.input_range`, `Pack.longest_time`, `Pack.parents`, `Pack.ends_at`, `Pack.signature`
  - Needs: T007
  - Risk: High
  - Proof: `cargo test -p qip-strategy`; each part missing, one changed byte, an input outside the range, an expired pack, a self-signed one
  - Break: use the nearest value inside the range
- [ ] T004 [US2] Judge the student against the teacher on data neither has seen in `backend/crates/services/qip-training/src/distill.rs`
  - Key: ALG-REFLEX-DISTILL-01
  - Covers: AC-005
  - Needs: T003, ALG-ASSURE-VAULT-01, T007
  - Risk: Standard
  - Proof: `cargo test -p qip-training`; a student that keeps too little, a test row seen in training
  - Break: judge on the training data

## Phase 5: User Story 3 - Never wait (Priority: P1)

**Goal**: fast never depends on slow.

**Independent Test**: remove every slow service while orders are simulated.

- [ ] T005 [US3] Refuse a fast crate that can reach a network, model or quantum crate, and drop entries past the budget, in `backend/crates/tests/qip-acceptance/tests/fast_path_journeys.rs` (new)
  - Key: ALG-REFLEX-NOWAIT-01
  - Covers: AC-009, AC-010, AC-011
  - Needs: T003
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test fast_path_journeys`; a planted dependency, all slow services removed, a path past its budget
  - Break: queue late entries for the next turn

## Phase 6: User Story 4 - Quote both sides with care (Priority: P2)

**Goal**: quotes survive better-informed traders.

**Independent Test**: run informed simulated traders against the quotes.

- [ ] T006 [US4] Skew by stock, widen and leave on toxicity and withdraw before announcements in `backend/crates/services/qip-execution-engine/src/quoting.rs`
  - Key: ALG-REFLEX-QUOTE-01
  - Covers: AC-012 to AC-015
  - Fields: data-model.md `Strategy state.stock`
  - Needs: T003
  - Risk: High
  - Proof: `cargo test -p qip-execution-engine`; informed simulated traders, a stock limit, an announcement, a place-and-cancel pattern refused; simulated venue only
  - Break: keep quoting until the loss limit

## Phase 7: User Story 5 - Know the real speed (Priority: P2)

**Goal**: speed is a measurement.

**Independent Test**: measure on recorded peak load.

- [ ] T007 [P] [US5] Write a speed record with its conditions, refuse a slower release, and show *not measured* otherwise, in `backend/crates/edge/qip-strategy/src/speed.rs` (new)
  - Key: ALG-REFLEX-SPEED-01
  - Covers: AC-016, AC-017
  - Fields: data-model.md `Speed record.hardware`, `Speed record.load`, `Speed record.tail`, `Speed record.measured_at`
  - Needs: none
  - Risk: Standard
  - Proof: `cargo test -p qip-strategy`; a record without hardware, a slower pack, a missing record
  - Break: show the average

## Phase 8: Polish & Cross-Cutting Concerns

None. Each task documents its own behavior.

## Dependencies & Execution Order

- T001, T002 and T007 start alone. T003 needs T007. T004, T005 and T006 need T003.
- T007 comes before T003 and T004, because both refuse a slower release by its record.

## Parallel Example

```text
At the start:  T001, T002, T003 (separate crates)
Later:         T004, T005, T006
```

## Implementation Strategy

**First useful result**: T003 around one strategy that already runs on paper.
**Then** T005, T001 and T002, then T004, T006 and T007.
