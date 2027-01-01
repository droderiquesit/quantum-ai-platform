# Tasks: Opportunity and Allocation

**Input**: Design documents from `specs/010-opportunity-and-allocation/`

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

## Phase 3: User Story 1 - Describe every opportunity the same way (Priority: P1) 🎯 MVP

**Goal**: unlike choices stand side by side in the same terms.

**Independent Test**: enter the six published candidates and rebuild the published table.

- [ ] T001 [US1] Keep opportunities of any class with sixteen criteria, cautious defaults, named options and doing nothing in `backend/crates/services/qip-opportunity-engine/src/record.rs` (new)
  - Key: ALG-ALLOC-RECORD-01
  - Covers: AC-001 to AC-007, AC-028
  - Fields: data-model.md `Opportunity.criteria`, `Opportunity.comparator`, `Opportunity.state`, `Opportunity.reason`
  - Needs: none
  - Risk: Standard
  - Proof: `cargo test -p qip-opportunity-engine`; the six published candidates, an unknown for each criterion in turn, a vague strategic claim, a profitable unlawful case, an unclassified one; a credit that expires
  - Break: give strategic value without an option a number above zero

## Phase 4: User Story 2 - Keep what was refused (Priority: P2)

**Goal**: the ranking is measured, not admired.

**Independent Test**: re-score a year of refusals against known outcomes.

- [ ] T002 [US2] Compare refusals and advances with outcomes and with a simple rule in `backend/crates/services/qip-opportunity-engine/src/rescore.rs` (new)
  - Key: ALG-ALLOC-RESCORE-01
  - Covers: AC-008, AC-009
  - Needs: T001
  - Risk: Standard
  - Proof: `cargo test -p qip-opportunity-engine rescore`; a year of synthetic outcomes, one in which the simple rule wins
  - Break: leave refusals out of the comparison

## Phase 5: User Story 3 - Choose the best combination (Priority: P1)

**Goal**: the owner sees the best plan and its close rivals.

**Independent Test**: rebuild the published allocation and its 36 possible combinations.

- [ ] T003 [US3] Choose among real uses under owner limits, listing near-ties, binding limits and the price of each, in `backend/crates/services/qip-capital/src/uses.rs` (new), with the journeys in `backend/crates/tests/qip-acceptance/tests/allocation_journeys.rs` (new)
  - Key: ALG-ALLOC-ALLOCATE-01
  - Covers: AC-010 to AC-016, AC-024, AC-029
  - Fields: data-model.md `Allocation run.near_ties`, `Allocation run.limit_prices`, `Allocation run.gap`, `Allocation run.missing`
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-capital`; the published example with all changed limits, full listing against the solver on 1,000 random problems, no feasible plan, every missing setting, an unverified candidate; existing capital tests pass unchanged; two contradicting answers; wealth on both sides of the amount
  - Break: hide plans within 5% of the best

## Phase 6: User Story 4 - See where money goes (Priority: P1)

**Goal**: every dollar spent has a reason.

**Independent Test**: replay a provider's bill with known labels.

- [ ] T004 [P] [US4] Give every bill line an owner, compare invoices, forecast the month and mark what is not measured in `backend/crates/services/qip-money-engine/src/spend.rs` (new), with wider keys in `backend/crates/services/qip-cost-router/src/ledger.rs`
  - Key: ALG-ALLOC-COST-01
  - Covers: AC-017 to AC-021, AC-025, AC-026
  - Fields: data-model.md `Cost record.owner`, `Cost record.measurement`
  - Needs: none
  - Risk: Standard
  - Proof: `cargo test -p qip-money-engine -p qip-cost-router`; a synthetic export with missing labels, a duplicate line, late data, a month that passes the ceiling; an account without a provider limit; spending at the edge of each ceiling
  - Break: show an unmeasured cost as zero

## Phase 7: User Story 5 - Ask whether it was worth it (Priority: P3)

**Goal**: the platform proves it is worth its cost.

**Independent Test**: run a test quarter with cost above value.

- [ ] T005 [US5] Compare each quarter's cost with verified value, counted once and shared, and propose the next lower ceiling in `backend/crates/services/qip-money-engine/src/worth.rs` (new)
  - Key: ALG-ALLOC-WORTH-01
  - Covers: AC-022, AC-023, AC-027, AC-030
  - Fields: data-model.md `Value record.shares`
  - Needs: T004
  - Risk: Standard
  - Proof: `cargo test -p qip-money-engine worth`; a quarter below cost, the same dollar claimed twice, value without evidence; the published example at $3.1 million and at $200,000 under decision; a year below Treasury bills
  - Break: count a shared dollar for each claimant

## Phase 8: Polish & Cross-Cutting Concerns

None. Each task documents its own behavior.

## Phase 9: User Story 6 - Every department knows the others (Priority: P1)

**Goal**: one honest picture of the whole company.

**Independent Test**: replay the example month of §65.3 and follow one dollar from payment to last use.

- [ ] T006 [US6] Build one card for each department from books, costs and needs, with three walls, in `backend/crates/services/qip-money-engine/src/company_board.rs` (new)
  - Key: ALG-ALLOC-BOARD-01
  - Covers: AC-031, AC-032, AC-035, AC-036
  - Fields: data-model.md `Department card.environment`, `Department card.verified`
  - Needs: T004, T003, ALG-LEDGER-TIMING-01
  - Risk: High
  - Proof: `cargo test -p qip-money-engine company_board`; twelve planted needs, a paper profit, an old card, a question through each wall
  - Break: add a paper result to real earnings
- [ ] T007 [US6] Divide collected profit in the fixed order and follow every earmark to its end in `backend/crates/services/qip-money-engine/src/earmarks.rs` (new)
  - Key: ALG-ALLOC-EARMARK-01
  - Covers: AC-033, AC-034, AC-037
  - Fields: data-model.md `Earmark.minor`, `Earmark.source_payment`, `Earmark.use_by`
  - Needs: T006, ALG-LEDGER-BUCKETS-01
  - Risk: Restricted
  - Proof: `cargo test -p qip-money-engine earmarks`; the example month to the cent, a loss month, a payment returned later, an unused earmark, no signed shares
  - Break: divide before a payment is matched

## Phase 10: User Story 7 - Keep the working rules of earlier designs (Priority: P2)

**Goal**: no useful old rule is lost.

**Independent Test**: one made-up case for each rule.

- [ ] T008 [US7] Enforce 8 working rules, each with its own made-up case, in `backend/crates/services/qip-opportunity-engine/src/working_rules_1.rs` (new)
  - Key: ALG-ALLOC-KEPT-01
  - Covers: AC-038
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-opportunity-engine working_rules_1`; rules `RR-W01`, `RR-W02`, `RR-W03`, `RR-W04`, `RR-W05`, `RR-W06`, `RR-W07`, `RR-W08`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked
- [ ] T009 [US7] Enforce 7 working rules, each with its own made-up case, in `backend/crates/services/qip-opportunity-engine/src/working_rules_2.rs` (new)
  - Key: ALG-ALLOC-KEPT-02
  - Covers: AC-039, AC-040
  - Needs: T008
  - Risk: High
  - Proof: `cargo test -p qip-opportunity-engine working_rules_2`; rules `RR-W09`, `RR-W21`, `RR-W23`, `RR-W24`, `RR-W25`, `RR-W26`, `RR-W37`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked

## Dependencies & Execution Order

- T001 and T004 do not depend on each other. T003 and T002 need T001. T005 needs T004. T006 needs T003 and T004. T007 needs T006.
- Real runs wait for the owner's settings; the published example does not.
- The rule tasks come last and need T001.

## Parallel Example

```text
At the start:   T001 beside T004 (separate crates)
After T001:   T003 beside T002
```

## Implementation Strategy

**First useful result**: T004. The platform already spends, so its bill is the first real use.
**Then** T001 and T003 on the published example, then T002 and T005.
