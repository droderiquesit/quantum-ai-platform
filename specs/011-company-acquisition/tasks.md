# Tasks: Company Acquisition

**Input**: Design documents from `specs/011-company-acquisition/`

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

## Phase 3: User Story 1 - Never pay more than the evidence allows (Priority: P1) 🎯 MVP

**Goal**: the price rests on documents.

**Independent Test**: rebuild the published deal from its documents and terms.

- [ ] T001 [US1] Build the earnings bridge with evidence for each line, several methods side by side, and the ceiling for every limit by two calculations in `backend/crates/services/qip-private-markets/src/ceiling.rs` (new), from `backend/crates/services/qip-private-markets/src/valuation.rs`
  - Key: ALG-ACQUIRE-EARNINGS-01
  - Covers: AC-001 to AC-005, AC-007, AC-036
  - Fields: data-model.md `Earnings line.accepted`, `Earnings line.document`, `Valuation.binding_limit`, `Valuation.second_result`, `Valuation.evidence_version`
  - Needs: ALG-INQUIRY-CALC-01
  - Risk: High
  - Proof: `cargo test -p qip-private-markets`; the published bridge and three ceilings to the dollar, each evidence item removed in turn, a planted error in one calculation; existing fixtures pass unchanged; a software company with weak contracts
  - Break: accept an add-back without a document

## Phase 4: User Story 2 - Find structures that survive (Priority: P1)

**Goal**: the company survives bad years.

**Independent Test**: run the published stresses, and a price no structure can carry.

- [ ] T002 [US2] Build sources and uses, schedules, coverage by case, guarantees, refinancing gaps and the search for a workable structure in `backend/crates/services/qip-private-markets/src/structure.rs` (new), and show them with `backend/crates/apps/qip-cli/src/deal.rs`
  - Key: ALG-ACQUIRE-STRUCTURE-01
  - Covers: AC-008, AC-009, AC-011, AC-012, AC-013, AC-043
  - Fields: data-model.md `Structure.sources`, `Structure.guarantees`, `Structure.coverage`, `Structure.balloon`
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-private-markets -p qip-cli`; the published structures, 10,000 random ones balanced to the cent, a guarantee hidden in a note, the asking price, a balloon; an outdated rule
  - Break: print a guarantee only when it is above zero cash
- [ ] T003 [US2] Run the published stresses and the simulation with chances of breach by covenant level in `backend/crates/services/qip-private-markets/src/stress.rs` (new)
  - Key: ALG-ACQUIRE-STRESS-01
  - Covers: AC-010, AC-034, AC-042
  - Needs: T002, ALG-LAB-SIMULATE-01
  - Risk: Standard
  - Proof: `cargo test -p qip-private-markets stress`; each published stress, the simulation within its stated error, the same start gives the same result; a wage rise that removes the margin; a guarantee without consent
  - Break: lower the loss when a customer leaves

## Phase 5: User Story 3 - Search every day within the mandate (Priority: P1)

**Goal**: only fitting companies reach the owner.

**Independent Test**: feed a month of synthetic listings with duplicates.

- [ ] T004 [P] [US3] Keep the mandate, stages with their evidence, merged listings and reasons in `backend/crates/services/qip-deals/` (new)
  - Key: ALG-ACQUIRE-DEAL-01
  - Covers: AC-014 to AC-019, AC-035, AC-037, AC-038, AC-039, AC-047
  - Fields: data-model.md `Deal.stage`, `Deal.evidence_for_stage`, `Deal.reason`
  - Needs: ALG-EVIDENCE-REGISTER-01
  - Risk: Standard
  - Proof: `cargo test -p qip-deals`; a month of synthetic listings, one company from three brokers, a listing outside the mandate, no mandate, a forbidden source, a stage without evidence; a search without an end date; three listings of one company; a busy source without good candidates; 30 synthetic past companies; a trade nobody here has worked in
  - Break: advance a deal without evidence

## Phase 6: User Story 4 - Turn documents into findings (Priority: P1)

**Goal**: facts can be opened, and deals stay sealed.

**Independent Test**: load a synthetic room with planted contradictions.

- [ ] T005 [US4] Keep each deal's documents and findings sealed, quarantined, cited, compared and destroyed on request in `backend/crates/services/qip-deals/src/room.rs` (new)
  - Key: ALG-ACQUIRE-ROOM-01
  - Covers: AC-020 to AC-026, AC-040, AC-041
  - Fields: data-model.md `Document and finding.page`, `Document and finding.deal_id`, `Document and finding.adviser`
  - Needs: T004, ALG-EVIDENCE-CHECKS-01, ALG-EVIDENCE-DELETE-01
  - Risk: High
  - Proof: `cargo test -p qip-deals room`; planted contradictions, a missing document, a hostile file, a read from another deal, destruction with its certificate; one planted case of each; a company that waited
  - Break: answer a read that names another deal

## Phase 7: User Story 5 - Know who we are dealing with (Priority: P2)

**Goal**: no hidden party, no surprise contact.

**Independent Test**: screen synthetic parties with planted matches.

- [ ] T006 [US5] Keep parties with sourced facts, screening with dated lists, fit and contact history in `backend/crates/services/qip-deals/src/parties.rs` (new)
  - Key: ALG-ACQUIRE-PARTIES-01
  - Covers: AC-027 to AC-030
  - Fields: data-model.md `Counterparty.facts`, `Counterparty.match`, `Counterparty.contact_history`, `Counterparty.screened_at`
  - Needs: T004
  - Risk: High
  - Proof: `cargo test -p qip-deals parties`; exact, similar and false names, an old list, a second contact, a trait that has no place
  - Break: treat an old list as clear

## Phase 8: User Story 6 - Prepare the owner to negotiate (Priority: P3)

**Goal**: the limit is clear under pressure.

**Independent Test**: change a term in a live synthetic deal.

- [ ] T007 [US6] Keep the owner's brief current, refuse offers above the ceiling through authority, and add the full journey in `backend/crates/services/qip-deals/src/brief.rs` (new) and `backend/crates/tests/qip-acceptance/tests/acquisition_journeys.rs` (new)
  - Key: ALG-ACQUIRE-BRIEF-01
  - Covers: AC-006, AC-031, AC-032, AC-033, AC-044, AC-045, AC-046
  - Fields: data-model.md `Deal.walk_away`, `Deal.ceiling_ref`
  - Needs: T002, T005, T006, ALG-AUTH-LIMITS-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test acquisition_journeys`; a changed term, each walk-away condition, an offer one dollar above, new evidence after an offer, the ceiling searched for in every draft; a missing letter; three offers of equal present value; a license that does not transfer
  - Break: compare an offer with an old evidence version

## Phase 9: Polish & Cross-Cutting Concerns

None. Each task documents its own behavior.

## Phase 10: User Story 7 - Keep the working rules of earlier designs (Priority: P2)

**Goal**: no useful old rule is lost.

**Independent Test**: one made-up case for each rule.

- [ ] T008 [US7] Enforce 9 working rules, each with its own made-up case, in `backend/crates/services/qip-private-markets/src/working_rules_1.rs` (new)
  - Key: ALG-ACQUIRE-KEPT-01
  - Covers: AC-048
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-private-markets working_rules_1`; rules `RR-C01`, `RR-C02`, `RR-C03`, `RR-C04`, `RR-C05`, `RR-C06`, `RR-C07`, `RR-C08`, `RR-C09`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked
- [ ] T009 [US7] Enforce 8 working rules, each with its own made-up case, in `backend/crates/services/qip-private-markets/src/working_rules_2.rs` (new)
  - Key: ALG-ACQUIRE-KEPT-02
  - Covers: AC-049, AC-050
  - Needs: T008
  - Risk: High
  - Proof: `cargo test -p qip-private-markets working_rules_2`; rules `RR-C10`, `RR-C11`, `RR-C12`, `RR-C13`, `RR-C14`, `RR-C15`, `RR-C16`, `RR-C17`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked

## Dependencies & Execution Order

- T001 and T004 do not depend on each other. T002 needs T001, and T003 needs T002.
- T005 and T006 need T004.
- T007 joins everything.
- The rule tasks come last and need T001.

## Parallel Example

```text
At the start:   T001 beside T004 (separate crates)
Later:          T002 beside T006 or T005
```

## Implementation Strategy

**First useful result**: T001 and T002. The owner can check any deal by hand with the existing command.
**Then** T004, T005 and T006, then T003 and T007.
