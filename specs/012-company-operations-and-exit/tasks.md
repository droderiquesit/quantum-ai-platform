# Tasks: Company Operations and Exit

**Input**: Design documents from `specs/012-company-operations-and-exit/`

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

## Phase 3: User Story 1 - Keep companies apart (Priority: P1) 🎯 MVP

**Goal**: trouble in one company stays there.

**Independent Test**: try to read and pay across two synthetic companies.

- [ ] T001 [US1] Put the company into every key, take it from identity, and refuse reads, payments and approvals that cross, in `backend/crates/services/qip-companies/` (new)
  - Key: ALG-OPERATE-WALL-01
  - Covers: AC-001 to AC-005
  - Needs: ALG-LEDGER-ENTITIES-01
  - Risk: High
  - Proof: `cargo test -p qip-companies`; every operation called with another company's identity, a payment without an agreement, a guarantee missing from the register, a benchmark without approval
  - Break: take the company from the request

## Phase 4: User Story 2 - See the whole without mixing (Priority: P1)

**Goal**: one true picture without opening any books.

**Independent Test**: combine the packs of a parent and two companies with planted differences.

- [ ] T002 [US2] Combine signed packs, cancel items by pair, translate currency and mark gaps in `backend/crates/services/qip-money-engine/src/group.rs` (new)
  - Key: ALG-OPERATE-GROUP-01
  - Covers: AC-006 to AC-010, AC-028, AC-033
  - Fields: data-model.md `Report pack.signer`, `Report pack.version`, `Group report.complete`, `Group report.differences`, `Group report.rates`
  - Needs: T001, ALG-LEDGER-CLOSE-01
  - Risk: High
  - Proof: `cargo test -p qip-money-engine group`; a planted difference of one cent, a late pack, two currencies, a corrected pack, the same packs in another order; a pack with invented sales; a guarantee between two companies
  - Break: report complete with a pack missing

## Phase 5: User Story 3 - Count only real savings (Priority: P1)

**Goal**: savings are real or they are not counted.

**Independent Test**: feed months of books with a real, a false and a temporary saving.

- [ ] T003 [US3] Keep initiatives with class, evidence from closed months and stop rules in `backend/crates/services/qip-companies/src/initiatives.rs` (new)
  - Key: ALG-OPERATE-IMPROVE-01
  - Covers: AC-011 to AC-016, AC-031
  - Fields: data-model.md `Initiative.class`, `Initiative.closes_seen`, `Initiative.stop_rule`, `Initiative.measure`
  - Needs: T002, ALG-BELIEF-CAUSE-01
  - Risk: Standard
  - Proof: `cargo test -p qip-companies initiatives`; a real, a false and a temporary saving, a contract, a pilot, a changed multiple, a saving that raises another cost; an early change of prices
  - Break: verify after one month

## Phase 6: User Story 4 - Help on agreed terms (Priority: P2)

**Goal**: help has a price and an end.

**Independent Test**: bill a synthetic service under an agreement.

- [ ] T004 [US4] Keep service agreements, refuse charges outside them and end access with them in `backend/crates/services/qip-companies/src/agreements.rs` (new)
  - Key: ALG-OPERATE-SERVICES-01
  - Covers: AC-017, AC-018, AC-019
  - Fields: data-model.md `Service agreement.price_basis`
  - Needs: T001
  - Risk: Standard
  - Proof: `cargo test -p qip-companies agreements`; no agreement, a share of savings, an ended service that still reads
  - Break: allow a charge after the end date

## Phase 7: User Story 5 - Grow by buying or building (Priority: P2)

**Goal**: growth is chosen with its worst case in view.

**Independent Test**: rebuild the published add-on and growth comparison.

- [ ] T005 [P] [US5] Compare an add-on with organic growth by the same rules, with a failed integration and the rule of one at a time, in `backend/crates/services/qip-private-markets/src/growth.rs` (new)
  - Key: ALG-OPERATE-GROWTH-01
  - Covers: AC-020, AC-021, AC-022, AC-032
  - Needs: ALG-ACQUIRE-STRUCTURE-01
  - Risk: Standard
  - Proof: `cargo test -p qip-private-markets growth`; the published values for each chance of failure and cost of a customer, and the failed case; a planted owner who retires
  - Break: use speculative savings in the price

## Phase 8: User Story 6 - Ask whether to keep it (Priority: P2)

**Goal**: holding is a decision, taken every quarter.

**Independent Test**: rebuild the published sale and holding case.

- [ ] T006 [P] [US6] Compare ten choices, compute sale proceeds, the return needed elsewhere and the tests before a distribution in `backend/crates/services/qip-private-markets/src/exit.rs` (new), with the journeys in `backend/crates/tests/qip-acceptance/tests/company_journeys.rs` (new)
  - Key: ALG-OPERATE-KEEP-01
  - Covers: AC-023 to AC-027, AC-034
  - Fields: data-model.md `Company review.options`, `Company review.redeploy_return`
  - Needs: T002, ALG-ACQUIRE-STRUCTURE-01
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test company_journeys`; the published sale and holding case, each broken test of a distribution, a company with missing inputs; a purchase offered on the next day
  - Break: leave out an option without a reason

## Phase 9: Polish & Cross-Cutting Concerns

None. Each task documents its own behavior.

## Phase 10: Additions from the coverage review

**Goal**: close gaps an independent reader found in the blueprint's examples, failure register and control matrix.

- [ ] T007 [US2] Test loan terms each month on the lender's definitions, compute repairs, and rerun stresses after a shock, in `backend/crates/services/qip-companies/src/covenants.rs` (new)
  - Key: ALG-OPERATE-COVENANTS-01
  - Covers: AC-029, AC-030
  - Fields: data-model.md `Covenant test.definition_ref`, `Covenant test.headroom`
  - Needs: T002, ALG-ACQUIRE-STRUCTURE-01
  - Risk: High
  - Proof: `cargo test -p qip-companies covenants`; a term just met and just missed, the lender's definition against the usual one, a jump of two points in interest
  - Break: use the usual definition in place of the lender's

## Phase 11: User Story 7 - Keep the working rules of earlier designs (Priority: P2)

**Goal**: no useful old rule is lost.

**Independent Test**: one made-up case for each rule.

- [ ] T008 [US7] Enforce 7 working rules, each with its own made-up case, in `backend/crates/services/qip-money-engine/src/working_rules_1.rs` (new)
  - Key: ALG-OPERATE-KEPT-01
  - Covers: AC-035
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-money-engine working_rules_1`; rules `RR-O01`, `RR-O02`, `RR-O03`, `RR-O04`, `RR-O05`, `RR-O06`, `RR-O07`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked
- [ ] T009 [US7] Enforce 7 working rules, each with its own made-up case, in `backend/crates/services/qip-money-engine/src/working_rules_2.rs` (new)
  - Key: ALG-OPERATE-KEPT-02
  - Covers: AC-036, AC-037
  - Needs: T008
  - Risk: High
  - Proof: `cargo test -p qip-money-engine working_rules_2`; rules `RR-O08`, `RR-O09`, `RR-O10`, `RR-O11`, `RR-O12`, `RR-O13`, `RR-O14`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked

## Dependencies & Execution Order

- T001 comes first, then T002. T003 needs T002; T004 needs T001.
- T005 needs only the structures of `ALG-ACQUIRE`. T006 needs T002 as well.
- The rule tasks come last and need T001.

## Parallel Example

```text
At the start:   T001 beside T005
After T001:     T002 beside T004
After T002:    T003 beside T006
```

## Implementation Strategy

**First useful result**: T005 and T006 help before any company is owned, because they price a plan.
**Real use** of T001, T002 and T003 starts with the first company. They are built late for that reason, and T001 before any real data.
