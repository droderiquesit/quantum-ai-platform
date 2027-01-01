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

## Phase 10: User Story 7 - Close what a full reading found missing (Priority: P2)

**Goal**: parts of the blueprint that no story above covers.

**Independent Test**: the made-up case named in each condition.

- [ ] T008 [US7] Tell the forms of one thing apart in the graph and end every search on time, in `backend/crates/edge/qip-arbitrage/src/forms_of_one_thing.rs` (new)
  - Key: ALG-PLANS-FORMSOF-01
  - Covers: AC-021 to AC-023
  - Needs: ALG-PLANS-EDGES-01
  - Risk: Standard
  - Proof: `cargo test -p qip-arbitrage forms_of_one_thing`; each condition with its made-up case, once kept and once broken
  - Break: join settled and unsettled dollars
- [ ] T009 [US7] Treat a surprising profit as an error first, and measure how long each kind of edge lives, in `backend/crates/edge/qip-arbitrage/src/surprising_profit.rs` (new)
  - Key: ALG-PLANS-SURPRISE-01
  - Covers: AC-024 to AC-027
  - Needs: ALG-PLANS-EDGES-01, ALG-PLANS-COMPARE-01
  - Risk: High
  - Proof: `cargo test -p qip-arbitrage surprising_profit`; each condition with its made-up case, once kept and once broken
  - Break: take the large gain as the best plan
- [ ] T010 [US7] Reproduce the worked plan with its five courses, and put the riskiest leg first, in `backend/crates/edge/qip-arbitrage/src/worked_plan.rs` (new)
  - Key: ALG-PLANS-COURSES-01
  - Covers: AC-028 to AC-032
  - Needs: ALG-PLANS-VALUE-01, ALG-PLANS-EXITS-01
  - Risk: Standard
  - Proof: `cargo test -p qip-arbitrage worked_plan`; each condition with its made-up case, once kept and once broken
  - Break: reserve the average loss and not the worst

## Phase 11: User Story 8 - Bring its brains to life (Priority: P2)

**Goal**: each brain answers from its own inputs, keeps its own memory, is judged from outside and fails as written.

**Independent Test**: made-up inputs, a planted case and a switched-off brain.

- [ ] T011 [US8] Build the Arbitrage brain, whose purpose is written as "Find and plan price inconsistencies across two to many legs", with the inputs "Opportunity graph", the outputs "Ranked plans with partial-fill rules" and a memory of its own: "Edge life by type", in `backend/crates/services/qip-mesh/src/brains/arbitrage.rs` (new)
  - Key: ALG-PLANS-BRAIN-11
  - Covers: AC-033 to AC-036
  - Needs: ALG-REGION-BRAINS-01, ALG-PLANS-VALUE-01
  - Risk: High
  - Proof: `cargo test -p qip-mesh brains::arbitrage`; the planted case, an input removed, the brain switched off, a case from its memory found again; measure: net profit per plan, unwind rate; fastest path `EP-2`; first methods to try: Cycle search, mixed-integer search, fill models
  - Break: leave one fee out of the sum

## Phase 12: User Story 9 - Prove this feature against the blueprint's own lists (Priority: P2)

**Goal**: failures are survived, forms and records keep their rules, and worked examples come out the same.

**Independent Test**: each entry of the lists once, with made-up data.

- [ ] T012 [US9] Test the interfaces `IF-72`, `IF-83`, `IF-93` and the record kinds `DE-89`, `DE-90`, `DE-95` against Appendices B and C, in `backend/crates/tests/qip-acceptance/tests/forms_plans.rs` (new)
  - Key: ALG-PLANS-FORMS-01
  - Covers: AC-037, AC-038
  - Needs: T006
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test forms_plans`; each message right, wrong, old and twice; each record kind written, changed and ended
  - Break: let a changed record overwrite the one before it

## Dependencies & Execution Order

- T001, T002 and T004 follow each other. T003 is free. T005 needs T004. T006 closes.
- The rule tasks come last and need T001.
- The stories added by the full reading of the blueprint come after the tasks they name in *Needs*.

## Parallel Example

```text
At the start:  T003
Later:         none; each step uses the one before
```

## Implementation Strategy

**First useful result**: T001 and T002, which show how much today's candidates are worth once failure counts.
**Then** T003 and T004, then T005 and T006.
