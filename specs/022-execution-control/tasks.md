# Tasks: Environments and Independent Execution Control

**Input**: Design documents from `specs/022-execution-control/`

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

## Phase 3: User Story 1 - Keep seven environments apart (Priority: P1) 🎯 MVP

**Goal**: testing never touches anything real.

**Independent Test**: send a record from each environment to each other.

- [ ] T001 [US1] Put one of seven environments on records, identities and signatures and refuse mixing, in `backend/crates/libs/qip-contracts/src/environment.rs` (new)
  - Key: ALG-EXECUTE-LABEL-01
  - Covers: AC-001, AC-002, AC-003, AC-004, AC-028
  - Fields: data-model.md `Environment.kind`, `Environment.label`
  - Needs: none
  - Risk: High
  - Proof: `cargo test -p qip-contracts`; each pair of environments, a record without one, a build without the test crates; `paper_boundary` passes unchanged; a compile-fail test and a source scan in `paper_boundary` for a production value outside tests
  - Break: treat a missing label as paper

## Phase 4: User Story 2 - Hold the five keys (Priority: P1)

**Goal**: five separate holders must agree, and today none does.

**Independent Test**: try every combination of missing keys.

- [ ] T002 [US2] Decide from five separate answers in `backend/crates/services/qip-risk-engine/src/keys.rs` (new), with no way to record an activation
  - Key: ALG-EXECUTE-KEYS-01
  - Covers: AC-005, AC-006, AC-007, AC-022, AC-027
  - Needs: T001, ALG-AUTH-TYPES-01
  - Risk: Restricted
  - Proof: `cargo test -p qip-risk-engine`; all 31 incomplete combinations, a forged key, each setting of the platform; the three layers that refuse live trading unchanged and their tests green; the complete synthetic set admitted for the simulated venue, and a compile-fail test for production; one identity with two keys
  - Break: answer yes when four keys are present

## Phase 5: User Story 3 - Check risk from outside (Priority: P1)

**Goal**: the judge of an order is not its author.

**Independent Test**: send a million random orders.

- [ ] T003 [US3] Run the fourteen checks in a separate program for simulated orders with its own prices and exposure, in `backend/crates/apps/qip-riskd/` (new)
  - Key: ALG-EXECUTE-CHECK-01
  - Covers: AC-008, AC-009, AC-010, AC-011, AC-024, AC-025
  - Fields: data-model.md `Permit.order_digest`, `Permit.expires_at`, `Permit.state`, `Permit.environment`
  - Needs: T002, ALG-AUTH-LIMITS-01
  - Risk: High
  - Proof: `cargo test -p qip-riskd`; a million random orders, each input missing, a restart with open orders, a used permit; a permit for production cannot be made; each brake just before and after its limit, a destination of 23 and 25 hours
  - Break: read exposure from the strategy

## Phase 6: User Story 4 - Never lose or double an order (Priority: P1)

**Goal**: silence is treated as danger.

**Independent Test**: cut the connection at every step against a simulated venue.

- [ ] T004 [US4] Keep one number for life, the state *unknown* and replay after a break, in `backend/crates/services/qip-execution-engine/src/oms.rs`
  - Key: ALG-EXECUTE-ORDERS-01
  - Covers: AC-012, AC-013, AC-014, AC-023
  - Fields: data-model.md `Order record.number`, `Order record.state`, `Order record.fills`
  - Needs: T003
  - Risk: High
  - Proof: `cargo test -p qip-execution-engine`; the connection cut at every step against the simulated venue, repeated and late fills; existing order tests pass unchanged; a journal that fails
  - Break: send again after a pause
- [ ] T005 [P] [US4] Hold every simulated adapter to one suite with all kinds of error in the existing `backend/crates/services/qip-brokers/tests/conformance.rs`, whose present tests stay unchanged
  - Key: ALG-EXECUTE-SUITE-01
  - Covers: AC-015
  - Needs: T001
  - Risk: Standard
  - Proof: `cargo test -p qip-brokers`; silence, repeats, wrong numbers, a missing feature; no address outside the machine
  - Break: map silence to a refusal

## Phase 7: User Story 5 - Know what is owned (Priority: P1)

**Goal**: ownership is proven from four sides.

**Independent Test**: plant one lost and one repeated report.

- [ ] T006 [US5] Keep four views apart, stop an account on a difference and hold unsettled money, in `backend/crates/services/qip-capital/src/ledger/views.rs` (new)
  - Key: ALG-EXECUTE-VIEWS-01
  - Covers: AC-016, AC-017, AC-018, AC-026
  - Fields: data-model.md `Position view.source`, `Position view.quantity`, `Position view.settles_at`
  - Needs: T004, ALG-LEDGER-BOOKS-01
  - Risk: High
  - Proof: `cargo test -p qip-capital`; one lost and one repeated report, a trade before settlement, a closed day in two currencies; the printed list against the books
  - Break: take the newer of two views

## Phase 8: User Story 6 - Let the law answer first (Priority: P2)

**Goal**: the law is asked before the market.

**Independent Test**: ask for ten activities with and without records.

- [ ] T007 [P] [US6] Answer no without a dated record from a named adviser for the activity, person, entity and place, in `backend/crates/libs/qip-compliance/src/eligibility.rs`
  - Key: ALG-EXECUTE-LAW-01
  - Covers: AC-019, AC-020, AC-021
  - Fields: data-model.md `Eligibility answer.answer`, `Eligibility answer.adviser`, `Eligibility answer.ends_at`, `Eligibility answer.signer`, `Eligibility answer.signature`, `Eligibility answer.place`
  - Needs: none
  - Risk: High
  - Proof: `cargo test -p qip-compliance`; no record, an ended one, two that disagree, an unknown place; existing eligibility tests pass unchanged; a valid name without a signature, a signature of the owner
  - Break: keep an ended answer for a day

## Phase 9: Polish & Cross-Cutting Concerns

- [ ] T008 Prove the whole control path on simulated venues in `backend/crates/tests/qip-acceptance/tests/execution_control_journeys.rs` (new)
  - Key: ALG-EXECUTE-JOURNEY-01
  - Covers: AC-003, AC-005, AC-012, AC-016
  - Needs: T004, T006, T007
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test execution_control_journeys --test paper_boundary`; a halt with an open leg, a day's end, no real venue named anywhere
  - Break: skip the comparison after a reconnect

## Phase 10: User Story 7 - Keep the working rules of earlier designs (Priority: P2)

**Goal**: no useful old rule is lost.

**Independent Test**: one made-up case for each rule.

- [ ] T009 [US7] Enforce 11 working rules, each with its own made-up case, in `backend/crates/services/qip-execution-engine/src/working_rules_1.rs` (new)
  - Key: ALG-EXECUTE-KEPT-01
  - Covers: AC-029
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-execution-engine working_rules_1`; rules `RR-M01`, `RR-M02`, `RR-M03`, `RR-M04`, `RR-M05`, `RR-M06`, `RR-M07`, `RR-M08`, `RR-M09`, `RR-M10`, `RR-R03`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked
- [ ] T010 [US7] Enforce 11 working rules, each with its own made-up case, in `backend/crates/services/qip-execution-engine/src/working_rules_2.rs` (new)
  - Key: ALG-EXECUTE-KEPT-02
  - Covers: AC-030
  - Needs: T009
  - Risk: High
  - Proof: `cargo test -p qip-execution-engine working_rules_2`; rules `RR-R04`, `RR-R05`, `RR-R06`, `RR-R07`, `RR-R08`, `RR-R09`, `RR-R17`, `RR-R18`, `RR-R19`, `RR-R20`, `RR-R21`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked
- [ ] T011 [US7] Enforce 11 working rules, each with its own made-up case, in `backend/crates/services/qip-execution-engine/src/working_rules_3.rs` (new)
  - Key: ALG-EXECUTE-KEPT-03
  - Covers: AC-031
  - Needs: T010
  - Risk: High
  - Proof: `cargo test -p qip-execution-engine working_rules_3`; rules `RR-R22`, `RR-M30`, `RR-M31`, `RR-M33`, `RR-M34`, `RR-M36`, `RR-R32`, `RR-R33`, `RR-R36`, `RR-R37`, `RR-R38`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked
- [ ] T012 [US7] Enforce 11 working rules, each with its own made-up case, in `backend/crates/services/qip-execution-engine/src/working_rules_4.rs` (new)
  - Key: ALG-EXECUTE-KEPT-04
  - Covers: AC-032
  - Needs: T011
  - Risk: High
  - Proof: `cargo test -p qip-execution-engine working_rules_4`; rules `RR-M42`, `RR-M43`, `RR-M44`, `RR-M45`, `RR-R42`, `RR-M48`, `RR-R44`, `RR-R48`, `RR-R49`, `RR-R50`, `RR-R51`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked
- [ ] T013 [US7] Enforce 7 working rules, each with its own made-up case, in `backend/crates/services/qip-execution-engine/src/working_rules_5.rs` (new)
  - Key: ALG-EXECUTE-KEPT-05
  - Covers: AC-033, AC-034
  - Needs: T012
  - Risk: High
  - Proof: `cargo test -p qip-execution-engine working_rules_5`; rules `RR-M54`, `RR-M55`, `RR-M56`, `RR-M57`, `RR-M58`, `RR-M60`, `RR-R57`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked

## Phase 11: User Story 8 - Close what a full reading found missing (Priority: P2)

**Goal**: parts of the blueprint that no story above covers.

**Independent Test**: the made-up case named in each condition.

- [ ] T014 [US8] Rehearse the end of an activation and prove that nothing of it remains, in `backend/crates/services/qip-execution-engine/src/activation_end.rs` (new)
  - Key: ALG-EXECUTE-AFTERWARDS-01
  - Covers: AC-035 to AC-037
  - Needs: ALG-EXECUTE-KEYS-01, ALG-EXECUTE-LABEL-01
  - Risk: High
  - Proof: `cargo test -p qip-execution-engine activation_end`; each condition with its made-up case, once kept and once broken
  - Break: leave the route open when the credential ends
- [ ] T015 [US8] Let a strategy climb its stages only with the evidence each stage asks for, in `backend/crates/services/qip-execution-engine/src/strategy_stages.rs` (new)
  - Key: ALG-EXECUTE-STAGES-01
  - Covers: AC-038 to AC-041
  - Needs: ALG-EXECUTE-KEYS-01, ALG-INVEST-HONEST-01
  - Risk: High
  - Proof: `cargo test -p qip-execution-engine strategy_stages`; each condition with its made-up case, once kept and once broken
  - Break: count days without decisions
- [ ] T016 [US8] Admit a simulated venue by a signed capability sheet and a fixed list of steps, in `backend/crates/services/qip-execution-engine/src/venue_sheets.rs` (new)
  - Key: ALG-EXECUTE-SHEETS-01
  - Covers: AC-042 to AC-045
  - Needs: ALG-EXECUTE-SUITE-01
  - Risk: High
  - Proof: `cargo test -p qip-execution-engine venue_sheets`; each condition with its made-up case, once kept and once broken
  - Break: keep the venue after its interface changed
- [ ] T017 [US8] Take every simulated order permit out of its envelope first, and never enlarge the envelope, in `backend/crates/services/qip-execution-engine/src/envelope_deduction.rs` (new)
  - Key: ALG-EXECUTE-DEDUCT-01
  - Covers: AC-046 to AC-049
  - Needs: ALG-EXECUTE-CHECK-01, ALG-REGION-TOTAL-01
  - Risk: High
  - Proof: `cargo test -p qip-execution-engine envelope_deduction`; each condition with its made-up case, once kept and once broken
  - Break: deduct after the order was filled
- [ ] T018 [US8] Follow each simulated trade through settlement and treat a failed delivery as a break, in `backend/crates/services/qip-execution-engine/src/settlement.rs` (new)
  - Key: ALG-EXECUTE-SETTLE-01
  - Covers: AC-050 to AC-052
  - Needs: ALG-EXECUTE-VIEWS-01
  - Risk: High
  - Proof: `cargo test -p qip-execution-engine settlement`; each condition with its made-up case, once kept and once broken
  - Break: count cash on the trade date
- [ ] T019 [US8] Store an exit plan with every simulated position and play the seven execution failures against it, in `backend/crates/services/qip-execution-engine/src/exit_plan.rs` (new)
  - Key: ALG-EXECUTE-EXITPLAN-01
  - Covers: AC-053 to AC-056
  - Needs: ALG-EXECUTE-CHECK-01, ALG-EXECUTE-ORDERS-01
  - Risk: High
  - Proof: `cargo test -p qip-execution-engine exit_plan`; each condition with its made-up case, once kept and once broken
  - Break: trap a reduction behind the full list

## Phase 12: User Story 9 - Prove this feature against the blueprint's own lists (Priority: P2)

**Goal**: failures are survived, forms and records keep their rules, and worked examples come out the same.

**Independent Test**: each entry of the lists once, with made-up data.

- [ ] T020 [US9] Plant the failures `FM-150` to `FM-157` (legal and regulatory) one at a time and check signal, first response, warning and recovery, in `backend/crates/tests/qip-acceptance/tests/drills_execute_01.rs` (new)
  - Key: ALG-EXECUTE-DRILL-01
  - Covers: AC-057, AC-058
  - Needs: ALG-EXECUTE-LAW-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test drills_execute_01`; each entry of §47.14 once, on a test copy with made-up data; a silent failure
  - Break: let one failure pass without its signal and still report the drill as good
- [ ] T021 [US9] Plant the failures `FM-196` to `FM-207` (worldwide intelligence and production execution) one at a time and check signal, first response, warning and recovery, in `backend/crates/tests/qip-acceptance/tests/drills_execute_02.rs` (new)
  - Key: ALG-EXECUTE-DRILL-02
  - Covers: AC-058, AC-059
  - Needs: ALG-EXECUTE-JOURNEY-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test drills_execute_02`; each entry of §47.19 once, on a test copy with made-up data; a silent failure
  - Break: let one failure pass without its signal and still report the drill as good
- [ ] T022 [US9] Plant the failures `FM-208` to `FM-219` (worldwide intelligence and production execution) one at a time and check signal, first response, warning and recovery, in `backend/crates/tests/qip-acceptance/tests/drills_execute_03.rs` (new)
  - Key: ALG-EXECUTE-DRILL-03
  - Covers: AC-058, AC-060
  - Needs: ALG-EXECUTE-JOURNEY-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test drills_execute_03`; each entry of §47.19 once, on a test copy with made-up data; a silent failure
  - Break: let one failure pass without its signal and still report the drill as good
- [ ] T023 [US9] Test the interfaces `IF-47`, `IF-77`, `IF-78`, `IF-80`, `IF-84`, `IF-85`, `IF-89` and the record kinds `DE-87`, `DE-88`, `DE-94`, `DE-103` against Appendices B and C, in `backend/crates/tests/qip-acceptance/tests/forms_execute.rs` (new)
  - Key: ALG-EXECUTE-FORMS-01
  - Covers: AC-061, AC-062
  - Needs: T005, T008
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test forms_execute`; each message right, wrong, old and twice; each record kind written, changed and ended
  - Break: let a changed record overwrite the one before it
- [ ] T024 [US9] Run the figures of `WE-37` through the finished parts, in `backend/crates/tests/qip-acceptance/tests/examples_execute.rs` (new)
  - Key: ALG-EXECUTE-EXAMPLES-01
  - Covers: AC-063
  - Needs: ALG-EXECUTE-ORDERS-01
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test examples_execute`; every figure, every refusal and every waiting time of the example, on made-up data
  - Break: round a difference away

## Dependencies & Execution Order

- T001 first. T002, T003 and T004 follow in that order. T006 needs T004.
- T005 and T007 are free after T001 and from the start.
- A connector to a real venue has no task. It would be specified after `OD-LIVE`.
- The rule tasks come last and need T001.
- The stories added by the full reading of the blueprint come after the tasks they name in *Needs*.

## Parallel Example

```text
At the start:  T001, T007
Later:         T002 beside T005
```

## Implementation Strategy

**First useful result**: T001 and T007, which make testing and permission explicit everywhere.
**Then** T002, T003, T004 and T005, then T006 and T008.
**Never here**: a real venue.
