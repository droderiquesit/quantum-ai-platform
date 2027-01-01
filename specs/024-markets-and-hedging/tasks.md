# Tasks: Markets, Hedging and Goods

**Input**: Design documents from `specs/024-markets-and-hedging/`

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

## Phase 3: User Story 1 - Give every market a record (Priority: P1) 🎯 MVP

**Goal**: each market shows its rules and its state.

**Independent Test**: register one market of each class with one fact missing.

- [ ] T001 [US1] Keep one record for each market with missing facts and state in `backend/crates/libs/qip-financial/src/catalogue.rs`
  - Key: ALG-MARKETS-RECORDS-01
  - Covers: AC-001, AC-002, AC-003
  - Fields: data-model.md `Market record.state`, `Market record.legal_state`, `Market record.result_source`
  - Needs: ALG-EXECUTE-LAW-01
  - Risk: Standard
  - Proof: `cargo test -p qip-financial`; one market of each class with one fact missing
  - Break: use a default fee

## Phase 4: User Story 2 - Read the rules of an event first (Priority: P1)

**Goal**: event contracts are judged by their text.

**Independent Test**: settle 50 past contracts from their text.

- [ ] T002 [P] [US2] Refuse unclear text, count one event once and keep to operators' rules in `backend/crates/services/qip-prediction/src/resolution.rs`
  - Key: ALG-MARKETS-EVENTS-01
  - Covers: AC-004, AC-005, AC-006, AC-009
  - Needs: T001
  - Risk: Standard
  - Proof: `cargo test -p qip-prediction`; 50 settled contracts, planted unclear ones, a complete set with a tie rule
  - Break: value by price alone
- [ ] T003 [US2] Let anyone lower a personal limit, only the person raise it after a wait, and never enlarge after a loss, in `backend/crates/services/qip-prediction/src/access.rs`
  - Key: ALG-MARKETS-PERSONAL-01
  - Covers: AC-007, AC-008
  - Fields: data-model.md `Personal limit.waiting_time`, `Personal limit.set_by`
  - Needs: T002, ALG-AUTH-LIMITS-01
  - Risk: High
  - Proof: `cargo test -p qip-prediction`; a raise by software, a raise before the wait, a losing run
  - Break: shorten the wait for a small raise

- [ ] T004 [US2] Compare prices of sites, prove a method on paper bets against the closing price, count tax and write bet cards, in `backend/crates/services/qip-prediction/src/bet_card.rs` (new)
  - Key: ALG-MARKETS-BETS-01
  - Covers: AC-021, AC-022, AC-023, AC-024, AC-025
  - Fields: data-model.md `Bet card.amount`, `Bet card.ends_at`, `Bet card.placed`, `Bet card.worst_price`
  - Needs: T002, T003
  - Risk: High
  - Proof: `cargo test -p qip-prediction bet_card`; the worked bet to the cent, 499 and 500 paper bets, a bet recorded after its result, an ended card; a scan that finds no sign-in to a betting site; two places with different answers and one without
  - Break: judge a method by wins alone

## Phase 5: User Story 3 - Protect the whole enterprise (Priority: P1)

**Goal**: the enterprise sees one risk once.

**Independent Test**: plant one currency risk in three places.

- [ ] T005 [P] [US3] Add up exposures of positions, companies, debts and costs in `backend/crates/services/qip-portfolio-engine/src/exposure.rs` (new)
  - Key: ALG-MARKETS-EXPOSE-01
  - Covers: AC-010
  - Fields: data-model.md `Exposure.risk`, `Exposure.place`
  - Needs: none
  - Risk: Standard
  - Proof: `cargo test -p qip-portfolio-engine`; one risk in three places, a missing book
  - Break: add amounts of different currencies
- [ ] T006 [US3] Compare six ways to protect with cost, stress and basis, review effectiveness and refuse harmful hedges, in `backend/crates/libs/qip-risk/src/hedge_search.rs`
  - Key: ALG-MARKETS-HEDGE-01
  - Covers: AC-011, AC-012, AC-013
  - Fields: data-model.md `Hedge.stress`, `Hedge.basis_risk`, `Hedge.effectiveness`
  - Needs: T005, ALG-AUTH-LIMITS-01
  - Risk: High
  - Proof: `cargo test -p qip-risk`; the example of §60.5 by hand, a hedge that fails its review, one that breaks a limit; existing hedge tests pass unchanged
  - Break: leave out doing nothing

## Phase 6: User Story 4 - Buy and sell goods without fooling yourself (Priority: P2)

**Goal**: goods are valued honestly.

**Independent Test**: value 200 units with returns and slow sales.

- [ ] T007 [P] [US4] Value goods at landed cost over outcomes and days, refuse doubtful rights and start with a test lot, in `backend/crates/libs/qip-financial/src/commerce_resale.rs`
  - Key: ALG-MARKETS-LOTS-01
  - Covers: AC-014, AC-015, AC-016, AC-020
  - Fields: data-model.md `Commerce lot.outcomes`, `Commerce lot.days`, `Commerce lot.write_down_on`, `Commerce lot.resale_right`
  - Needs: T001
  - Risk: Standard
  - Proof: `cargo test -p qip-financial`; the example of §60.6 by hand, a recalled product, slow sales; a fake and a variant
  - Break: value all units at the best price

## Phase 7: User Story 5 - Create only what may be offered (Priority: P3)

**Goal**: new contracts wait for the law.

**Independent Test**: design one contract and ask what it needs.

- [ ] T008 [US5] Check new contracts for result rules, hostile traders and licences, and refuse an offer, with journeys in `backend/crates/tests/qip-acceptance/tests/market_journeys.rs` (new) and the code in `backend/crates/services/qip-execution-engine/src/market_creation.rs`
  - Key: ALG-MARKETS-DESIGN-01
  - Covers: AC-017, AC-018, AC-019
  - Needs: T002, T006, T007
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test market_journeys`; a design that can be cornered, one without a legal answer; simulated venue only; one life cycle for each class, one class without a tax treatment
  - Break: allow an offer after a good simulation

## Phase 8: Polish & Cross-Cutting Concerns

None. Each task documents its own behavior.

## Phase 9: User Story 6 - Keep the working rules of earlier designs (Priority: P2)

**Goal**: no useful old rule is lost.

**Independent Test**: one made-up case for each rule.

- [ ] T009 [US6] Enforce 12 working rules, each with its own made-up case, in `backend/crates/services/qip-risk-engine/src/working_rules_1.rs` (new)
  - Key: ALG-MARKETS-KEPT-01
  - Covers: AC-026
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-risk-engine working_rules_1`; rules `RR-M23`, `RR-M24`, `RR-M25`, `RR-M26`, `RR-M27`, `RR-R10`, `RR-R11`, `RR-R12`, `RR-R13`, `RR-R14`, `RR-R15`, `RR-R16`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked
- [ ] T010 [US6] Enforce 12 working rules, each with its own made-up case, in `backend/crates/services/qip-risk-engine/src/working_rules_2.rs` (new)
  - Key: ALG-MARKETS-KEPT-02
  - Covers: AC-027
  - Needs: T009
  - Risk: High
  - Proof: `cargo test -p qip-risk-engine working_rules_2`; rules `RR-R22`, `RR-R23`, `RR-R24`, `RR-R25`, `RR-R26`, `RR-R27`, `RR-R28`, `RR-M37`, `RR-M38`, `RR-R30`, `RR-R39`, `RR-R40`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked
- [ ] T011 [US6] Enforce 12 working rules, each with its own made-up case, in `backend/crates/services/qip-risk-engine/src/working_rules_3.rs` (new)
  - Key: ALG-MARKETS-KEPT-03
  - Covers: AC-028, AC-029
  - Needs: T010
  - Risk: High
  - Proof: `cargo test -p qip-risk-engine working_rules_3`; rules `RR-M40`, `RR-M49`, `RR-R45`, `RR-R46`, `RR-R52`, `RR-R53`, `RR-R54`, `RR-M52`, `RR-M53`, `RR-R58`, `RR-R59`, `RR-M61`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked

## Dependencies & Execution Order

- T001 first; T005 is free. T002 and T007 follow T001, T006 follows T005, T003 follows T002 and T004 follows T003. T008 closes.
- The rule tasks come last and need T001.

## Parallel Example

```text
At the start:  T001, T005
Later:         T002, T007, T006
```

## Implementation Strategy

**First useful result**: T005, which shows shared risks the books hide today.
**Then** T001, T006, T002 and T007. T008 last.
