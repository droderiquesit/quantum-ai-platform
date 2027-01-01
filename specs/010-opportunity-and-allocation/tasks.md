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

- [ ] T008 [US7] Enforce 7 working rules, each with its own made-up case, in `backend/crates/services/qip-opportunity-engine/src/working_rules_1.rs` (new)
  - Key: ALG-ALLOC-KEPT-01
  - Covers: AC-038
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-opportunity-engine working_rules_1`; rules `RR-W01`, `RR-W02`, `RR-W03`, `RR-W04`, `RR-W05`, `RR-W06`, `RR-W07`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked
- [ ] T009 [US7] Enforce 7 working rules, each with its own made-up case, in `backend/crates/services/qip-opportunity-engine/src/working_rules_2.rs` (new)
  - Key: ALG-ALLOC-KEPT-02
  - Covers: AC-039, AC-040
  - Needs: T008
  - Risk: High
  - Proof: `cargo test -p qip-opportunity-engine working_rules_2`; rules `RR-W08`, `RR-W21`, `RR-W23`, `RR-W24`, `RR-W25`, `RR-W26`, `RR-W37`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked

## Phase 11: User Story 8 - Close what a full reading found missing (Priority: P2)

**Goal**: parts of the blueprint that no story above covers.

**Independent Test**: the made-up case named in each condition.

- [ ] T010 [US8] Keep the score honest: inaction, opposed pairs, and estimates beside results, in `backend/crates/services/qip-opportunity-engine/src/honest_score.rs` (new)
  - Key: ALG-ALLOC-HONEST-01
  - Covers: AC-041 to AC-044
  - Needs: ALG-ALLOC-RESCORE-01
  - Risk: Standard
  - Proof: `cargo test -p qip-opportunity-engine honest_score`; each condition with its made-up case, once kept and once broken
  - Break: show the estimate without the result
- [ ] T011 [US8] Stop work that costs twice its estimate, and make old activities prove their worth, in `backend/crates/services/qip-opportunity-engine/src/stop_old_work.rs` (new)
  - Key: ALG-ALLOC-SUNSET-01
  - Covers: AC-045 to AC-048
  - Needs: ALG-ALLOC-COST-01, ALG-AUTH-BUDGET-01
  - Risk: High
  - Proof: `cargo test -p qip-opportunity-engine stop_old_work`; each condition with its made-up case, once kept and once broken
  - Break: let a renewal pass without an end date
- [ ] T012 [US8] Divide tokens and owner minutes among the five groups of work and show where each thread stands, in `backend/crates/services/qip-opportunity-engine/src/five_groups.rs` (new)
  - Key: ALG-ALLOC-SHARES-01
  - Covers: AC-049 to AC-051
  - Needs: ALG-AUTH-BUDGET-01
  - Risk: Standard
  - Proof: `cargo test -p qip-opportunity-engine five_groups`; each condition with its made-up case, once kept and once broken
  - Break: raise the minutes of the owner with the money
- [ ] T013 [US8] Limit what one data query may cost, and retire data that nobody uses, in `backend/crates/services/qip-opportunity-engine/src/query_cost.rs` (new)
  - Key: ALG-ALLOC-QUERIES-01
  - Covers: AC-052 to AC-055
  - Needs: ALG-ALLOC-COST-01
  - Risk: High
  - Proof: `cargo test -p qip-opportunity-engine query_cost`; each condition with its made-up case, once kept and once broken
  - Break: set the limit after the query ran
- [ ] T014 [US8] Produce opportunity signals from the eleven listed places and filter them, in `backend/crates/services/qip-opportunity-engine/src/eleven_places.rs` (new)
  - Key: ALG-ALLOC-SIGNALS-01
  - Covers: AC-056 to AC-058
  - Needs: ALG-ALLOC-RECORD-01
  - Risk: Standard
  - Proof: `cargo test -p qip-opportunity-engine eleven_places`; each condition with its made-up case, once kept and once broken
  - Break: drop a refused signal without its reason
- [ ] T015 [US8] Spend analysis by stage, with a cost cap and a written reason why the idea may fail, in `backend/crates/services/qip-opportunity-engine/src/funnel.rs` (new)
  - Key: ALG-ALLOC-FUNNEL-01
  - Covers: AC-059 to AC-062
  - Needs: ALG-ALLOC-RECORD-01, ALG-AUTH-BUDGET-01
  - Risk: Standard
  - Proof: `cargo test -p qip-opportunity-engine funnel`; each condition with its made-up case, once kept and once broken
  - Break: let a brief pass without the reason it may fail
- [ ] T016 [US8] Run the allocation again on each trigger, check cash in every month and value stages as options, in `backend/crates/services/qip-opportunity-engine/src/rerun.rs` (new)
  - Key: ALG-ALLOC-RERUN-01
  - Covers: AC-063 to AC-065
  - Needs: ALG-ALLOC-ALLOCATE-01
  - Risk: Standard
  - Proof: `cargo test -p qip-opportunity-engine rerun`; each condition with its made-up case, once kept and once broken
  - Break: check the cash of the whole year only
- [ ] T017 [US8] Compute the cost plan for every spending ceiling from dated list prices, in `backend/crates/services/qip-opportunity-engine/src/spending_ceilings.rs` (new)
  - Key: ALG-ALLOC-CEILINGS-01
  - Covers: AC-066 to AC-069
  - Needs: ALG-ALLOC-COST-01
  - Risk: Standard
  - Proof: `cargo test -p qip-opportunity-engine spending_ceilings`; each condition with its made-up case, once kept and once broken
  - Break: count an adviser's fee inside the ceiling
- [ ] T018 [US8] Step down by rule when the operating money runs low, in `backend/crates/services/qip-opportunity-engine/src/low_money.rs` (new)
  - Key: ALG-ALLOC-LOWMONEY-01
  - Covers: AC-070 to AC-073
  - Needs: ALG-AUTH-BUDGET-01, ALG-ALLOC-COST-01
  - Risk: High
  - Proof: `cargo test -p qip-opportunity-engine low_money`; each condition with its made-up case, once kept and once broken
  - Break: stop reconciliation first because it costs most
- [ ] T019 [US8] Count what refusals, limits and permits probably saved, apart from earned value, in `backend/crates/services/qip-opportunity-engine/src/saved_by_refusal.rs` (new)
  - Key: ALG-ALLOC-SAVED-01
  - Covers: AC-074 to AC-076
  - Needs: ALG-AUTH-POLICY-01, ALG-ALLOC-RESCORE-01
  - Risk: Standard
  - Proof: `cargo test -p qip-opportunity-engine saved_by_refusal`; each condition with its made-up case, once kept and once broken
  - Break: add the estimate to the earned money
- [ ] T020 [US8] Compare the six engines of value on the same terms and say when their order changes, in `backend/crates/services/qip-opportunity-engine/src/six_engines.rs` (new)
  - Key: ALG-ALLOC-ENGINES-01
  - Covers: AC-077 to AC-079
  - Needs: ALG-ALLOC-ALLOCATE-01, ALG-ALLOC-RESCORE-01
  - Risk: Standard
  - Proof: `cargo test -p qip-opportunity-engine six_engines`; each condition with its made-up case, once kept and once broken
  - Break: compare before tax
- [ ] T021 [US8] Show the money stage we are in, what fits it, and what opens the next one, in `backend/crates/services/qip-opportunity-engine/src/money_stage.rs` (new)
  - Key: ALG-ALLOC-MONEYSTAGE-01
  - Covers: AC-080 to AC-083
  - Needs: ALG-ALLOC-WORTH-01
  - Risk: Standard
  - Proof: `cargo test -p qip-opportunity-engine money_stage`; each condition with its made-up case, once kept and once broken
  - Break: count the owner's own deposit as earned
- [ ] T022 [US8] Charge work between departments at cost, and turn a request on the board into a specification, in `backend/crates/services/qip-opportunity-engine/src/between_departments.rs` (new)
  - Key: ALG-ALLOC-DEPARTMENTS-01
  - Covers: AC-084 to AC-087
  - Needs: ALG-ALLOC-COST-01
  - Risk: Standard
  - Proof: `cargo test -p qip-opportunity-engine between_departments`; each condition with its made-up case, once kept and once broken
  - Break: use cost between two separate companies

## Phase 12: User Story 9 - Bring its brains to life (Priority: P2)

**Goal**: each brain answers from its own inputs, keeps its own memory, is judged from outside and fails as written.

**Independent Test**: made-up inputs, a planted case and a switched-off brain.

- [ ] T023 [US9] Build the Opportunity Discovery brain, whose purpose is written as "Find what nobody asked about, in any engine", with the inputs "All claims, unmet needs, price gaps, surprises", the outputs "Typed opportunities with a first estimate" and a memory of its own: "Every idea, including rejected ones", in `backend/crates/services/qip-mesh/src/brains/opportunity_discovery.rs` (new)
  - Key: ALG-ALLOC-BRAIN-08
  - Covers: AC-088 to AC-091
  - Needs: ALG-REGION-BRAINS-01, ALG-ALLOC-RECORD-01
  - Risk: Standard
  - Proof: `cargo test -p qip-mesh brains::opportunity_discovery`; the planted case, an input removed, the brain switched off, a case from its memory found again; measure: share of ideas that pass the next gate; fastest path `EP-4`; first methods to try: Novelty search, analogy, graph queries
  - Break: open all ten as new
- [ ] T024 [US9] Build the Capital Allocation brain, whose purpose is written as "Compare every use of the next dollar, in all engines", with the inputs "Opportunities, risks, commitments", the outputs "Allocation proposals, regional grants" and a memory of its own: "Allocation regrets", in `backend/crates/services/qip-mesh/src/brains/capital_allocation.rs` (new)
  - Key: ALG-ALLOC-BRAIN-14
  - Covers: AC-091 to AC-094
  - Needs: ALG-REGION-BRAINS-01, ALG-ALLOC-ALLOCATE-01
  - Risk: High
  - Proof: `cargo test -p qip-mesh brains::capital_allocation`; the planted case, an input removed, the brain switched off, a case from its memory found again; measure: realized value against do-nothing and simple rules; fastest path `EP-4`; first methods to try: Convex and integer optimization, robust programming
  - Break: leave out the use that no department asked for
- [ ] T025 [US9] Build the Resource Optimization brain, whose purpose is written as "Spend compute, data, tokens and attention where they pay", with the inputs "Costs, queues, value estimates", the outputs "Budgets, schedules, shutdowns" and a memory of its own: "Cost per result", in `backend/crates/services/qip-mesh/src/brains/resource_optimization.rs` (new)
  - Key: ALG-ALLOC-BRAIN-40
  - Covers: AC-091, AC-095 to AC-097
  - Needs: ALG-REGION-BRAINS-01, ALG-ALLOC-COST-01
  - Risk: Standard
  - Proof: `cargo test -p qip-mesh brains::resource_optimization`; the planted case, an input removed, the brain switched off, a case from its memory found again; measure: cost per accepted result; fastest path `EP-4`; first methods to try: Queueing, bandits, integer programming
  - Break: cut all jobs by the same share

## Phase 13: User Story 10 - Prove this feature against the blueprint's own lists (Priority: P2)

**Goal**: failures are survived, forms and records keep their rules, and worked examples come out the same.

**Independent Test**: each entry of the lists once, with made-up data.

- [ ] T026 [US10] Plant the failures `FM-017` to `FM-028` (economic and capital allocation) one at a time and check signal, first response, warning and recovery, in `backend/crates/tests/qip-acceptance/tests/drills_alloc_01.rs` (new)
  - Key: ALG-ALLOC-DRILL-01
  - Covers: AC-098, AC-099
  - Needs: ALG-ALLOC-ALLOCATE-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test drills_alloc_01`; each entry of §47.3 once, on a test copy with made-up data; a silent failure
  - Break: let one failure pass without its signal and still report the drill as good
- [ ] T027 [US10] Test the interfaces `IF-29`, `IF-30`, `IF-66` and the record kinds `DE-30`, `DE-31`, `DE-42` against Appendices B and C, in `backend/crates/tests/qip-acceptance/tests/forms_alloc.rs` (new)
  - Key: ALG-ALLOC-FORMS-01
  - Covers: AC-100, AC-101
  - Needs: T002, T005, T007
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test forms_alloc`; each message right, wrong, old and twice; each record kind written, changed and ended
  - Break: let a changed record overwrite the one before it
- [ ] T028 [US10] Run the figures of `WE-24` through the finished parts, in `backend/crates/tests/qip-acceptance/tests/examples_alloc.rs` (new)
  - Key: ALG-ALLOC-EXAMPLES-01
  - Covers: AC-102
  - Needs: ALG-ALLOC-ALLOCATE-01
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test examples_alloc`; every figure, every refusal and every waiting time of the example, on made-up data
  - Break: round a difference away

## Dependencies & Execution Order

- T001 and T004 do not depend on each other. T003 and T002 need T001. T005 needs T004. T006 needs T003 and T004. T007 needs T006.
- Real runs wait for the owner's settings; the published example does not.
- The rule tasks come last and need T001.
- The stories added by the full reading of the blueprint come after the tasks they name in *Needs*.

## Parallel Example

```text
At the start:   T001 beside T004 (separate crates)
After T001:   T003 beside T002
```

## Implementation Strategy

**First useful result**: T004. The platform already spends, so its bill is the first real use.
**Then** T001 and T003 on the published example, then T002 and T005.
