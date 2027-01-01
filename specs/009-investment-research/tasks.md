# Tasks: Investment Research on Paper

**Input**: Design documents from `specs/009-investment-research/`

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

## Phase 3: User Story 1 - Count every attempt (Priority: P1) 🎯 MVP

**Goal**: luck is not mistaken for skill.

**Independent Test**: run random strategies with a known number of variants.

- [ ] T001 [US1] Refuse a run without a registration, count it before it starts and take the count only from `backend/crates/services/qip-lifecycle/src/trials.rs`, with the verdict in `backend/crates/services/qip-lifecycle/src/gates.rs`
  - Key: ALG-INVEST-COUNT-01
  - Covers: AC-001 to AC-005, AC-028
  - Fields: data-model.md `Strategy.registration`, `Trial.counted_at`, `Verdict.trials`, `Verdict.deflated_score`
  - Needs: ALG-LAB-REGISTER-01
  - Risk: High
  - Proof: `cargo test -p qip-lifecycle`; a stopped run, a typed count, the published table for 200 variants; existing trial tests pass unchanged; each of the four blanks
  - Break: count only runs that finish

## Phase 4: User Story 2 - Test it against the past as it was (Priority: P1)

**Goal**: a test sees only what was known then and pays what it would have cost.

**Independent Test**: plant a look-ahead error, a delisted company and a revised figure.

- [ ] T002 [US2] Require universes with failed companies, subtract every cost including the research, answer a sealed period once and compare with the passive alternative in `backend/crates/services/qip-simulation-engine/src/baseline.rs` and `backend/crates/services/qip-simulation-engine/src/costs.rs`
  - Key: ALG-INVEST-HONEST-01
  - Covers: AC-006 to AC-010, AC-030
  - Fields: data-model.md `Strategy.universe_rule`, `Strategy.costs`, `Verdict.t_statistic`, `Verdict.regimes`
  - Needs: T001, ALG-MEMORY-ASOF-01
  - Risk: High
  - Proof: `cargo test -p qip-simulation-engine`; a planted look-ahead, a delisted company, a revised figure, a second query, one lucky window; an edge that exists on expiry days only
  - Break: use the revised figure at the original date

## Phase 5: User Story 3 - Trade on paper (Priority: P1)

**Goal**: paper trading is as hard as the real thing.

**Independent Test**: replay a day of prices with thin trading, a split and a halt.

- [ ] T003 [P] [US3] Follow splits, dividends, delistings and halts, freeze a book without prices, compare fills with later prices and refuse unmarked results in `backend/crates/services/qip-simulation-engine/src/venue.rs` and `backend/crates/services/qip-execution-engine/src/broker.rs`
  - Key: ALG-INVEST-PAPER-01
  - Covers: AC-011 to AC-015
  - Fields: data-model.md `Paper order.paper`, `Paper order.quote_seen`, `Paper order.fill`
  - Needs: none
  - Risk: High
  - Proof: `cargo test -p qip-simulation-engine -p qip-execution-engine`; a replayed day with thin trading, a split and a halt; an export without the mark is refused; existing paper tests pass unchanged
  - Break: fill at the middle price

## Phase 6: User Story 4 - Keep the wall (Priority: P1)

**Goal**: research cannot become an order.

**Independent Test**: try to reach a broker from every place research runs.

- [ ] T004 [P] [US4] Refuse paper records as positions outside research and record requests for live trading in `backend/crates/services/qip-execution-engine/src/broker.rs`, proven in `backend/crates/tests/qip-acceptance/tests/paper_boundary.rs`
  - Key: ALG-INVEST-WALL-01
  - Covers: AC-016, AC-017, AC-018, AC-026
  - Needs: ALG-EFFECT-ABSENCE-01, ALG-MEMORY-LINEAGE-01, ALG-ACQUIRE-ROOM-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test paper_boundary`; a probe from each research place, a paper record offered as a holding, a live request refused and recorded; the three existing layers unchanged; a deal document, and a summary made from it
  - Break: accept a record whose mark is missing

## Phase 7: User Story 5 - Stop believing in time (Priority: P2)

**Goal**: beliefs about strategies expire.

**Independent Test**: feed a forward series whose edge disappears half way.

- [ ] T005 [US5] Seal forward signals, find a faded edge, retire the strategy and record the verdict as a claim in `backend/crates/services/qip-lifecycle/src/demotion.rs`, with journeys in `backend/crates/tests/qip-acceptance/tests/investment_journeys.rs` (new)
  - Key: ALG-INVEST-RETIRE-01
  - Covers: AC-019, AC-020, AC-021, AC-029
  - Fields: data-model.md `Strategy.state`, `Verdict.result`
  - Needs: T002, T003, ALG-BELIEF-FORECAST-01
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test investment_journeys`; an edge that disappears half way, a signal written after its outcome, a verdict used as an authorization; a profitable strategy with a failed reason
  - Break: retire only after a loss

## Phase 8: User Story 6 - Know what we promised to funds (Priority: P3)

**Goal**: promises to funds are never forgotten.

**Independent Test**: rebuild the published program of three funds.

- [ ] T006 [P] [US6] Record commitments, calls, distributions and values, compute measures, and reserve stressed calls in `backend/crates/services/qip-private-markets/src/funds.rs` (new), replacing the partial record in `backend/crates/services/qip-lifecycle/src/horizon.rs`
  - Key: ALG-INVEST-FUNDS-01
  - Covers: AC-022 to AC-025, AC-027
  - Fields: data-model.md `Fund flow.kind`, `Fund flow.as_of`, `Fund flow.corrects`
  - Needs: ALG-LEDGER-DUTIES-01, ALG-INQUIRY-CALC-01
  - Risk: Standard
  - Proof: `cargo test -p qip-private-markets`; the published program, waterfall and measures, all calls early, no mandate, an irregular series with two rates of return; an amount, a notice and a purpose that do not match
  - Break: treat an estimated value as cash

## Phase 9: Polish & Cross-Cutting Concerns

None. Each task documents its own behavior.

## Phase 10: User Story 7 - Keep the working rules of earlier designs (Priority: P2)

**Goal**: no useful old rule is lost.

**Independent Test**: one made-up case for each rule.

- [ ] T007 [US7] Enforce 10 working rules, each with its own made-up case, in `backend/crates/services/qip-lifecycle/src/working_rules_1.rs` (new)
  - Key: ALG-INVEST-KEPT-01
  - Covers: AC-031
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-lifecycle working_rules_1`; rules `RR-M11`, `RR-M12`, `RR-M13`, `RR-M14`, `RR-M15`, `RR-M16`, `RR-M17`, `RR-M18`, `RR-M19`, `RR-M20`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked
- [ ] T008 [US7] Enforce 10 working rules, each with its own made-up case, in `backend/crates/services/qip-lifecycle/src/working_rules_2.rs` (new)
  - Key: ALG-INVEST-KEPT-02
  - Covers: AC-032, AC-033
  - Needs: T007
  - Risk: High
  - Proof: `cargo test -p qip-lifecycle working_rules_2`; rules `RR-M21`, `RR-M22`, `RR-M32`, `RR-W29`, `RR-R43`, `RR-C18`, `RR-L55`, `RR-R55`, `RR-M59`, `RR-M62`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked

## Dependencies & Execution Order

- T001 waits for the register in `ALG-LAB`. T002 follows T001.
- T003 needs nothing. T004 waits for the absence probe of `ALG-EFFECT`, the lineage of `ALG-MEMORY` and the deal room of `ALG-ACQUIRE`.
- T005 needs T002 and T003. T006 stands alone once duties exist.
- The rule tasks come last and need T001.

## Parallel Example

```text
At the start:  T003
Later:         T001, T004 and T006 beside each other (separate crates)
```

## Implementation Strategy

**First useful result**: T003. It improves what already runs and waits for nothing.
**Then** T001, T002 and T004, then T005 and T006.
