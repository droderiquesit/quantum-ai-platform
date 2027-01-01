# Tasks: Venture Studio

**Input**: Design documents from `specs/013-venture-studio/`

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

## Phase 3: User Story 1 - Stop on time (Priority: P1) 🎯 MVP

**Goal**: a venture ends when its own rule says so.

**Independent Test**: run a synthetic venture past each threshold.

- [ ] T001 [US1] Keep ventures with rules fixed beforehand, a daily check and a stop with notice, refunds owed and lessons as proposals in `backend/crates/services/qip-venture/` (new)
  - Key: ALG-VENTURE-STOP-01
  - Covers: AC-001 to AC-005, AC-022
  - Fields: data-model.md `Venture.stop_rules`, `Venture.rules_digest`, `Venture.state`
  - Needs: ALG-LAB-REGISTER-01
  - Risk: High
  - Proof: `cargo test -p qip-venture`; each rule just below, at and above its threshold, a change after release, a check that did not run, all monthly checks passed with the cash limit crossed; a price that fell
  - Break: let rules change after the first tranche

## Phase 4: User Story 2 - Measure payment, not interest (Priority: P1)

**Goal**: customers decide, with their money.

**Independent Test**: enter mixed evidence for one product.

- [ ] T002 [US2] Rank evidence, require it for each stage and require honest offers in `backend/crates/services/qip-venture/src/demand.rs` (new)
  - Key: ALG-VENTURE-DEMAND-01
  - Covers: AC-006 to AC-009
  - Fields: data-model.md `Demand evidence.rank`, `Demand evidence.payment_ref`
  - Needs: T001
  - Risk: Standard
  - Proof: `cargo test -p qip-venture demand`; a thousand sign-ups without a payment, a claim without a reference, an offer that hides what does not exist
  - Break: count sign-ups as payments

## Phase 5: User Story 3 - Know what one customer is worth (Priority: P1)

**Goal**: the cost of growth is known before growing.

**Independent Test**: rebuild the published venture from its assumptions.

- [ ] T003 [P] [US3] Compute contribution, customer value, payback, break-even and the lowest cash point in `backend/crates/services/qip-venture/src/economics.rs` (new)
  - Key: ALG-VENTURE-ECONOMICS-01
  - Covers: AC-010 to AC-013
  - Fields: data-model.md `Unit economics.contribution`, `Unit economics.lowest_cash`, `Unit economics.churn`
  - Needs: T001, ALG-INQUIRY-CALC-01
  - Risk: Standard
  - Proof: `cargo test -p qip-venture economics`; the published venture and its table of variations, a price change, two customer groups
  - Break: leave acquisition spending out of the cash plan

## Phase 6: User Story 4 - Release money in steps (Priority: P2)

**Goal**: early failure stays cheap.

**Independent Test**: ask for three tranches in order.

- [ ] T004 [US4] Turn each stage's money into one limited proposal, with counsel's review for a launch, in `backend/crates/services/qip-venture/src/tranche.rs` (new), and add the journeys in `backend/crates/tests/qip-acceptance/tests/venture_journeys.rs` (new)
  - Key: ALG-VENTURE-TRANCHE-01
  - Covers: AC-014, AC-015, AC-016, AC-025
  - Fields: data-model.md `Tranche.total_cap`, `Tranche.expires_at`, `Tranche.payee_classes`, `Tranche.item_cap`
  - Needs: T002, T003, ALG-AUTH-ENVELOPE-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test venture_journeys`; each field missing, spending outside purpose, limit and date, a launch without review; a step above the ceiling
  - Break: allow spending after expiry

## Phase 7: User Story 5 - Compare the ways (Priority: P2)

**Goal**: building must beat the alternatives.

**Independent Test**: compare six routes for one tested need.

- [ ] T005 [P] [US5] Compare six routes, prefer the reversible one in a near-tie, and hand over steady ventures with their records in `backend/crates/services/qip-venture/src/routes.rs` (new)
  - Key: ALG-VENTURE-ROUTES-01
  - Covers: AC-017 to AC-020, AC-021, AC-023, AC-024
  - Fields: data-model.md `Route comparison.routes`, `Route comparison.reason`
  - Needs: T002, ALG-ALLOC-RECORD-01
  - Risk: Standard
  - Proof: `cargo test -p qip-venture routes`; no route above zero, a near-tie, a need without a passed test, a hand-over; a publication before the search; a customer's deal beside our own search; a record without its worst miss
  - Break: leave doing nothing out

## Phase 8: Polish & Cross-Cutting Concerns

None. Each task documents its own behavior.

## Phase 9: User Story 6 - Our own marketing and sales (Priority: P2)

**Goal**: honest marketing and sales that pay for themselves.

**Independent Test**: run two synthetic channels, one that causes sales and one that only claims them.

- [ ] T006 [US6] Prepare content with proven claims and judge channels by customers they caused, in `backend/crates/services/qip-money-engine/src/marketing.rs` (new)
  - Key: ALG-VENTURE-MARKETING-01
  - Covers: AC-026, AC-027, AC-028
  - Fields: data-model.md `Channel test.caused`, `Channel test.compared_with`
  - Needs: T003
  - Risk: Standard
  - Proof: `cargo test -p qip-money-engine marketing`; a claim without proof, two planted channels, a channel that loses money
  - Break: count clicks as customers
- [ ] T007 [US6] Keep one customer record for each business, respect *stop* everywhere and end every message as a draft, in `backend/crates/services/qip-money-engine/src/sales.rs` (new)
  - Key: ALG-VENTURE-SALES-01
  - Covers: AC-029, AC-030, AC-031, AC-032
  - Fields: data-model.md `Customer record.consent`, `Customer record.stopped_at`
  - Needs: T002
  - Risk: High
  - Proof: `cargo test -p qip-money-engine sales`; a stop in one department and a contact by another, an unapproved list, two businesses with one customer; a scan that finds no code able to send
  - Break: check *stop* in one department only

## Phase 10: User Story 7 - Keep the working rules of earlier designs (Priority: P2)

**Goal**: no useful old rule is lost.

**Independent Test**: one made-up case for each rule.

- [ ] T008 [US7] Enforce 7 working rules, each with its own made-up case, in `backend/crates/services/qip-venture/src/working_rules.rs` (new)
  - Key: ALG-VENTURE-KEPT-01
  - Covers: AC-033, AC-034
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-venture working_rules`; rules `RR-W09`, `RR-S01`, `RR-S02`, `RR-S03`, `RR-S04`, `RR-S05`, `RR-S06`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked

## Phase 11: User Story 8 - Close what a full reading found missing (Priority: P2)

**Goal**: parts of the blueprint that no story above covers.

**Independent Test**: the made-up case named in each condition.

- [ ] T009 [US8] Record need, market size, competitors and doing nothing by the buyer's job before a concept passes, in `backend/crates/services/qip-venture/src/buyers_job.rs` (new)
  - Key: ALG-VENTURE-MARKET-01
  - Covers: AC-035 to AC-038
  - Needs: ALG-VENTURE-DEMAND-01
  - Risk: Standard
  - Proof: `cargo test -p qip-venture buyers_job`; each condition with its made-up case, once kept and once broken
  - Break: leave doing nothing out of the competitors
- [ ] T010 [US8] Keep each invention, name and licence as a position with a yearly decision to keep or drop it, in `backend/crates/services/qip-venture/src/owned_rights.rs` (new)
  - Key: ALG-VENTURE-RIGHTS-01
  - Covers: AC-039 to AC-042
  - Needs: ALG-VENTURE-ROUTES-01, ALG-LEDGER-DUTIES-01
  - Risk: Standard
  - Proof: `cargo test -p qip-venture owned_rights`; each condition with its made-up case, once kept and once broken
  - Break: renew a right without asking
- [ ] T011 [US8] Learn why customers come, complain and leave, without secret profiles, in `backend/crates/services/qip-venture/src/why_they_leave.rs` (new)
  - Key: ALG-VENTURE-LEAVING-01
  - Covers: AC-043 to AC-046
  - Needs: ALG-VENTURE-SALES-01
  - Risk: Standard
  - Proof: `cargo test -p qip-venture why_they_leave`; each condition with its made-up case, once kept and once broken
  - Break: ask for the reason before the exit is done

## Phase 12: User Story 9 - Bring its brains to life (Priority: P2)

**Goal**: each brain answers from its own inputs, keeps its own memory, is judged from outside and fails as written.

**Independent Test**: made-up inputs, a planted case and a switched-off brain.

- [ ] T012 [US9] Build the Venture Capital brain, whose purpose is written as "Judge early companies and our own ventures with staged money", with the inputs "Teams, markets, traction", the outputs "Stage decisions, reserve plan" and a memory of its own: "Failures by cause", in `backend/crates/services/qip-mesh/src/brains/venture_capital.rs` (new)
  - Key: ALG-VENTURE-BRAIN-28
  - Covers: AC-047 to AC-050
  - Needs: ALG-REGION-BRAINS-01, ALG-VENTURE-TRANCHE-01
  - Risk: Standard
  - Proof: `cargo test -p qip-mesh brains::venture_capital`; the planted case, an input removed, the brain switched off, a case from its memory found again; measure: calibration by stage; fastest path `EP-4`; first methods to try: Real options, base rates by stage
  - Break: release the money because the team is strong
- [ ] T013 [US9] Build the Commercial brain, whose purpose is written as "Know customers, prices, channels and demand", with the inputs "Market and customer data with rights", the outputs "Segments, price tests, channel plans" and a memory of its own: "Test results", in `backend/crates/services/qip-mesh/src/brains/commercial.rs` (new)
  - Key: ALG-VENTURE-BRAIN-29
  - Covers: AC-050 to AC-053
  - Needs: ALG-REGION-BRAINS-01, ALG-VENTURE-ECONOMICS-01
  - Risk: Standard
  - Proof: `cargo test -p qip-mesh brains::commercial`; the planted case, an input removed, the brain switched off, a case from its memory found again; measure: forecast demand against sales; fastest path `EP-4`; first methods to try: Demand and price elasticity, uplift models
  - Break: choose the price that sells most
- [ ] T014 [US9] Build the Product Innovation brain, whose purpose is written as "Find needs and turn them into products and services", with the inputs "Complaints, searches, patents, technology", the outputs "Product concepts, tests, requirements" and a memory of its own: "Concepts that failed", in `backend/crates/services/qip-mesh/src/brains/product_innovation.rs` (new)
  - Key: ALG-VENTURE-BRAIN-30
  - Covers: AC-050, AC-054 to AC-056
  - Needs: ALG-REGION-BRAINS-01, ALG-VENTURE-DEMAND-01
  - Risk: Standard
  - Proof: `cargo test -p qip-mesh brains::product_innovation`; the planted case, an input removed, the brain switched off, a case from its memory found again; measure: paid demand per test dollar; fastest path `EP-6`; first methods to try: Need clustering, generative design
  - Break: propose the product without the failed one

## Phase 13: User Story 10 - Prove this feature against the blueprint's own lists (Priority: P2)

**Goal**: failures are survived, forms and records keep their rules, and worked examples come out the same.

**Independent Test**: each entry of the lists once, with made-up data.

- [ ] T015 [US10] Test the interfaces `IF-64` and the record kinds `DE-38` against Appendices B and C, in `backend/crates/tests/qip-acceptance/tests/forms_venture.rs` (new)
  - Key: ALG-VENTURE-FORMS-01
  - Covers: AC-057, AC-058
  - Needs: T004, T005, T006, T007
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test forms_venture`; each message right, wrong, old and twice; each record kind written, changed and ended
  - Break: let a changed record overwrite the one before it
- [ ] T016 [US10] Run the figures of `WE-25`, `WE-42` through the finished parts, in `backend/crates/tests/qip-acceptance/tests/examples_venture.rs` (new)
  - Key: ALG-VENTURE-EXAMPLES-01
  - Covers: AC-059
  - Needs: ALG-VENTURE-TRANCHE-01
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test examples_venture`; every figure, every refusal and every waiting time of the example, on made-up data
  - Break: round a difference away

## Dependencies & Execution Order

- T001 comes first. T002 and T003 need it, and T004 needs both.
- T006 needs T003, and T007 needs T002.
- T005 needs T002 and the opportunity record of `ALG-ALLOC`.
- The rule tasks come last and need T001.
- The stories added by the full reading of the blueprint come after the tasks they name in *Needs*.

## Parallel Example

```text
After T001:     T002 beside T003
After T002:   T005 beside T003, or beside T004 once T003 is done
```

## Implementation Strategy

**First useful result**: T001 and T003. The owner can test an idea on paper before spending.
**Then** T002, T004 and T005.
