# Tasks: Capital Manager and Global Treasury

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

## Phase 11: User Story 9 - Let working money flow (Priority: P1)

**Goal**: working money moves all day, by itself, when it pays.

**Independent Test**: plan the day of `WE-51` on simulated wallets, exchanges and a multi-asset bank; the full year also needs story 10.

- [ ] T023 [US9] Keep the flow mandate, its stages and its end, in `backend/crates/services/qip-capital-fabric/src/flow_mandate.rs` (new)
  - Key: ALG-TREASURY-MANDATE-01
  - Covers: AC-056, AC-057, AC-074, AC-076, AC-078
  - Fields: data-model.md `Flow mandate.ends_on`, `Flow mandate.limits`, `Flow mandate.signed_by`
  - Needs: T012, ALG-AUTH-SERVICE-01, ALG-AUTH-LIMITS-01
  - Risk: Restricted
  - Proof: `cargo test -p qip-capital-fabric flow_mandate`; each term passed by one cent or one transfer, the last minute, a try to widen, money called home on days 1, 7 and 8 after the end, silence at renewal
  - Break: let software widen a term
- [ ] T024 [P] [US9] Describe hub, exchanges, wallets, brokers, multi-asset bank and edge with three speeds, in `backend/crates/services/qip-capital-fabric/src/flow_network.rs` (new)
  - Key: ALG-TREASURY-NETWORK-01
  - Covers: AC-058, AC-059
  - Needs: T008, T005
  - Risk: High
  - Proof: `cargo test -p qip-capital-fabric flow_network`; a venue that works with a keeper and one that does not, a weekend, a tax bill on Monday
  - Break: use a bank while a chain would do
- [ ] T025 [US9] Refuse moves that run in circles or eat the budget, in `backend/crates/services/qip-capital-fabric/src/flow_worth.rs` (new)
  - Key: ALG-TREASURY-WORTH-01
  - Covers: AC-061, AC-062, AC-064
  - Fields: data-model.md `Flow plan.refused`, `Flow mandate.cost_budget`
  - Needs: T023
  - Risk: High
  - Proof: `cargo test -p qip-capital-fabric flow_worth`; a gain of 1.9 and 2.1 times the cost, a return after 29 and 31 minutes, a used budget with a bill due, a price moved by our own order, three bad days
  - Break: forget the cost of the first trip
- [ ] T026 [US9] Plan all places together at every event for four time windows, in `backend/crates/services/qip-capital-fabric/src/flow_engine.rs` (new)
  - Key: ALG-TREASURY-ENGINE-01
  - Covers: AC-060
  - Fields: data-model.md `Flow plan.windows`, `Flow plan.moves`
  - Needs: T024, T025, T010, ALG-PLANS-MONEY-01
  - Risk: High
  - Proof: `cargo test -p qip-capital-fabric flow_engine`; opposite moves in one minute, two needs for the last dollar, small cases solved by trying everything, the same answer on replay
  - Break: plan each place alone
- [ ] T027 [US9] Replay the worked day and a simulated year, in `backend/crates/tests/qip-acceptance/tests/treasury_flow.rs` (new)
  - Key: ALG-TREASURY-FLOWDAY-01
  - Covers: AC-063, AC-073
  - Needs: T026, T032, T031, T033, T030
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test treasury_flow`; `WE-51` to the cent, 20 places, 4 coins, 3 chains, every term checked each minute, no way to the network
  - Break: check the terms once a day only

## Phase 12: User Story 10 - Guard the flow (Priority: P1)

**Goal**: no fault, thief or failed venue can empty the wallet.

**Independent Test**: switch off each guard once and see the next one hold.

- [ ] T028 [P] [US10] Read chains with two readers and wait for enough blocks, in `backend/crates/services/qip-capital-fabric/src/chain_state.rs` (new)
  - Key: ALG-TREASURY-CHAINS-01
  - Covers: AC-068
  - Fields: data-model.md `Coin and chain sheet.readers`, `Coin and chain sheet.fee_store`
  - Needs: ALG-MARKETS-CRYPTO-01
  - Risk: High
  - Proof: `cargo test -p qip-capital-fabric chain_state`; readers that differ, a block taken back, a chain that stops, an empty fee store
  - Break: trust one reader
- [ ] T029 [US10] Watch each dollar and euro coin and act when it slips, in `backend/crates/services/qip-capital-fabric/src/coin_health.rs` (new)
  - Key: ALG-TREASURY-COINS-01
  - Covers: AC-069
  - Needs: T023, T028
  - Risk: High
  - Proof: `cargo test -p qip-capital-fabric coin_health`; $0.996, $0.994 for four and six minutes, $0.979, a frozen coin, both coins weak at once
  - Break: treat a dollar coin as a dollar
- [ ] T030 [US10] Check pools, rehearse trades and give exact rights only, in `backend/crates/services/qip-capital-fabric/src/pool_checks.rs` (new)
  - Key: ALG-TREASURY-POOLS-01
  - Covers: AC-067
  - Fields: data-model.md `Pool sheet.changeable_by`, `Pool sheet.address`
  - Needs: T028, ALG-EXECUTE-LAW-01
  - Risk: Restricted
  - Proof: `cargo test -p qip-capital-fabric pool_checks`; an unlisted pool, a price moved by 0.29% and 0.31%, a rehearsal that differs, an open-ended right, a foreign bridge
  - Break: give an open-ended right
- [ ] T031 [US10] Write the second guard, which checks each transfer before signing and needs more than one part of the key, in `backend/crates/services/qip-risk-engine/src/wallet_rules.rs` (new)
  - Key: ALG-TREASURY-RULES-01
  - Covers: AC-065, AC-066, AC-071, AC-077
  - Needs: T023, ALG-AUTH-HALT-01, ALG-AUTH-LIMITS-01
  - Risk: Restricted
  - Proof: `cargo test -p qip-risk-engine wallet_rules`; each limit with the first guard off, one key part alone, an unknown address, a payout at a simulated exchange, a recovery key, a changed rule, a halt in the middle; simulated keys only
  - Break: sign when a rule is missing
- [ ] T032 [US10] Answer each event of the chapter and go on elsewhere, in `backend/crates/services/qip-capital-fabric/src/flow_failures.rs` (new)
  - Key: ALG-TREASURY-BREAKS-01
  - Covers: AC-070
  - Needs: T026, T029, T028, T019
  - Risk: High
  - Proof: `cargo test -p qip-capital-fabric flow_failures`; nine events alone and in pairs, with every loss against its cap
  - Break: send money into a venue that delays payouts
- [ ] T033 [US10] Keep a tax record and a lot for each swap and fee, in `backend/crates/services/qip-money-engine/src/flow_lots.rs` (new)
  - Key: ALG-TREASURY-LOTS-01
  - Covers: AC-072
  - Needs: T012, ALG-LEDGER-BOOKS-01
  - Risk: High
  - Proof: `cargo test -p qip-money-engine flow_lots`; sixty swaps in a day, a fee in coins, a move between own wallets, totals counted by two methods
  - Break: book a move between own wallets as a sale
- [ ] T034 [US10] Show the flow, its limits and the stop in `frontend/portal/src/apps/treasury/flow/` (new)
  - Key: ALG-TREASURY-FLOWPAGE-01
  - Covers: AC-075
  - Needs: T022, T027
  - Risk: Standard
  - Proof: `npx playwright test tests/treasury-flow.spec.ts`; phone and desk, a quiet day, a busy day, a halt, missing data; the words PAPER TRADING on every screen
  - Break: hide the cost of the day

## Phase 13: User Story 11 - Decide how much and from where (Priority: P1)

**Goal**: each idea gets the right size, from the place that misses it least.

**Independent Test**: replay `WE-52` with made-up calls.

- [ ] T035 [US11] Take calls for money from strategies and refuse incomplete ones, in `backend/crates/services/qip-capital/src/money_calls.rs` (new)
  - Key: ALG-TREASURY-ASK-01
  - Covers: AC-079
  - Fields: data-model.md `Call for money.loss`, `Call for money.ends`
  - Needs: T012
  - Risk: High
  - Proof: `cargo test -p qip-capital money_calls`; a full call, one without proof, loss or end, one from a stopped strategy
  - Break: accept a call without an end
- [ ] T036 [US11] Set each size to the smallest of six caps and name the one that won, in `backend/crates/services/qip-capital/src/six_caps.rs` (new)
  - Key: ALG-TREASURY-SIZE-01
  - Covers: AC-080, AC-113
  - Fields: data-model.md `Size decision.caps`, `Size decision.winner`
  - Needs: T035, T040, T023, T051
  - Risk: High
  - Proof: `cargo test -p qip-capital six_caps`; each cap as the smallest one, a stated loss of zero and a chance of 100%, a tenth of the real loss, the twelve sizes of section 69.15, a chance with no gain, two ideas that fall together, exact money and never fractions of a cent
  - Break: take the average of the caps
- [ ] T037 [US11] Choose the place that misses the money least and reserve it once under a rising number, in `backend/crates/services/qip-capital/src/giver.rs` (new) and `backend/crates/services/qip-capital/src/lead_number.rs` (new)
  - Key: ALG-TREASURY-GIVER-01
  - Covers: AC-081, AC-082
  - Fields: data-model.md `Size decision.reserved_until`, `Lead.number`
  - Needs: T036, T024, T005, T043, T023, T052
  - Risk: High
  - Proof: `cargo test -p qip-capital giver`; 10,000 random orders of calls, a place at its floor, several givers, small cases against every possible answer
  - Break: forget to reserve
- [ ] T038 [US11] Divide an idea over places and bring the money back, in `backend/crates/services/qip-capital/src/spread_and_return.rs` (new)
  - Key: ALG-TREASURY-SPREAD-01
  - Covers: AC-084
  - Needs: T037
  - Risk: High
  - Proof: `cargo test -p qip-capital spread_and_return`; three places with different room, a step that fails, an idea that ends early, a winning position left alone
  - Break: send everything to the best place
- [ ] T039 [US11] Answer each event within a second and join all parts in `backend/crates/runtime/qip-kernel/src/capital_clock.rs` (new)
  - Key: ALG-TREASURY-CLOCK-01
  - Covers: AC-083, AC-086
  - Needs: T037, T026, T043
  - Risk: High
  - Proof: `cargo test -p qip-kernel capital_clock`; 1,000 calls in a simulated day with measured times, a stop in the middle, a second copy, balances of 4, 6, 59 and 61 seconds, an old reservation number
  - Break: let the older copy go on proposing

## Phase 14: User Story 12 - Grow by the owner's risk setting (Priority: P1)

**Goal**: the owner's risk setting rules, and size follows real money.

**Independent Test**: change the setting and play a good and a bad month.

- [ ] T040 [P] [US12] Keep the three risk settings and their limits in `backend/crates/services/qip-capital/src/risk_setting.rs` (new)
  - Key: ALG-TREASURY-SETTING-01
  - Covers: AC-087, AC-088, AC-089
  - Fields: data-model.md `Risk setting.chosen_by`, `Risk setting.stop_at`
  - Needs: ALG-AUTH-LIMITS-01, ALG-AUTH-SERVICE-01
  - Risk: Restricted
  - Proof: `cargo test -p qip-capital risk_setting`; no choice, each limit passed by one cent, software asking for more, 23 and 24 hours
  - Break: treat no choice as Balanced
- [ ] T041 [US12] Let size follow money that has arrived, in `backend/crates/services/qip-capital/src/grow_steps.rs` (new)
  - Key: ALG-TREASURY-GROW-01
  - Covers: AC-090, AC-091
  - Needs: T040, ALG-LEDGER-BOOKS-01
  - Risk: High
  - Proof: `cargo test -p qip-capital grow_steps`; profit that has not arrived, tax set aside, a month of 9% and 30%, the signed sum reached, a loss, each step in size
  - Break: count profit before it arrives

## Phase 15: User Story 13 - Keep cost and tax low (Priority: P1)

**Goal**: more remains after cost and tax.

**Independent Test**: compare made-up owners in two countries.

- [ ] T042 [P] [US13] Keep tax sheets by owner, country, asset and account, in `backend/crates/services/qip-money-engine/src/tax_sheets.rs` (new)
  - Key: ALG-TREASURY-TAXES-01
  - Covers: AC-093, AC-095, AC-096
  - Fields: data-model.md `Tax sheet.adviser`, `Tax sheet.read_on`
  - Needs: T033
  - Risk: Restricted
  - Proof: `cargo test -p qip-money-engine tax_sheets`; a made-up US owner at two exchanges, a made-up UK owner, an old sheet, no adviser, a hidden way; rates are test values, not advice
  - Break: use the country of the exchange as the country of the owner
- [ ] T043 [US13] Compare ways by what remains after every cost and tax, in `backend/crates/services/qip-money-engine/src/what_remains.rs` (new)
  - Key: ALG-TREASURY-REMAINS-01
  - Covers: AC-092, AC-094
  - Needs: T042, T002
  - Risk: High
  - Proof: `cargo test -p qip-money-engine what_remains`; 365 and 366 days, three lots, a loss to use, a weak coin that must leave at once, a cheap fee with high tax
  - Break: wait for a lower tax while a coin is failing

## Phase 16: User Story 14 - Learn and explain (Priority: P2)

**Goal**: the service learns, explains itself and cannot raise its own limits.

**Independent Test**: replay a made-up year with one dishonest strategy.

- [ ] T044 [US14] Score each move, correct hopeful callers and try new versions on paper, in `backend/crates/services/qip-capital/src/manager_lessons.rs` (new)
  - Key: ALG-TREASURY-LESSONS-01
  - Covers: AC-097, AC-098, AC-099, AC-100
  - Needs: T039, ALG-EVOLVE-PROMOTE-01
  - Risk: Restricted
  - Proof: `cargo test -p qip-capital manager_lessons`; a flattering strategy, 29 and 30 days, a step back, an attempt on each limit
  - Break: let the learner write the risk setting
- [ ] T045 [US14] Replay the worked calls and twelve months against three simple rules, in `backend/crates/tests/qip-acceptance/tests/capital_manager.rs` (new)
  - Key: ALG-TREASURY-CAPDAY-01
  - Covers: AC-085, AC-101, AC-109
  - Needs: T039, T038, T041, T044, T027, T048, T050, T053
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test capital_manager`; `WE-52` and both endings of `WE-53` to the cent, equal shares, no moves, fixed ranges, no way to the network
  - Break: compare results before cost
- [ ] T046 [US14] Show each dollar, its reason and the risk setting, in `frontend/portal/src/apps/treasury/capital/` (new)
  - Key: ALG-TREASURY-WHYPAGE-01
  - Covers: AC-102, AC-128
  - Needs: T045, T034, T060
  - Risk: Standard
  - Proof: `npx playwright test tests/capital-manager.spec.ts`; phone and desk, a busy second, a refusal, a difference of one cent, missing data; the words PAPER TRADING on every screen; a job with one provider only shows a warning
  - Break: show a total that differs from the books

## Phase 17: User Story 15 - Catch short chances (Priority: P1)

**Goal**: short chances are caught without waiting for a trip.

**Independent Test**: replay `WE-53` in both endings.

- [ ] T047 [P] [US15] Keep ready purses, check the time and refill them, in `backend/crates/services/qip-capital/src/ready_purse.rs` (new)
  - Key: ALG-TREASURY-PURSE-01
  - Covers: AC-103, AC-104
  - Fields: data-model.md `Ready purse.size`
  - Needs: T037, T024
  - Risk: High
  - Proof: `cargo test -p qip-capital ready_purse`; two minutes left with trips of one and ten minutes, eleven purses used in the same second, an old envelope, an empty purse, a busy evening, a refill that fails
  - Break: wait for money that cannot arrive in time
- [ ] T048 [US15] Link chances so that each stands alone and one loss budget holds, in `backend/crates/services/qip-capital/src/chance_chain.rs` (new)
  - Key: ALG-TREASURY-CHAIN-01
  - Covers: AC-105, AC-106, AC-107
  - Fields: data-model.md `Chain.worst_case`
  - Needs: T047, T039
  - Risk: High
  - Proof: `cargo test -p qip-capital chance_chain`; four links with a failure at each, one chain that a strategy calls four ideas, a win that has not been paid, a venue for a person, a forbidden place
  - Break: count a win before it is paid
- [ ] T049 [P] [US15] Size collectibles by real buyers, in `backend/crates/services/qip-capital/src/collectible_size.rs` (new)
  - Key: ALG-TREASURY-RARE-01
  - Covers: AC-108
  - Needs: T036, T030
  - Risk: High
  - Proof: `cargo test -p qip-capital collectible_size`; a funded offer, an offer without money, forty real sales, three sales between two wallets, a thing that cannot be sold again
  - Break: take the asked price as the value

## Phase 18: User Story 16 - Bank a share for good (Priority: P1)

**Goal**: a share of each profit is kept for good.

**Independent Test**: say "bank 20%" and play a good and a bad month.

- [ ] T050 [P] [US16] Keep the banked share out of reach of every program, in `backend/crates/services/qip-money-engine/src/vault_share.rs` (new)
  - Key: ALG-TREASURY-BANKED-01
  - Covers: AC-110, AC-111, AC-112
  - Fields: data-model.md `Vault.opened_by`, `Vault.share`
  - Needs: ALG-ALLOC-EARMARK-01, T031
  - Risk: Restricted
  - Proof: `cargo test -p qip-money-engine vault_share`; wins and losses in one month, each program identity trying to spend, 23 and 24 hours, the month of section 65.3; simulated keys only
  - Break: let a loss take money back from the vault

## Phase 19: User Story 17 - Treat every asset and market the same way (Priority: P1)

**Goal**: every asset in every market is judged the same way.

**Independent Test**: add a made-up thirteenth kind without touching the service.

- [ ] T051 [P] [US17] Judge every kind of asset by one profile and one measure, in `backend/crates/services/qip-capital/src/asset_profiles.rs` (new)
  - Key: ALG-TREASURY-EVERY-01
  - Covers: AC-114
  - Fields: data-model.md `Asset profile.stress_loss`, `Asset profile.free_after`
  - Needs: T006, T007
  - Risk: High
  - Proof: `cargo test -p qip-capital asset_profiles`; twelve full profiles, a sold option without cover, an empty profile, a made-up thirteenth kind, a weekend
  - Break: treat an unknown stress loss as zero

## Phase 20: User Story 18 - Run it as one service that never sleeps (Priority: P1)

**Goal**: one service runs without sleeping and never promises a dollar twice.

**Independent Test**: kill the active copy at each step of a move.

- [ ] T052 [P] [US18] Keep one live picture of all money, trips and reservations, built from the books, in `backend/crates/services/qip-capital/src/live_picture.rs` (new)
  - Key: ALG-TREASURY-PICTURE-01
  - Covers: AC-116
  - Fields: data-model.md `Live picture.age`
  - Needs: T012, ALG-LEDGER-BOOKS-01
  - Risk: High
  - Proof: `cargo test -p qip-capital live_picture`; rebuilt after 10,000 events, doubles, events out of order, one cent of difference, limits on memory
  - Break: keep the old sum when a newer statement differs
- [ ] T053 [US18] Solve all calls together with a deadline and a simple rival, in `backend/crates/services/qip-optimization-engine/src/money_solver.rs` (new)
  - Key: ALG-TREASURY-SOLVER-01
  - Covers: AC-117
  - Needs: T037
  - Risk: High
  - Proof: `cargo test -p qip-optimization-engine money_solver`; 1,000 small cases against every answer, 200 places, a deadline that passes, no possible answer, the same answer on replay
  - Break: return an unchecked answer when time runs out
- [ ] T054 [US18] Run the service with one active and one warm copy, in `backend/crates/apps/qip-capitald/src/main.rs` (new) and `backend/crates/services/qip-capital/src/lead_number.rs` (new)
  - Key: ALG-TREASURY-LEADER-01
  - Covers: AC-118, AC-119
  - Needs: T039, T053, ALG-AUTH-SERVICE-01
  - Risk: Restricted
  - Proof: `cargo test -p qip-capitald`; a kill at each of nine steps, two leaders, a second region with old books, a late message, a live ceiling that stops the start, timings with 1,000 calls an hour; no route to a venue
  - Break: accept the older number
- [ ] T055 [US18] Prove the eight patterns with two kinds of assets each, in `backend/crates/tests/qip-acceptance/tests/capital_patterns.rs` (new)
  - Key: ALG-TREASURY-PATTERNS-01
  - Covers: AC-115, AC-120
  - Needs: T051, T039, T048
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test capital_patterns`; a share with its option, a pair in two countries with different hours, sixteen made-up chances, one that fits no pattern, a search for names of places in the program
  - Break: add a rule for one exchange
- [ ] T056 [US18] Replay each day, find the causes of the gap and show eight measures, in `backend/crates/services/qip-capital/src/regret.rs` (new)
  - Key: ALG-TREASURY-REGRET-01
  - Covers: AC-121, AC-122
  - Needs: T044, T053
  - Risk: High
  - Proof: `cargo test -p qip-capital regret`; a good result of a bad decision, a refused chance that would have won, a day with later knowledge hidden, a month that costs more than it brings
  - Break: use knowledge of the next day

## Phase 21: User Story 19 - Move money through one plug and any provider (Priority: P1)

**Goal**: money moves through one plug, whoever the provider is.

**Independent Test**: drive all eight ways through invented providers and break each one.

- [ ] T057 [P] [US19] Write one form for balance, send, status, cancel, statement, limits and health, in `backend/crates/services/qip-capital-fabric/src/money_plug.rs` (new)
  - Key: ALG-TREASURY-PLUG-01
  - Covers: AC-123
  - Needs: T012
  - Risk: Restricted
  - Proof: `cargo test -p qip-capital-fabric money_plug`; eight ways, a request without a warrant, the same number twice, an unknown word, a provider that lacks cancel; no address of a real provider in the program
  - Break: treat unknown as refused
- [ ] T058 [US19] Build twelve invented providers that delay, lose and lie, in `backend/crates/services/qip-capital-fabric/src/invented_providers.rs` (new)
  - Key: ALG-TREASURY-INVENTED-01
  - Covers: AC-124
  - Needs: T057
  - Risk: High
  - Proof: `cargo test -p qip-capital-fabric invented_providers`; the twelve of section 71.8, late, double, false and missing answers, a repeat with the same number and a fresh warrant, a repeat with the used warrant, a closed day, a changed address, a fee not in the sheet; the same run twice gives the same result
  - Break: let an invented provider always succeed
- [ ] T059 [P] [US19] Match each arrival with its movement and set the rest aside, in `backend/crates/services/qip-capital-fabric/src/arrivals.rs` (new)
  - Key: ALG-TREASURY-ARRIVALS-01
  - Covers: AC-125
  - Fields: data-model.md `Arrival.movement`
  - Needs: T057
  - Risk: High
  - Proof: `cargo test -p qip-capital-fabric arrivals`; two equal sums at once, one cent short, one cent more, an arrival taken back by the chain, a wrong coin, a stranger's money, a false message, a late return
  - Break: count money before the receiver frees it
- [ ] T060 [P] [US19] Keep the register of connections with job, state, spare and rights, in `backend/crates/services/qip-capital-fabric/src/connections.rs` (new)
  - Key: ALG-TREASURY-CONNECT-01
  - Covers: AC-127, AC-128
  - Fields: data-model.md `Connection.rights`, `Connection.opened_by`
  - Needs: T007
  - Risk: Restricted
  - Proof: `cargo test -p qip-capital-fabric connections`; a key with both rights, a paying key without proven limits, a job without a spare, a changed ability, a provider nobody opened, a stolen key
  - Break: open a real provider by a setting
- [ ] T061 [US19] Drive eight ways and eleven failures from need to matched books, in `backend/crates/tests/qip-acceptance/tests/money_moves.rs` (new)
  - Key: ALG-TREASURY-MOVEPROOF-01
  - Covers: AC-123, AC-124, AC-126
  - Needs: T058, T059, T060, T037
  - Risk: Restricted
  - Proof: `cargo test -p qip-acceptance --test money_moves`; the $9,500 from Vienna to London, one provider exchanged, a stop in the middle, a search for routes to the outside
  - Break: skip the check at the second end

## Phase 22: User Story 20 - Use named banks and services (Priority: P2)

**Goal**: each job has a named service and a spare.

**Independent Test**: fill the sheets of the named services and try to open one with a question left.

- [ ] T062 [P] [US20] Write dated sheets for the named banks and services with price, source and open questions, in `backend/crates/services/qip-capital-fabric/src/service_sheets.rs` (new)
  - Key: ALG-TREASURY-SHEETS-01
  - Covers: AC-129, AC-130
  - Fields: data-model.md `Service sheet.questions`, `Service sheet.read_on`
  - Needs: T060
  - Risk: High
  - Proof: `cargo test -p qip-capital-fabric service_sheets`; the count of jobs equals section 72.2, a missing price, a sheet of two days at the opening, an old sheet, an open question, a first choice without a spare; nothing is asked of any provider
  - Break: open a service with a question left
- [ ] T063 [P] [US20] Keep the owner's betting money apart from company money, in `backend/crates/services/qip-capital-fabric/src/own_purse.rs` (new)
  - Key: ALG-TREASURY-OWNPURSE-01
  - Covers: AC-131
  - Needs: T060, T012
  - Risk: Restricted
  - Proof: `cargo test -p qip-capital-fabric own_purse`; company money to a personal account, the way back, company money that reaches the purse through a travel account or an unsigned payout, separate books and tax; a card only, never an order
  - Break: let the Capital Manager fill the purse from the company

## Phase 23: User Story 21 - Work with every exchange in the world (Priority: P2)

**Goal**: every exchange is in one book with one level.

**Independent Test**: list every official place, then add the third exchange of a family with a sheet only.

- [ ] T064 [P] [US21] Build the book of every trading place from the official list with four levels, in `backend/crates/services/qip-data-finder/src/venue_book.rs` (new)
  - Key: ALG-TREASURY-VENUEBOOK-01
  - Covers: AC-132
  - Fields: data-model.md `Venue line.level`
  - Needs: ALG-MARKETS-RECORDS-01
  - Risk: Standard
  - Proof: `cargo test -p qip-data-finder venue_book`; a stored sample of the official list, an expired place, a part without its main place, a list cut short by 5%, a copy with a false licence; the count equals the sample; nothing is fetched
  - Break: accept a list that lost 6% of its lines
- [ ] T065 [US21] Write the reading half of eight families with an invented exchange for each, in `backend/crates/services/qip-market-ingestion/src/venue_family.rs` (new)
  - Key: ALG-TREASURY-FAMILY-01
  - Covers: AC-133, AC-134
  - Fields: data-model.md `Venue line.family`
  - Needs: T064, ALG-EXECUTE-SHEETS-01
  - Risk: High
  - Proof: `cargo test -p qip-market-ingestion venue_family`; a third member by sheet alone, a skipped message, a wrong decimal, a changed interface, an order asked of a reader; the sheet extends the signed venue sheet; no real exchange is called
  - Break: let the bet reader accept an order
- [ ] T066 [P] [US21] Write the ordering half for the families that allow orders, against invented exchanges only, in `backend/crates/services/qip-brokers/src/venue_orders.rs` (new)
  - Key: ALG-TREASURY-ORDERHALF-01
  - Covers: AC-133, AC-134
  - Needs: T065, ALG-EXECUTE-SHEETS-01
  - Risk: Restricted
  - Proof: `cargo test -p qip-brokers venue_orders`; the same order twice, a lost answer, a late cancel, a family without orders, a third member by sheet alone; only the simulator can be the target
  - Break: send an order for a family that only reads
- [ ] T067 [P] [US21] Write the decision for a borrowed library and prove its closed box, in `backend/crates/tests/qip-acceptance/tests/borrowed_library.rs` (new)
  - Key: ALG-TREASURY-LIBBOX-01
  - Covers: AC-138
  - Needs: T065
  - Risk: Restricted
  - Proof: `cargo test -p qip-acceptance --test borrowed_library`; an invented library that looks for a key, a file, the environment and a host that is not allowed; each is stopped by the system and not by good will; no library is added before its decision record is accepted
  - Break: give the box the folder of the keys
- [ ] T068 [US21] Let an agent draft a connector and a second one try to break it, up to practice only, in `backend/crates/services/qip-expansion/src/connector_maker.rs` (new)
  - Key: ALG-TREASURY-MAKER-01
  - Covers: AC-135
  - Needs: T065, ALG-EXECUTE-SHEETS-01
  - Risk: Restricted
  - Proof: `cargo test -p qip-expansion connector_maker`; documents that give orders to the agent, the writer as its own examiner, a jump over a level, a host or paid source outside the mandate, a source without a licence answer, a fee that differs from the published page, a second agent of the same maker, a place that asks for a false location, no function that returns level 4; the result is a sheet as data and no other service is called
  - Break: let the writer pass its own connector
- [ ] T069 [P] [US21] Join the same item across exchanges by number, address or exact question, in `backend/crates/services/qip-entity-resolution/src/same_item.rs` (new)
  - Key: ALG-TREASURY-SAMEITEM-01
  - Covers: AC-136
  - Needs: T064
  - Risk: High
  - Proof: `cargo test -p qip-entity-resolution same_item`; two coins with one name, a certificate with a ratio, one game with two overtime rules, a changed number after a merger
  - Break: join by name
- [ ] T070 [P] [US21] Give each place a watch speed inside a budget, in `backend/crates/services/qip-market-ingestion/src/watch_speed.rs` (new)
  - Key: ALG-TREASURY-WATCH-01
  - Covers: AC-137
  - Needs: T064
  - Risk: Standard
  - Proof: `cargo test -p qip-market-ingestion watch_speed`; 21 places that want to be hot, a hot place without results for 30 days, a sudden gap at a cool place, a source without a licence
  - Break: let the 21st place become hot

## Phase 24: Polish & Cross-Cutting Concerns

None. Each task documents its own behavior.

## Dependencies & Execution Order

- T023 needs T012. T024 and T025 come before T026. T031 is written by another builder than T023. T027 closes the flow.
- Build order of the Capital Manager, which crosses the stories: T052, T051, T035 and T040; then T036, T042 and T043; then T037, T053, T038 and T047; then T039, T048, T049 and T050; then T041, T044 and T056; then T055, T054, T045 and T046. Beside it T057 and T060, then T058 and T059, then T061 once T037 is done, and T062 and T063 after T060; T064 first of the world of exchanges, then T065, T069 and T070, then T066 and T067, and T068 last. Each story is accepted when its last task is done.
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
**Second useful result**: T023, T024, T025 and T026 plan a whole day of flows on paper.
**Then** T012 and T013, T010, T007 and T008, the loan tasks, T019, T020 and T022.
