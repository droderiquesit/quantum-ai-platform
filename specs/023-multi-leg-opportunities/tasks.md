# Tasks: Opportunities with Many Legs

**Input**: Design documents from `specs/023-multi-leg-opportunities/`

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

## Phase 3: User Story 1 - Keep one honest graph (Priority: P1) 🎯 MVP

**Goal**: no opportunity rests on an old price or a false likeness.

**Independent Test**: plant a stale edge and a near-twin contract.

- [ ] T001 [US1] Put age, probability and proof on edges and leave out the stale and unproven, in `backend/crates/edge/qip-arbitrage/src/graph.rs`
  - Key: ALG-PLANS-EDGES-01
  - Covers: AC-001, AC-002, AC-003, AC-018
  - Fields: data-model.md `Edge.seen_at`, `Edge.proof`, `Edge.costs`, `Edge.probability`
  - Needs: ALG-REFLEX-TERMS-01
  - Risk: Standard
  - Proof: `cargo test -p qip-arbitrage`; a stale edge, near-twin contracts, each cost visible; existing search tests pass unchanged; a planted new venue
  - Break: keep the last price of a stale edge

## Phase 4: User Story 2 - Value the whole, with its failures (Priority: P1)

**Goal**: value includes failure.

**Independent Test**: value one plan with four legs by hand.

- [ ] T002 [US2] Sum over outcomes with dependence and all costs, for 2 to 20 legs, in `backend/crates/edge/qip-arbitrage/src/netedge.rs`
  - Key: ALG-PLANS-VALUE-01
  - Covers: AC-004, AC-005, AC-006
  - Fields: data-model.md `Plan.expected_value`
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-arbitrage`; a four-leg plan computed by hand, independent against dependent legs, 21 legs
  - Break: multiply independent probabilities
- [ ] T003 [P] [US2] Count only money and stock that are in place in `backend/crates/services/qip-treasury/src/funding.rs`
  - Key: ALG-PLANS-MONEY-01
  - Covers: AC-007
  - Fields: data-model.md `Money need.in_place`
  - Needs: none
  - Risk: High
  - Proof: `cargo test -p qip-treasury`; money in transit, two plans for one stock
  - Break: count money that will arrive today

## Phase 5: User Story 3 - Know the exit before the start (Priority: P1)

**Goal**: every bad ending was chosen beforehand.

**Independent Test**: check all partial states of a plan with eight legs.

- [ ] T004 [US3] Store an action and bound for each partial state, reserve the worst and act at deadlines, in `backend/crates/services/qip-execution-engine/src/multileg.rs`
  - Key: ALG-PLANS-EXITS-01
  - Covers: AC-008 to AC-011, AC-017
  - Fields: data-model.md `Plan.actions`, `Plan.reserved_loss`, `Leg.deadline`
  - Needs: T002, T003, ALG-EXECUTE-ORDERS-01
  - Risk: High
  - Proof: `cargo test -p qip-execution-engine`; all 255 states of eight legs, one missing action, a million random courses, a market gap named as such; random partial amounts and unknown legs, twenty-leg plans with failures
  - Break: reserve the expected loss

## Phase 6: User Story 4 - Work across regions (Priority: P2)

**Goal**: regions act together without waiting for each other.

**Independent Test**: run a plan with two legs in each of two simulated regions and cut the link at each step.

- [ ] T005 [US4] Lead a plan over two regions, treat silence as no and finish alone after a cut, in `backend/crates/edge/qip-peer-link/src/saga.rs`
  - Key: ALG-PLANS-TWO-01
  - Covers: AC-012, AC-013, AC-014
  - Fields: data-model.md `Plan.round`, `Plan.leader`
  - Needs: T004, ALG-REGION-EXCHANGE-01
  - Risk: High
  - Proof: `cargo test -p qip-peer-link`; a cut at every step, an old round, two leaders; `cargo test -p qip-acceptance --test mesh_lane` unchanged, so no fast path waits for the plan
  - Break: start when half have answered

## Phase 7: User Story 5 - Learn from each plan (Priority: P2)

**Goal**: each plan corrects the next.

**Independent Test**: compare 1,000 simulated plans with their values.

- [ ] T006 [US5] Show expected against realized by part and correct probabilities, with journeys in `backend/crates/tests/qip-acceptance/tests/plan_journeys.rs` (new)
  - Key: ALG-PLANS-COMPARE-01
  - Covers: AC-015, AC-016
  - Needs: T005
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test plan_journeys`; 1,000 simulated plans, a kind whose value is gone
  - Break: compare only completed plans

## Phase 8: Polish & Cross-Cutting Concerns

None. Each task documents its own behavior.

## Phase 9: User Story 6 - Keep the working rules of earlier designs (Priority: P2)

**Goal**: no useful old rule is lost.

**Independent Test**: one made-up case for each rule.

- [ ] T007 [US6] Enforce 1 working rules, each with its own made-up case, in `backend/crates/edge/qip-arbitrage/src/working_rules.rs` (new)
  - Key: ALG-PLANS-KEPT-01
  - Covers: AC-019, AC-020
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-arbitrage working_rules`; rules `RR-M50`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked

## Dependencies & Execution Order

- T001, T002 and T004 follow each other. T003 is free. T005 needs T004. T006 closes.
- The rule tasks come last and need T001.

## Parallel Example

```text
At the start:  T003
Later:         none; each step uses the one before
```

## Implementation Strategy

**First useful result**: T001 and T002, which show how much today's candidates are worth once failure counts.
**Then** T003 and T004, then T005 and T006.
