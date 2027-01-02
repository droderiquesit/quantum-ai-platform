# Tasks: Global Treasury Desk

**Input**: Design documents from `specs/029-global-treasury/`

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

## Phase 3: User Story 1 - Know every road (Priority: P1) 🎯 MVP

**Goal**: every way to send money is known, with its true cost.

**Independent Test**: build sheets for three roads, four currencies and two holidays from made-up facts.

- [ ] T001 [P] [US1] Keep dated road sheets that learn from real trips, in `backend/crates/services/qip-capital-fabric/src/road_sheets.rs` (new)
  - Key: ALG-TREASURY-ROADS-01
  - Covers: AC-001, AC-002, AC-005
  - Fields: data-model.md `Road sheet.read_on`, `Road sheet.fee`, `Road sheet.rate_gap`, `Road sheet.real_costs`
  - Needs: none
  - Risk: Standard
  - Proof: `cargo test -p qip-capital-fabric road_sheets`; a missing fee, a price of 31 days, terms of 91 days, ten trips dearer than the list
  - Break: offer a road whose sheet is too old
- [ ] T002 [P] [US1] Put each currency in its group by dated facts, in `backend/crates/services/qip-capital-fabric/src/currency_sheets.rs` (new)
  - Key: ALG-TREASURY-CURRENCY-01
  - Covers: AC-003, AC-004
  - Fields: data-model.md `Currency sheet.group`, `Currency sheet.deciding_fact`
  - Needs: none
  - Risk: Standard
  - Proof: `cargo test -p qip-capital-fabric currency_sheets`; five currencies, one fact that worsens, one that improves, a renamed currency
  - Break: let a currency move up without a person
- [ ] T003 [US1] Look ahead at three closes a day with the calendars of both ends, in `backend/crates/services/qip-capital-fabric/src/three_looks.rs` (new)
  - Key: ALG-TREASURY-LOOKS-01
  - Covers: AC-006, AC-025
  - Fields: data-model.md `Road sheet.cutoffs`, `Road sheet.closed_days`
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-capital-fabric three_looks`; three time zones, a holiday at each end, a weekend, a change to summer time
  - Break: count the holidays of one end only

## Phase 4: User Story 2 - Choose the best road, or none (Priority: P1)

**Goal**: the best road is found, or the trip is avoided.

**Independent Test**: replay `WE-50` and plant one cheaper road for each reason to refuse it.

- [ ] T004 [P] [US2] Net debts, reuse money and watch for places with one road, in `backend/crates/services/qip-capital-fabric/src/avoid_trip.rs` (new)
  - Key: ALG-TREASURY-AVOID-01
  - Covers: AC-007, AC-008, AC-015
  - Needs: T001, ALG-LEDGER-ENTITIES-01, ALG-LEDGER-TIMING-01
  - Risk: High
  - Proof: `cargo test -p qip-capital-fabric avoid_trip`; 8,000 against 5,000 with and without an agreement, money that arrives in time and too late, two roads of one provider
  - Break: net without a filed agreement
- [ ] T005 [US2] Compare roads by whole cost and throw out the bad ones with a reason, over the choice of `needs.rs`, in `backend/crates/services/qip-capital-fabric/src/road_finder.rs` (new)
  - Key: ALG-TREASURY-FINDER-01
  - Covers: AC-009 to AC-012, AC-014
  - Fields: data-model.md `Movement.roads`
  - Needs: T004, T003, T002, ALG-AUTH-LIMITS-01
  - Risk: High
  - Proof: `cargo test -p qip-capital-fabric road_finder`; `WE-50` for 5, 15, 16 and 60 days to the cent, a cheaper road planted for each reason to refuse
  - Break: leave out the way back
- [ ] T006 [US2] Compare four ways to have an asset somewhere else, with tax, in `backend/crates/services/qip-capital-fabric/src/asset_ways.rs` (new)
  - Key: ALG-TREASURY-ASSETS-01
  - Covers: AC-013
  - Needs: T005, ALG-MARKETS-HEDGE-01
  - Risk: Standard
  - Proof: `cargo test -p qip-capital-fabric asset_ways`; shares, a bond, a coin and a future, one with a large tax bill
  - Break: forget the tax of selling

## Phase 5: User Story 3 - Add any place the same way (Priority: P1)

**Goal**: a new place needs facts, not programs.

**Independent Test**: add a third made-up place of each type with sheets only.

- [ ] T007 [US3] Lead a new place through ten steps in order, in `backend/crates/services/qip-capital-fabric/src/new_place.rs` (new)
  - Key: ALG-TREASURY-PLACES-01
  - Covers: AC-016 to AC-018, AC-020, AC-021
  - Fields: data-model.md `Place file.steps`, `Place file.exit_road`, `Place file.legal_answer`
  - Needs: T001, T002, T012, ALG-EXECUTE-LAW-01
  - Risk: High
  - Proof: `cargo test -p qip-capital-fabric new_place`; each step skipped once, no way out, no legal answer, five practice events, a first trip that returns short
  - Break: open a range before the small trip is matched
- [ ] T008 [US3] Describe the ten types of place as data and add a third of each type that may be used without new code, in `backend/crates/services/qip-capital-fabric/src/place_types.rs` (new)
  - Key: ALG-TREASURY-TYPES-01
  - Covers: AC-019
  - Fields: data-model.md `Place file.type`
  - Needs: T007, ALG-EXECUTE-SHEETS-01
  - Risk: Standard
  - Proof: `cargo test -p qip-capital-fabric place_types`; three made-up places of nine types read from files, and an exchange without an operator that stays closed
  - Break: write a rule for one named provider
- [ ] T009 [P] [US3] Compare banks, travel accounts, brokers, keepers and treasury software by job, in `backend/crates/services/qip-capital-fabric/src/platform_jobs.rs` (new)
  - Key: ALG-TREASURY-PLATFORMS-01
  - Covers: AC-022, AC-023
  - Fields: data-model.md `Place file.custodian`
  - Needs: T001
  - Risk: Standard
  - Proof: `cargo test -p qip-capital-fabric platform_jobs`; three made-up candidates for a job, one without an exit, a suite that costs more than the hours it saves
  - Break: give one place two jobs

## Phase 6: User Story 4 - Know when to move (Priority: P1)

**Goal**: money moves for a reason, and in time.

**Independent Test**: run one made-up week in three regions.

- [ ] T010 [US4] Propose a movement only for one of eight signs, or a person's order, and only when it is worth it, in `backend/crates/services/qip-capital-fabric/src/move_signs.rs` (new)
  - Key: ALG-TREASURY-SIGNS-01
  - Covers: AC-024, AC-026 to AC-028
  - Fields: data-model.md `Movement.reason`
  - Needs: T005, ALG-LEDGER-SUPPLY-01, ALG-ALLOC-ALLOCATE-01
  - Risk: High
  - Proof: `cargo test -p qip-capital-fabric move_signs`; each sign once, a need at 60% and at 10%, a better use at 1.9 and 2.1 times the cost, a weak bank
  - Break: propose a movement without a sign
- [ ] T011 [US4] Say in one sentence for each region what is short, idle and proposed, in `backend/crates/services/qip-capital-fabric/src/move_signs.rs`
  - Key: ALG-TREASURY-MORNING-01
  - Covers: AC-029
  - Needs: T010
  - Risk: Standard
  - Proof: `cargo test -p qip-capital-fabric move_signs`; a region that is short, one that is idle, one with nothing to do, one without data
  - Break: say that all is well when a balance is missing

## Phase 7: User Story 5 - Follow every dollar (Priority: P1)

**Goal**: no dollar is ever lost from sight.

**Independent Test**: send 10,000 made-up movements through every order of events.

- [ ] T012 [P] [US5] Give each movement one number and one state from need to matched statements, in place of the simpler supply move, in `backend/crates/services/qip-capital-fabric/src/movements.rs` (new)
  - Key: ALG-TREASURY-MOVES-01
  - Covers: AC-030 to AC-032, AC-034, AC-035, AC-054
  - Fields: data-model.md `Movement.number`, `Movement.state`, `Movement.approval`
  - Needs: ALG-LEDGER-STATEMENT-01, ALG-LEDGER-SUPPLY-01
  - Risk: High
  - Proof: `cargo test -p qip-capital-fabric movements`; 10,000 random orders of arrivals, delays, returns, repeats and lost answers; a replay after two years
  - Break: send again after a lost answer
- [ ] T013 [US5] Show the same money in five views that must agree, in `backend/crates/services/qip-capital-fabric/src/five_views.rs` (new)
  - Key: ALG-TREASURY-VIEWS-01
  - Covers: AC-033
  - Needs: T012
  - Risk: High
  - Proof: `cargo test -p qip-capital-fabric five_views`; 30 places, 12 currencies, one planted difference for each view
  - Break: leave money on its way out of one view
- [ ] T014 [US5] Add up foreign accounts each day and warn before the reporting line, in `backend/crates/services/qip-treasury/src/foreign_accounts.rs` (new)
  - Key: ALG-TREASURY-FOREIGN-01
  - Covers: AC-036
  - Needs: T013, ALG-LEDGER-FOREIGN-01
  - Risk: Standard
  - Proof: `cargo test -p qip-treasury foreign_accounts`; three accounts of $2,000, $3,000 and $3,100, one that is foreign only by its legal entity, a year's highest balance
  - Break: look at each account alone

## Phase 8: User Story 6 - Borrow with open eyes (Priority: P2)

**Goal**: a loan is taken with open eyes, or not at all.

**Independent Test**: offer six made-up loans, four of them with a hidden trap.

- [ ] T015 [P] [US6] Compare loan offers by whole yearly cost with their dangers apart, in `backend/crates/services/qip-treasury/src/loan_offers.rs` (new)
  - Key: ALG-TREASURY-OFFERS-01
  - Covers: AC-037
  - Fields: data-model.md `Loan offer.yearly_cost`, `Loan offer.guarantee`, `Loan offer.call_right`
  - Needs: none
  - Risk: High
  - Proof: `cargo test -p qip-treasury loan_offers`; six offers, low interest with high fees, early leaving, unused money, a guarantee; each cost counted by two methods
  - Break: leave fees out of the yearly cost
- [ ] T016 [US6] Refuse a loan that fails one of four questions or has a forbidden purpose, and prepare papers for a person, in `backend/crates/services/qip-treasury/src/loan_questions.rs` (new)
  - Key: ALG-TREASURY-QUESTIONS-01
  - Covers: AC-038 to AC-042, AC-045
  - Fields: data-model.md `Loan offer.answers`, `Loan offer.purpose`
  - Needs: T015, ALG-LEDGER-LOANS-01, ALG-AUTH-LIMITS-01
  - Risk: Restricted
  - Proof: `cargo test -p qip-treasury loan_questions`; each question failed once, each forbidden purpose, a bridge cheaper than the other road, a draw without `OD-BORROW`
  - Break: accept one source of repayment
- [ ] T017 [US6] Follow each signed loan: how far security may fall before the lender asks for more, what may still be drawn, and what changes next, in `backend/crates/services/qip-treasury/src/call_distance.rs` (new)
  - Key: ALG-TREASURY-CALLS-01
  - Covers: AC-043, AC-055
  - Needs: ALG-LEDGER-LOANS-01
  - Risk: High
  - Proof: `cargo test -p qip-treasury call_distance`; distances of 81%, 50%, 49%, 35%, 34%, 20% and 19%, a rate that changes in 30 days, a missing price, two loans on one security
  - Break: count the same security for two loans
- [ ] T018 [US6] Count ready money for a bad week in its order, in `backend/crates/services/qip-treasury/src/ready_money.rs` (new)
  - Key: ALG-TREASURY-LADDER-01
  - Covers: AC-044
  - Needs: T013, T017, ALG-LEDGER-IDLE-01
  - Risk: High
  - Proof: `cargo test -p qip-treasury ready_money`; a line that is cancelled, bad-day prices, money on its way, a bill that ends tomorrow
  - Break: count a line that the lender may cancel

## Phase 9: User Story 7 - Survive any one failure (Priority: P1)

**Goal**: one failure never sinks the company.

**Independent Test**: plant each of the thirteen dangers once.

- [ ] T019 [US7] Give each of thirteen dangers a limit and an act, in `backend/crates/services/qip-capital-fabric/src/thirteen_dangers.rs` (new)
  - Key: ALG-TREASURY-DANGERS-01
  - Covers: AC-046 to AC-049
  - Fields: data-model.md `Money limit.value`, `Money limit.set_by`, `Money limit.act`
  - Needs: T010, T013, T017, ALG-AUTH-LIMITS-01
  - Risk: High
  - Proof: `cargo test -p qip-capital-fabric thirteen_dangers`; each danger once, a limit lowered and raised by software, a stranger's money, growth after 89 and 90 days
  - Break: let software raise a limit

## Phase 10: User Story 8 - See it and trust it (Priority: P2)

**Goal**: the owner sees it all and can trust it.

**Independent Test**: run the made-up year and open the page.

- [ ] T020 [US8] Play a made-up year and prove that nothing can reach a real provider, in `backend/crates/tests/qip-acceptance/tests/treasury_year.rs` (new)
  - Key: ALG-TREASURY-YEAR-01
  - Covers: AC-051, AC-052
  - Needs: T019, T011, T008, T006, T016, T018, T014, T009
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test treasury_year`; 12 currencies, 30 places, holidays of six countries, `WE-50`, a search for any way out to the network
  - Break: give the desk a way to the network, or plan a trip without the holiday of the other end
- [ ] T021 [P] [US8] Test the proposal interface `IF-95` and the record kinds `DE-106`, `DE-107`, `DE-108` against Appendices B and C, in `backend/crates/tests/qip-acceptance/tests/forms_treasury.rs` (new)
  - Key: ALG-TREASURY-FORMS-01
  - Covers: AC-053
  - Needs: T005, T012, T015
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test forms_treasury`; a valid, a wrong, an old and a repeated message of each kind
  - Break: accept an old sheet
- [ ] T022 [US8] Show map, list, movements on the way and loans in `frontend/portal/src/apps/treasury/world/` (new)
  - Key: ALG-TREASURY-PAGE-01
  - Covers: AC-050
  - Needs: T020, ALG-SHELL-SUITES-01
  - Risk: Standard
  - Proof: `npx playwright test tests/treasury-world.spec.ts`; phone and desk, nothing to do, a late movement, a near call, missing data; the words PAPER TRADING on every screen
  - Break: show money on its way as free

## Phase 11: Polish & Cross-Cutting Concerns

None. Each task documents its own behavior.

## Dependencies & Execution Order

- T001 and T002 first, then T003 and T004, then T005.
- T012 can start beside them; T007 needs it. T015 is free, T016 and T017 need the loan register.
- T010 needs T005. T019 joins roads, views and calls. T020 closes, T022 follows.

## Parallel Example

```text
At the start:  T001, T002, T015, T012
Later:         T007 beside T005, T017 beside T010
```

## Implementation Strategy

**First useful result**: T001, T002, T003, T004 and T005 replay `WE-50`: the owner reads which road is best and why.
**Then** T012 and T013, T010, T007 and T008, the loan tasks, T019, T020 and T022.
