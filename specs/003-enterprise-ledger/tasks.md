# Tasks: Enterprise Ledger

**Input**: Design documents from `specs/003-enterprise-ledger/`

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

## Phase 3: User Story 1 - Books that balance and cannot be rewritten (Priority: P1) 🎯 MVP

**Goal**: balanced entries for each entity that no one can rewrite.

**Independent Test**: post synthetic entries from many callers at once, then try to alter them by every route.

- [ ] T001 [US1] Extend the double-entry engine to legal entities, currencies, periods, reversals and a chain for each entity in `backend/crates/services/qip-money-engine/src/books.rs` (new)
  - Key: ALG-LEDGER-BOOKS-01
  - Covers: AC-001 to AC-007
  - Fields: data-model.md `Entry.lines`, `Entry.source_event`, `Entry.reverses`, `Entry.previous_digest`, `Account.active_to`, `Period.state`
  - Needs: none
  - Risk: High
  - Proof: `cargo test -p qip-money-engine books`; unbalanced, duplicate, out-of-period and altered entries; balances rebuilt from the first entry are equal
  - Break: compare totals across currencies instead of in each
- [ ] T002 [US1] Store and serve enterprise books beside the paper stream in `backend/crates/apps/qip-ledgerd/src/store.rs`, with one conformance suite for each backend
  - Key: ALG-LEDGER-STREAM-01
  - Covers: AC-002, AC-003, AC-006, AC-007
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-ledgerd`; 1,000 parallel postings, a crash between records, the time for 95% of postings printed, every existing paper test unchanged
  - Break: accept an enterprise entry on the paper stream

## Phase 4: User Story 2 - The same dollar is never promised twice (Priority: P1)

**Goal**: one answer to "how much can I commit, and for what?"

**Independent Test**: use the blueprint's worked position of $1,000,000 and many requests at once.

- [ ] T003 [US2] Derive restricted, committed and available money by purpose and reserve in one step in `backend/crates/services/qip-money-engine/src/buckets.rs` (new)
  - Key: ALG-LEDGER-BUCKETS-01
  - Covers: AC-008 to AC-012
  - Fields: data-model.md `Bucket.available`, `Reservation.state`, `Reservation.expires_at`
  - Needs: T001, ALG-AUTH-TYPES-01
  - Risk: High
  - Proof: `cargo test -p qip-money-engine buckets`; the worked position, parallel requests for the last dollar, a statement four business days old
  - Break: count an unverified account as available

## Phase 5: User Story 3 - Prove the books against the bank (Priority: P1)

**Goal**: every difference with the bank is visible and ages.

**Independent Test**: feed synthetic statements with planted errors of each of the six kinds.

- [ ] T004 [US3] Import statement files, match by rule, class and age every difference, and give each account its last confirmed day, in `backend/crates/services/qip-money-engine/src/matching.rs` (new)
  - Key: ALG-LEDGER-STATEMENT-01
  - Covers: AC-013 to AC-017, AC-028
  - Fields: data-model.md `Statement line.file_digest`, `Statement line.matched_to`, `Break.class`, `Break.opened_on`, `Break.resolution`
  - Needs: T003
  - Risk: High
  - Proof: `cargo test -p qip-money-engine matching`; planted errors of six classes, a suggested match stays a suggestion, a hostile file is refused; a faulty rule with entries before and after it was found
  - Break: close a break with a balancing entry

## Phase 6: User Story 4 - Keep every promise (Priority: P1)

**Goal**: no duty is missed, with or without the system.

**Independent Test**: simulate seven days without the system and compare with the last export.

- [ ] T005 [P] [US4] Record obligations with documents, buffers and reserved money, order them before discretionary spending, and write the weekly offline copy in `backend/crates/services/qip-money-engine/src/obligations.rs` (new)
  - Key: ALG-LEDGER-DUTIES-01
  - Covers: AC-018 to AC-022, AC-029
  - Fields: data-model.md `Obligation.document_digest`, `Obligation.buffer_days`, `Obligation.payee_confirmed`, `Obligation.state`
  - Needs: T003
  - Risk: High
  - Proof: `cargo test -p qip-money-engine obligations`; a duplicate invoice, a changed payee account, a seven-day outage read from the copy, each halt state; an asset without cover
  - Break: drop obligations that are already late from the copy

## Phase 7: User Story 5 - Know who owns what (Priority: P2)

**Goal**: who owns and may sign for what, on any date.

**Independent Test**: use twenty synthetic structures with hand-computed answers.

- [ ] T006 [P] [US5] Keep dated, documented interests and signing rights and answer ownership at any date in `backend/crates/services/qip-money-engine/src/entities.rs` (new)
  - Key: ALG-LEDGER-ENTITIES-01
  - Covers: AC-023, AC-024
  - Fields: data-model.md `Interest.economic_share`, `Interest.voting_share`, `Interest.document_digest`
  - Needs: none
  - Risk: Standard
  - Proof: `cargo test -p qip-money-engine entities`; twenty structures with hand-computed answers, a loop, an interest without a document
  - Break: use the economic share for votes

## Phase 8: User Story 6 - Close a month (Priority: P2)

**Goal**: a month the owner can sign.

**Independent Test**: close a synthetic month with one open difference, then without it.

- [ ] T007 [US6] Prepare, soft-close and lock a month on the owner's signature, serve the report, and add the journeys in `backend/crates/tests/qip-acceptance/tests/ledger_journeys.rs` (new)
  - Key: ALG-LEDGER-CLOSE-01
  - Covers: AC-005, AC-025, AC-026, AC-030, AC-031
  - Fields: data-model.md `Period.signed_by`
  - Needs: T002, T004, ALG-AUTH-APPROVE-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test ledger_journeys`; refused with one open break, locks after it is resolved, later entry goes to the open month; a reserve of 11 and of 14 months; two lots with different cost
  - Break: allow close when a break is assigned but open

## Phase 9: Polish & Cross-Cutting Concerns

None. Each task documents its own behavior.

## Phase 10: Additions from the coverage review

**Goal**: close gaps an independent reader found in the blueprint's examples, failure register and control matrix.

- [ ] T008 [US4] Project normal and stressed cash for 13 weeks and 24 months from buckets and duties in `backend/crates/services/qip-treasury/src/projection.rs` (new)
  - Key: ALG-LEDGER-CASH-01
  - Covers: AC-027
  - Fields: data-model.md `Cash projection.shortfalls`, `Cash projection.case`
  - Needs: T003, T005
  - Risk: High
  - Proof: `cargo test -p qip-treasury projection`; a shortfall in week 9, a loan that ends in 17 and in 19 months, an unconfirmed balance
  - Break: count an unconfirmed balance as cash

## Phase 11: User Story 7 - One wallet for the whole world (Priority: P1)

**Goal**: one source of capital for every place, on synthetic accounts.

**Independent Test**: replay the worked movement of §27.13 on synthetic accounts.

- [ ] T009 [US7] Show all money by place, currency, state and age in one wallet, from books and read-only statements, in `backend/crates/services/qip-capital-fabric/src/global_wallet.rs` (new)
  - Key: ALG-LEDGER-WALLET-01
  - Covers: AC-032, AC-036, AC-040
  - Fields: data-model.md `Supply move.state`
  - Needs: T003, T004
  - Risk: High
  - Proof: `cargo test -p qip-capital-fabric global_wallet`; three currencies, two entities, an old figure, money on its way, 1,000 random orders of arrivals, repeats and losses with an equal total
  - Break: count money on its way as free
- [ ] T010 [US7] Supply every place from the home account by its range and end as one list for the owner, in `backend/crates/services/qip-capital-fabric/src/supply.rs` (new)
  - Key: ALG-LEDGER-SUPPLY-01
  - Covers: AC-033, AC-034, AC-035, AC-037, AC-038, AC-039, AC-041
  - Fields: data-model.md `Place.registered_at`, `Place.floor`, `Place.target`, `Place.ceiling`, `Place.largest_loss`, `Supply move.from`, `Supply move.to`
  - Needs: T009, T005, ALG-AUTH-LIMITS-01
  - Risk: Restricted
  - Proof: `cargo test -p qip-capital-fabric supply`; the worked movement to the cent, each refusal once, a halt, a difference, due bills; a scan that finds no code able to send a transfer
  - Break: allow a move between two exchanges

- [ ] T011 [US7] Plan when, where and how money must move, backwards from each need, and score the forecasts, in `backend/crates/services/qip-capital-fabric/src/needs.rs` (new)
  - Key: ALG-LEDGER-TIMING-01
  - Covers: AC-042 to AC-046
  - Fields: data-model.md `Money need.needed_at`, `Money need.chance`, `Money need.cost_if_missing`, `Way to send.latest_hour`, `Way to send.closed_days`
  - Needs: T008, T010
  - Risk: High
  - Proof: `cargo test -p qip-capital-fabric needs`; the Monday example, a year with holidays in four time zones, a clock change, a need nothing can meet, needs larger than the money
  - Break: count days instead of business days

## Phase 12: User Story 8 - Keep the working rules of earlier designs (Priority: P2)

**Goal**: no useful old rule is lost.

**Independent Test**: one made-up case for each rule.

- [ ] T012 [US8] Enforce 11 working rules, each with its own made-up case, in `backend/crates/services/qip-money-engine/src/working_rules_1.rs` (new)
  - Key: ALG-LEDGER-KEPT-01
  - Covers: AC-047
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-money-engine working_rules_1`; rules `RR-R11`, `RR-W10`, `RR-W11`, `RR-W12`, `RR-W13`, `RR-W14`, `RR-W15`, `RR-W16`, `RR-W17`, `RR-W18`, `RR-W19`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked
- [ ] T013 [US8] Enforce 10 working rules, each with its own made-up case, in `backend/crates/services/qip-money-engine/src/working_rules_2.rs` (new)
  - Key: ALG-LEDGER-KEPT-02
  - Covers: AC-048, AC-049
  - Needs: T012
  - Risk: High
  - Proof: `cargo test -p qip-money-engine working_rules_2`; rules `RR-W20`, `RR-W22`, `RR-R31`, `RR-W27`, `RR-W31`, `RR-W32`, `RR-W33`, `RR-W34`, `RR-W35`, `RR-W36`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked

## Phase 13: User Story 9 - Close what a full reading found missing (Priority: P2)

**Goal**: parts of the blueprint that no story above covers.

**Independent Test**: the made-up case named in each condition.

- [ ] T014 [US9] Propose one weekly payment list and match each line to order, delivery and payee, in `backend/crates/services/qip-money-engine/src/payment_list.rs` (new)
  - Key: ALG-LEDGER-PAYLIST-01
  - Covers: AC-050 to AC-053
  - Needs: ALG-LEDGER-DUTIES-01, ALG-LEDGER-STATEMENT-01
  - Risk: High
  - Proof: `cargo test -p qip-money-engine payment_list`; each condition with its made-up case, once kept and once broken
  - Break: approve the list again after an account changed without asking
- [ ] T015 [US9] Age money that customers owe and match receipts to invoices, in `backend/crates/services/qip-money-engine/src/receivables.rs` (new)
  - Key: ALG-LEDGER-RECEIVE-01
  - Covers: AC-054 to AC-057
  - Needs: ALG-LEDGER-STATEMENT-01
  - Risk: Standard
  - Proof: `cargo test -p qip-money-engine receivables`; each condition with its made-up case, once kept and once broken
  - Break: book a promise as cash
- [ ] T016 [US9] Keep a register of every loan with confirmed terms and the chance of a breach, in `backend/crates/services/qip-money-engine/src/loan_register.rs` (new)
  - Key: ALG-LEDGER-LOANS-01
  - Covers: AC-058 to AC-060
  - Needs: ALG-LEDGER-DUTIES-01
  - Risk: High
  - Proof: `cargo test -p qip-money-engine loan_register`; each condition with its made-up case, once kept and once broken
  - Break: use terms that only a model has read
- [ ] T017 [US9] Remeasure foreign balances at month end and report exposure by currency, in `backend/crates/services/qip-money-engine/src/foreign_balances.rs` (new)
  - Key: ALG-LEDGER-FOREIGN-01
  - Covers: AC-061 to AC-063
  - Needs: ALG-LEDGER-BOOKS-01
  - Risk: Standard
  - Proof: `cargo test -p qip-money-engine foreign_balances`; each condition with its made-up case, once kept and once broken
  - Break: use today's rate for last month's close
- [ ] T018 [US9] Prepare the accounting of a purchased company from its closing papers, in `backend/crates/services/qip-money-engine/src/purchase_accounting.rs` (new)
  - Key: ALG-LEDGER-PURCHASE-01
  - Covers: AC-064 to AC-066
  - Needs: ALG-LEDGER-ENTITIES-01, ALG-LEDGER-BOOKS-01
  - Risk: High
  - Proof: `cargo test -p qip-money-engine purchase_accounting`; each condition with its made-up case, once kept and once broken
  - Break: post the schedule before the accountant approves it
- [ ] T019 [US9] Give the auditor a read-only package that rebuilds every report to the cent, in `backend/crates/services/qip-money-engine/src/audit_package.rs` (new)
  - Key: ALG-LEDGER-AUDIT-01
  - Covers: AC-067 to AC-070
  - Needs: ALG-LEDGER-CLOSE-01
  - Risk: High
  - Proof: `cargo test -p qip-money-engine audit_package`; each condition with its made-up case, once kept and once broken
  - Break: rebuild a report from the live books
- [ ] T020 [US9] Check each of the seventeen financial actions against its entries and its outside proof, in `backend/crates/services/qip-money-engine/src/seventeen_actions.rs` (new)
  - Key: ALG-LEDGER-ACTIONS-01
  - Covers: AC-071 to AC-073
  - Needs: ALG-LEDGER-CLOSE-01
  - Risk: High
  - Proof: `cargo test -p qip-money-engine seventeen_actions`; each condition with its made-up case, once kept and once broken
  - Break: post on approval and not on proof
- [ ] T021 [US9] Compare every contract with the duty calendar each quarter and add up all guarantees, in `backend/crates/services/qip-money-engine/src/contract_duties.rs` (new)
  - Key: ALG-LEDGER-CONTRACTS-01
  - Covers: AC-074 to AC-076
  - Needs: ALG-LEDGER-DUTIES-01, ALG-LEDGER-ENTITIES-01
  - Risk: High
  - Proof: `cargo test -p qip-money-engine contract_duties`; each condition with its made-up case, once kept and once broken
  - Break: leave out a guarantee that has no amount
- [ ] T022 [US9] Show what idle cash earns beside the owner's benchmark, in `backend/crates/services/qip-money-engine/src/idle_cash.rs` (new)
  - Key: ALG-LEDGER-IDLE-01
  - Covers: AC-077 to AC-079
  - Needs: ALG-LEDGER-CASH-01
  - Risk: Standard
  - Proof: `cargo test -p qip-money-engine idle_cash`; each condition with its made-up case, once kept and once broken
  - Break: offer money kept for duties as idle

## Phase 14: User Story 10 - Bring its brains to life (Priority: P2)

**Goal**: each brain answers from its own inputs, keeps its own memory, is judged from outside and fails as written.

**Independent Test**: made-up inputs, a planted case and a switched-off brain.

- [ ] T023 [US10] Build the Treasury brain, whose purpose is written as "Keep cash safe, ready and productive", with the inputs "Cash, forecasts, rates, limits", the outputs "Ladders, currency and funding proposals" and a memory of its own: "Payment behavior", in `backend/crates/services/qip-mesh/src/brains/treasury.rs` (new)
  - Key: ALG-LEDGER-BRAIN-15
  - Covers: AC-080 to AC-083
  - Needs: ALG-REGION-BRAINS-01, ALG-LEDGER-TIMING-01
  - Risk: High
  - Proof: `cargo test -p qip-mesh brains::treasury`; the planted case, an input removed, the brain switched off, a case from its memory found again; measure: yield at the promised liquidity, forecast error; fastest path `EP-4`; first methods to try: Cash-flow forecasts, stochastic programming
  - Break: place the money until the day of payment itself
- [ ] T024 [US10] Build the Liquidity brain, whose purpose is written as "Know what can be turned into cash, where, how fast and at what cost", with the inputs "Depth, volumes, lockups, settlement", the outputs "Liquidity ladder, pre-positioning needs" and a memory of its own: "Stress episodes", in `backend/crates/services/qip-mesh/src/brains/liquidity.rs` (new)
  - Key: ALG-LEDGER-BRAIN-16
  - Covers: AC-083 to AC-086
  - Needs: ALG-REGION-BRAINS-01, ALG-LEDGER-BUCKETS-01
  - Risk: Standard
  - Proof: `cargo test -p qip-mesh brains::liquidity`; the planted case, an input removed, the brain switched off, a case from its memory found again; measure: exit cost forecast against actual; fastest path `EP-3`; first methods to try: Impact models, queue models
  - Break: count the locked holding at its market price

## Phase 15: User Story 11 - Prove this feature against the blueprint's own lists (Priority: P2)

**Goal**: failures are survived, forms and records keep their rules, and worked examples come out the same.

**Independent Test**: each entry of the lists once, with made-up data.

- [ ] T025 [US11] Plant the failures `FM-001` to `FM-008` (financial and accounting) one at a time and check signal, first response, warning and recovery, in `backend/crates/tests/qip-acceptance/tests/drills_ledger_01.rs` (new)
  - Key: ALG-LEDGER-DRILL-01
  - Covers: AC-087, AC-088
  - Needs: ALG-LEDGER-CLOSE-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test drills_ledger_01`; each entry of §47.2 once, on a test copy with made-up data; a silent failure
  - Break: let one failure pass without its signal and still report the drill as good
- [ ] T026 [US11] Plant the failures `FM-009` to `FM-016` (financial and accounting) one at a time and check signal, first response, warning and recovery, in `backend/crates/tests/qip-acceptance/tests/drills_ledger_02.rs` (new)
  - Key: ALG-LEDGER-DRILL-02
  - Covers: AC-088, AC-089
  - Needs: ALG-LEDGER-CLOSE-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test drills_ledger_02`; each entry of §47.2 once, on a test copy with made-up data; a silent failure
  - Break: let one failure pass without its signal and still report the drill as good
- [ ] T027 [US11] Test the interfaces `IF-26`, `IF-27`, `IF-28`, `IF-38`, `IF-62` and the record kinds `DE-26`, `DE-27`, `DE-28`, `DE-29`, `DE-44`, `DE-45` against Appendices B and C, in `backend/crates/tests/qip-acceptance/tests/forms_ledger.rs` (new)
  - Key: ALG-LEDGER-FORMS-01
  - Covers: AC-090, AC-091
  - Needs: T006, T007, T011
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test forms_ledger`; each message right, wrong, old and twice; each record kind written, changed and ended
  - Break: let a changed record overwrite the one before it

## Dependencies & Execution Order

- T001 comes first. T006 needs nothing and can start at once.
- T001 → T002 and T003. T003 → T004 and T005. T002, T004 and the approval console → T007.
- T003 and T004 → T009. T005 and T009 → T010. T008 and T010 → T011.
- `ALG-AUTH-LIMITS-01` does not wait for this feature. Without a verified balance it refuses.
- The rule tasks come last and need T001.
- The stories added by the full reading of the blueprint come after the tasks they name in *Needs*.

## Parallel Example

```text
At once:       T001, T006
After T001:   T002, T003
After T003: T004, T005
```

## Implementation Strategy

**First useful result**: T001, T002 and T003. The owner sees what is available, by purpose, from entries that balance.
**Then** T004, because an unmatched balance counts for nothing. Then T005, T006 and T007.
