# Tasks: Regional and Local Intelligence

**Input**: Design documents from `specs/018-regional-intelligence/`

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

## Phase 3: User Story 1 - Know which brains exist and how good they are (Priority: P1) 🎯 MVP

**Goal**: every answer has a known author with a record.

**Independent Test**: ask one question of three registered brains and one unregistered.

- [ ] T001 [P] [US1] Register brains with every attribute, refuse answers from unregistered ones and keep the version and trust used, in `backend/crates/services/qip-mesh/src/brains.rs` (new)
  - Key: ALG-REGION-BRAINS-01
  - Covers: AC-001, AC-002, AC-003, AC-019
  - Fields: data-model.md `Brain.version`, `Brain.trust`, `Brain.ends`
  - Needs: none
  - Risk: Standard
  - Proof: `cargo test -p qip-mesh`; a contract missing each attribute in turn, an expired brain, the trust of a month ago; all 46 contracts and eleven regions loaded, one of them removed
  - Break: accept a brain without an end

## Phase 4: User Story 2 - Act alone inside an envelope (Priority: P1)

**Goal**: a region works alone and never beyond its grant.

**Independent Test**: cut one region off for 24 simulated hours.

- [ ] T002 [US2] Narrow every limit by the age of the envelope on a forward-only clock in `backend/crates/edge/qip-edge/src/envelope.rs`
  - Key: ALG-REGION-AGING-01
  - Covers: AC-004 to AC-006, AC-008, AC-020
  - Fields: data-model.md `Envelope.sequence`, `Envelope.issued_at`, `Envelope.signature`
  - Needs: none
  - Risk: High
  - Proof: `cargo test -p qip-edge`; 59 and 61 minutes, a minute before and after 4 and 24 hours, a hedge in each band, an old sequence, another region's envelope, a clock set back; existing envelope tests pass unchanged; a silent, crossed and late feed at a local node, a larger slice asked for; `cargo test -p qip-acceptance --test paper_boundary --test security --test compliance_proof` unchanged
  - Break: measure the age on the wall clock

## Phase 5: User Story 3 - Keep the total inside the limit (Priority: P1)

**Goal**: all regions together stay inside one limit.

**Independent Test**: issue envelopes at the same time from several callers.

- [ ] T003 [US3] Reserve the whole loss budget before signing, count silence as full use and refuse a sum above the limit in `backend/crates/services/qip-capital/src/envelope.rs`
  - Key: ALG-REGION-TOTAL-01
  - Covers: AC-009, AC-010, AC-011, AC-021
  - Fields: data-model.md `Envelope.loss_budget`
  - Needs: T002, ALG-AUTH-LIMITS-01
  - Risk: High
  - Proof: `cargo test -p qip-capital`; parallel callers, random message orders, a silent region, a halt with messages down; a compile-fail test and source scan for an envelope that names a real venue, a simulated one without the owner's limit; the three boundary suites unchanged
  - Break: free the budget when a region stops answering

## Phase 6: User Story 4 - Share what was learned (Priority: P2)

**Goal**: one region's surprise helps the others.

**Independent Test**: send a surprise from one region and count the traffic.

- [ ] T004 [US4] Send typed beliefs, surprises and lessons with their end, halts and envelopes first, in `backend/crates/libs/qip-peer/src/beliefs.rs` (new)
  - Key: ALG-REGION-EXCHANGE-01
  - Covers: AC-012, AC-013, AC-014, AC-022, AC-026
  - Fields: data-model.md `Regional belief.distribution`, `Regional belief.ends_at`, `Regional belief.author`
  - Needs: T001
  - Risk: Standard
  - Proof: `cargo test -p qip-peer`; a belief without each required part, a full link, a lesson that fails locally; a planted confined record in each kind of message, a journal that passes; a planted lead of 200 ms
  - Break: send messages in arrival order

## Phase 7: User Story 5 - Tell time honestly (Priority: P2)

**Goal**: no false order of events.

**Independent Test**: replay events closer together than the clock error.

- [ ] T005 [P] [US5] Carry the error of each time, show unknown order and stop a path whose clock is outside its bound, in `backend/crates/edge/qip-sequencing/src/clock.rs`
  - Key: ALG-REGION-TIME-01
  - Covers: AC-015, AC-016, AC-023, AC-024, AC-025
  - Fields: data-model.md `Time reading.error`
  - Needs: none
  - Risk: Standard
  - Proof: `cargo test -p qip-sequencing`; events closer than the error, a drifting clock; a path with added delay, loss and jitter on a simulated link, a placement proposal without its cost; a lookup with the global layer down
  - Break: order by the value alone

## Phase 8: User Story 6 - Come back after a loss (Priority: P2)

**Goal**: a returning node knows what it holds.

**Independent Test**: destroy a region in a test and rebuild it.

- [ ] T006 [US6] Compare positions before the first decision, give full limits only with a new envelope and let only the newest fence act, with journeys in `backend/crates/tests/qip-acceptance/tests/regional_journeys.rs` (new)
  - Key: ALG-REGION-RETURN-01
  - Covers: AC-007, AC-017, AC-018
  - Needs: T003, T004
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test regional_journeys`; 24 hours alone, a planted difference, two copies
  - Break: trust the journal without comparing

## Phase 9: Polish & Cross-Cutting Concerns

None. Each task documents its own behavior.

## Phase 10: User Story 7 - Keep the working rules of earlier designs (Priority: P2)

**Goal**: no useful old rule is lost.

**Independent Test**: one made-up case for each rule.

- [ ] T007 [US7] Enforce 12 working rules, each with its own made-up case, in `backend/crates/services/qip-mesh/src/working_rules.rs` (new)
  - Key: ALG-REGION-KEPT-01
  - Covers: AC-027, AC-028
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-mesh working_rules`; rules `RR-M28`, `RR-M29`, `RR-M35`, `RR-M39`, `RR-R34`, `RR-R35`, `RR-M41`, `RR-R41`, `RR-W28`, `RR-M46`, `RR-M47`, `RR-M51`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked

## Phase 11: User Story 8 - Close what a full reading found missing (Priority: P2)

**Goal**: parts of the blueprint that no story above covers.

**Independent Test**: the made-up case named in each condition.

- [ ] T008 [US8] Run all eleven coverage regions in one process and split them later without changing a result, in `backend/crates/services/qip-mesh/src/eleven_regions.rs` (new)
  - Key: ALG-REGION-ELEVENREG-01
  - Covers: AC-029 to AC-031
  - Needs: ALG-REGION-TOTAL-01, ALG-REGION-EXCHANGE-01
  - Risk: Standard
  - Proof: `cargo test -p qip-mesh eleven_regions`; each condition with its made-up case, once kept and once broken
  - Break: let two regions share one journal
- [ ] T009 [US8] Destroy a simulated region and rebuild it within 60 minutes while neighbors can only reduce, in `backend/crates/services/qip-mesh/src/region_rebuild.rs` (new)
  - Key: ALG-REGION-REBUILD-01
  - Covers: AC-032 to AC-035
  - Needs: ALG-REGION-RETURN-01, ALG-REGION-TOTAL-01
  - Risk: High
  - Proof: `cargo test -p qip-mesh region_rebuild`; each condition with its made-up case, once kept and once broken
  - Break: let the neighbor open a position

## Phase 12: User Story 9 - Bring its brains to life (Priority: P2)

**Goal**: each brain answers from its own inputs, keeps its own memory, is judged from outside and fails as written.

**Independent Test**: made-up inputs, a planted case and a switched-off brain.

- [ ] T010 [US9] Build the Global Intelligence brain, whose purpose is written as "Keep one current picture of the world; find links between regions; set enterprise priorities", with the inputs "Regional beliefs, world models, macro and news evidence", the outputs "Global belief state, priority questions, regime" and a memory of its own: "Global belief history", in `backend/crates/services/qip-mesh/src/brains/global_intelligence.rs` (new)
  - Key: ALG-REGION-BRAIN-01
  - Covers: AC-036 to AC-039
  - Needs: ALG-REGION-BRAINS-01, ALG-REGION-EXCHANGE-01
  - Risk: Standard
  - Proof: `cargo test -p qip-mesh brains::global_intelligence`; the planted case, an input removed, the brain switched off, a case from its memory found again; measure: global forecasts scored by horizon; fastest path `EP-4`; first methods to try: Ensemble over competing world models, graph neural networks on relations
  - Break: average the two reports into one calm number
- [ ] T011 [US9] Build the Regional Intelligence brain, whose purpose is written as "Understand one region and decide inside its envelope", with the inputs "Regional feeds, news, rules, inventory, capital", the outputs "Regional beliefs, plans, capital use, alarms" and a memory of its own: "Regional episodes, local calendars", in `backend/crates/services/qip-mesh/src/brains/regional_intelligence.rs` (new)
  - Key: ALG-REGION-BRAIN-03
  - Covers: AC-039 to AC-042
  - Needs: ALG-REGION-BRAINS-01, ALG-REGION-AGING-01
  - Risk: Standard
  - Proof: `cargo test -p qip-mesh brains::regional_intelligence`; the planted case, an input removed, the brain switched off, a case from its memory found again; measure: regional calibration, profit per unit of envelope; fastest path `EP-2`; first methods to try: Compact fused models, regional graph, solver with deadline
  - Break: extend the envelope because the region did well

## Phase 13: User Story 10 - Prove this feature against the blueprint's own lists (Priority: P2)

**Goal**: failures are survived, forms and records keep their rules, and worked examples come out the same.

**Independent Test**: each entry of the lists once, with made-up data.

- [ ] T012 [US10] Test the interfaces `IF-69`, `IF-70`, `IF-74` and the record kinds `DE-82`, `DE-83`, `DE-100` against Appendices B and C, in `backend/crates/tests/qip-acceptance/tests/forms_region.rs` (new)
  - Key: ALG-REGION-FORMS-01
  - Covers: AC-043, AC-044
  - Needs: T005, T006
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test forms_region`; each message right, wrong, old and twice; each record kind written, changed and ended
  - Break: let a changed record overwrite the one before it
- [ ] T013 [US10] Run the figures of `WE-34`, `WE-36` through the finished parts, in `backend/crates/tests/qip-acceptance/tests/examples_region.rs` (new)
  - Key: ALG-REGION-EXAMPLES-01
  - Covers: AC-045
  - Needs: ALG-REGION-RETURN-01
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test examples_region`; every figure, every refusal and every waiting time of the example, on made-up data
  - Break: round a difference away

## Dependencies & Execution Order

- T001, T002 and T005 need nothing in this feature.
- T003 follows T002. T004 follows T001. T006 closes the feature.
- The rule tasks come last and need T001.
- The stories added by the full reading of the blueprint come after the tasks they name in *Needs*.

## Parallel Example

```text
At the start:  T001, T002, T005 (separate crates)
Later:         T003 beside T004
```

## Implementation Strategy

**First useful result**: T002 with T003, which make a cut-off region safe.
**Then** T001, T005 and T004, then T006.
