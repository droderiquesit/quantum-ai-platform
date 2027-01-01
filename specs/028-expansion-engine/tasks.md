# Tasks: Expansion Engine and Mandate

**Input**: Design documents from `specs/028-expansion-engine/`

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

## Phase 3: User Story 1 - Notice without being asked (Priority: P1) 🎯 MVP

**Goal**: signs become items unasked.

**Independent Test**: plant nine triggers and two signs outside every known class.

- [ ] T001 [P] [US1] Open items from nine triggers and search earlier items first, in `backend/crates/services/qip-expansion/src/triggers.rs` (new)
  - Key: ALG-EXPAND-TRIGGERS-01
  - Covers: AC-001, AC-003, AC-004, AC-006
  - Fields: data-model.md `Expansion item.trigger`, `Expansion item.kind`, `Expansion item.cause_of_death`
  - Needs: ALG-LAB-DISCOVER-01
  - Risk: Standard
  - Proof: `cargo test -p qip-expansion`; each trigger planted once, an old idea in new words, a changed cause, ten picks; existing detector tests pass unchanged
  - Break: open a second item for the same idea
- [ ] T002 [US1] Keep an open register of ways to earn with a daily result for each, in `backend/crates/services/qip-expansion/src/ways.rs` (new) and `backend/crates/services/qip-daily-mandate/src/hunt.rs`
  - Key: ALG-EXPAND-WAYS-01
  - Covers: AC-002, AC-005
  - Fields: data-model.md `Way to earn.first_test`, `Way to earn.end_rule`, `Way to earn.origin`
  - Needs: T001, ALG-ALLOC-RECORD-01
  - Risk: Standard
  - Proof: `cargo test -p qip-expansion -p qip-daily-mandate`; two chances outside every class, a day without an edge
  - Break: put the unknown chance under "other"

## Phase 4: User Story 2 - Write a ticket anyone could work from (Priority: P1)

**Goal**: a ticket is enough to start.

**Independent Test**: give a ticket to a person who did not see the item.

- [ ] T003 [US2] Write complete tickets with a public and a private part, limited by week, in `backend/crates/services/qip-expansion/src/ticket.rs` (new)
  - Key: ALG-EXPAND-TICKET-01
  - Covers: AC-007, AC-008, AC-009, AC-010
  - Fields: data-model.md `Expansion item.disproof`, `Expansion item.predicted_gain`, `Ticket.public_text`
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-expansion`; each field empty once, planted private words in the public part, one ticket more than the limit
  - Break: copy the private text into the title
- [ ] T004 [US2] Send tickets to the work list on hold, in `scripts/eng/engctl/expansion.py` (new)
  - Key: ALG-EXPAND-HOLD-01
  - Covers: AC-011
  - Fields: data-model.md `Ticket.state`, `Ticket.key`
  - Needs: T003, ALG-EVOLVE-CLASSIFY-01
  - Risk: High
  - Proof: `python3 -m unittest discover -s scripts/eng/tests`; synthetic items, no mandate, a repeated send
  - Break: send a ticket without the hold

## Phase 5: User Story 3 - Act inside a mandate, and only there (Priority: P1)

**Goal**: nothing happens outside what was signed.

**Independent Test**: run every kind of act with and without a mandate.

- [ ] T005 [P] [US3] Check each act against a signed mandate, halt and loss limit, in `backend/crates/services/qip-expansion/src/mandate.rs` (new), with the decision asked from `ALG-AUTH`
  - Key: ALG-EXPAND-MANDATE-01
  - Covers: AC-012 to AC-017, AC-029, AC-030
  - Fields: data-model.md `Mandate.acts`, `Mandate.loss_basis`, `Mandate.wind_down`, `Mandate.cap_total`, `Mandate.loss_limit`, `Mandate.ends_on`, `Mandate.signature`
  - Needs: ALG-AUTH-SERVICE-01, ALG-AUTH-BUDGET-01, ALG-AUTH-CONSOLE-01
  - Risk: Restricted
  - Proof: `cargo test -p qip-expansion`; every kind of act with and without a mandate, each owner-only act, a page that proposes a wider one, an agent that tries to write one, two mandates, a split idea, an expired mandate, 1,000 random sequences
  - Break: accept an unsigned change of a cap

## Phase 6: User Story 4 - Grow what works, stop what does not (Priority: P1)

**Goal**: winners grow and losers stop by rule.

**Independent Test**: replay the worked example.

- [ ] T006 [US4] Run rounds by the signed rule and a verdict from outside, in `backend/crates/services/qip-expansion/src/rounds.rs` (new)
  - Key: ALG-EXPAND-ROUNDS-01
  - Covers: AC-018 to AC-023, AC-028
  - Fields: data-model.md `Round.number`, `Round.judge`, `Round.change`
  - Needs: T005, T003, ALG-VENTURE-TRANCHE-01, ALG-ASSURE-JUDGE-01
  - Risk: High
  - Proof: `cargo test -p qip-expansion`; `WE-49` to the dollar, a cap changed in a round, a second repeat, a builder's own report, a judge from the same family, a refunded payment, a related payer
  - Break: allow a second repeat
- [ ] T007 [US4] Count clean runs for each kind of change and ask the owner, in `backend/crates/services/qip-expansion/src/promotion.rs`
  - Key: ALG-EXPAND-EARNED-01
  - Covers: AC-024, AC-025
  - Fields: data-model.md `Kind record.clean_run`, `Kind record.state`
  - Needs: T005, ALG-EVOLVE-CLASSIFY-01
  - Risk: High
  - Proof: `cargo test -p qip-expansion`; 20 clean, one bad, 90 days unused, five refusals
  - Break: set *automatic* when the count is reached

## Phase 7: User Story 5 - See it in one place (Priority: P2)

**Goal**: the owner sees all of it.

**Independent Test**: a person who did not build it answers eight of ten questions about one month in three minutes.

- [ ] T008 [US5] Show items, rounds, mandates and the worth of invention in `frontend/portal/src/apps/expansion/` (new), with journeys in `backend/crates/tests/qip-acceptance/tests/expansion_journeys.rs` (new)
  - Key: ALG-EXPAND-PAGE-01
  - Covers: AC-026, AC-027
  - Needs: T002, T004, T006, T007, ALG-SHELL-SUITES-01
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test expansion_journeys`; `npx playwright test tests/expansion.spec.ts`; a month with a stopped winner
  - Break: hide stopped items

## Phase 8: Polish & Cross-Cutting Concerns

None. Each task documents its own behavior.

## Phase 9: User Story 6 - Close what a full reading found missing (Priority: P2)

**Goal**: parts of the blueprint that no story above covers.

**Independent Test**: the made-up case named in each condition.

- [ ] T009 [US6] Refuse the forbidden ways to earn, whatever a mandate says or a profit promises, in `backend/crates/services/qip-expansion/src/forbidden_ways.rs` (new)
  - Key: ALG-EXPAND-FORBIDDEN-01
  - Covers: AC-031 to AC-034
  - Needs: ALG-EXPAND-WAYS-01, ALG-EXPAND-MANDATE-01
  - Risk: High
  - Proof: `cargo test -p qip-expansion forbidden_ways`; each condition with its made-up case, once kept and once broken
  - Break: accept the same idea in softer words
- [ ] T010 [US6] Build a new product apart from the platform, with its test out of the builder's reach, in `backend/crates/services/qip-expansion/src/build_apart.rs` (new)
  - Key: ALG-EXPAND-APART-01
  - Covers: AC-035 to AC-038
  - Needs: ALG-EXPAND-TICKET-01, ALG-EXPAND-HOLD-01
  - Risk: High
  - Proof: `cargo test -p qip-expansion build_apart`; each condition with its made-up case, once kept and once broken
  - Break: let the builder read the test

## Phase 10: User Story 7 - Prove this feature against the blueprint's own lists (Priority: P2)

**Goal**: failures are survived, forms and records keep their rules, and worked examples come out the same.

**Independent Test**: each entry of the lists once, with made-up data.

- [ ] T011 [US7] Test the interfaces `IF-94` and the record kinds `DE-104` against Appendices B and C, in `backend/crates/tests/qip-acceptance/tests/forms_expand.rs` (new)
  - Key: ALG-EXPAND-FORMS-01
  - Covers: AC-039, AC-040
  - Needs: T008
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test forms_expand`; each message right, wrong, old and twice; each record kind written, changed and ended
  - Break: let a changed record overwrite the one before it

## Dependencies & Execution Order

- T001, then T002 and T003, then T004. T005 is free once the decision service exists. T006 needs both, T007 needs T005, T008 closes.
- The stories added by the full reading of the blueprint come after the tasks they name in *Needs*.

## Parallel Example

```text
At the start:  T001, T005
Later:         T002 beside T003, T006 beside T007
```

## Implementation Strategy

**First useful result**: T001, T002 and T003 in the private record: the owner reads what the platform found.
**Then** T004 and T005, T006, T007 and T008 on synthetic results.
