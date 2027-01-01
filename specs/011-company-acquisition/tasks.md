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

## Phase 11: User Story 8 - Close what a full reading found missing (Priority: P2)

**Goal**: parts of the blueprint that no story above covers.

**Independent Test**: the made-up case named in each condition.

- [ ] T010 [US8] Lower the price ceiling for the winner's curse, in `backend/crates/services/qip-private-markets/src/winners_curse.rs` (new)
  - Key: ALG-ACQUIRE-CURSE-01
  - Covers: AC-051 to AC-053
  - Needs: ALG-ACQUIRE-EARNINGS-01
  - Risk: High
  - Proof: `cargo test -p qip-private-markets winners_curse`; each condition with its made-up case, once kept and once broken
  - Break: assume one bidder when the number is unknown
- [ ] T011 [US8] Price the terms of a deal as money: peg, holdback, indemnity, earn-out and rollover, in `backend/crates/services/qip-private-markets/src/deal_terms.rs` (new)
  - Key: ALG-ACQUIRE-TERMS-01
  - Covers: AC-054 to AC-057
  - Needs: ALG-ACQUIRE-STRUCTURE-01
  - Risk: High
  - Proof: `cargo test -p qip-private-markets deal_terms`; each condition with its made-up case, once kept and once broken
  - Break: leave the earn-out out of the price
- [ ] T012 [US8] Test eight seller claims against outside records and escalate open findings, in `backend/crates/services/qip-private-markets/src/seller_claims.rs` (new)
  - Key: ALG-ACQUIRE-CLAIMS-01
  - Covers: AC-058 to AC-061
  - Needs: ALG-ACQUIRE-ROOM-01
  - Risk: High
  - Proof: `cargo test -p qip-private-markets seller_claims`; each condition with its made-up case, once kept and once broken
  - Break: close a finding with a remark
- [ ] T013 [US8] Check brokers, finders and premerger duties before a deal moves, in `backend/crates/services/qip-private-markets/src/brokers.rs` (new)
  - Key: ALG-ACQUIRE-BROKERS-01
  - Covers: AC-062 to AC-064
  - Needs: ALG-ACQUIRE-PARTIES-01
  - Risk: High
  - Proof: `cargo test -p qip-private-markets brokers`; each condition with its made-up case, once kept and once broken
  - Break: take an old check as current
- [ ] T014 [US8] Score lender and investor fit against what they really did, in `backend/crates/services/qip-private-markets/src/lender_fit.rs` (new)
  - Key: ALG-ACQUIRE-FIT-01
  - Covers: AC-065 to AC-067
  - Needs: ALG-ACQUIRE-PARTIES-01
  - Risk: Standard
  - Proof: `cargo test -p qip-private-markets lender_fit`; each condition with its made-up case, once kept and once broken
  - Break: count interest as promised money
- [ ] T015 [US8] Measure the whole deal funnel and propose a pause when it yields no offer, in `backend/crates/services/qip-private-markets/src/deal_funnel.rs` (new)
  - Key: ALG-ACQUIRE-DEALFUNNEL-01
  - Covers: AC-068 to AC-070
  - Needs: ALG-ACQUIRE-DEAL-01
  - Risk: Standard
  - Proof: `cargo test -p qip-private-markets deal_funnel`; each condition with its made-up case, once kept and once broken
  - Break: count only the companies we made offers for

## Phase 12: User Story 9 - Bring its brains to life (Priority: P2)

**Goal**: each brain answers from its own inputs, keeps its own memory, is judged from outside and fails as written.

**Independent Test**: made-up inputs, a planted case and a switched-off brain.

- [ ] T016 [US9] Build the Business Acquisition brain, whose purpose is written as "Find, value and finance companies to buy", with the inputs "Sellers, filings, deal rooms", the outputs "Queue, maximum price, diligence plan" and a memory of its own: "Deals won, lost, avoided", in `backend/crates/services/qip-mesh/src/brains/business_acquisition.rs` (new)
  - Key: ALG-ACQUIRE-BRAIN-25
  - Covers: AC-071 to AC-074
  - Needs: ALG-REGION-BRAINS-01, ALG-ACQUIRE-EARNINGS-01
  - Risk: High
  - Proof: `cargo test -p qip-mesh brains::business_acquisition`; the planted case, an input removed, the brain switched off, a case from its memory found again; measure: price against later cash flows; fastest path `EP-4`; first methods to try: Twelve valuation methods, credit models
  - Break: rank both copies
- [ ] T017 [US9] Build the Private Equity brain, whose purpose is written as "Judge funds, co-investments and portfolio construction across owned companies", with the inputs "Fund reports, cash flows, holdings", the outputs "Commitment proposals, exit timing" and a memory of its own: "Fund cash-flow history", in `backend/crates/services/qip-mesh/src/brains/private_equity.rs` (new)
  - Key: ALG-ACQUIRE-BRAIN-27
  - Covers: AC-074 to AC-077
  - Needs: ALG-REGION-BRAINS-01, ALG-INVEST-FUNDS-01
  - Risk: Standard
  - Proof: `cargo test -p qip-mesh brains::private_equity`; the planted case, an input removed, the brain switched off, a case from its memory found again; measure: realized multiples against public equivalents; fastest path `EP-4`; first methods to try: Cash-flow pacing, public-market equivalents
  - Break: rank funds by the return alone

## Phase 13: User Story 10 - Prove this feature against the blueprint's own lists (Priority: P2)

**Goal**: failures are survived, forms and records keep their rules, and worked examples come out the same.

**Independent Test**: each entry of the lists once, with made-up data.

- [ ] T018 [US10] Plant the failures `FM-142` to `FM-149` (financing and funds) one at a time and check signal, first response, warning and recovery, in `backend/crates/tests/qip-acceptance/tests/drills_acquire_01.rs` (new)
  - Key: ALG-ACQUIRE-DRILL-01
  - Covers: AC-078, AC-079
  - Needs: ALG-ACQUIRE-STRESS-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test drills_acquire_01`; each entry of §47.13 once, on a test copy with made-up data; a silent failure
  - Break: let one failure pass without its signal and still report the drill as good
- [ ] T019 [US10] Test the interfaces `IF-31`, `IF-32`, `IF-33`, `IF-34`, `IF-63` and the record kinds `DE-34`, `DE-35`, `DE-36`, `DE-37`, `DE-43` against Appendices B and C, in `backend/crates/tests/qip-acceptance/tests/forms_acquire.rs` (new)
  - Key: ALG-ACQUIRE-FORMS-01
  - Covers: AC-080, AC-081
  - Needs: T003, T007
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test forms_acquire`; each message right, wrong, old and twice; each record kind written, changed and ended
  - Break: let a changed record overwrite the one before it
- [ ] T020 [US10] Run the figures of `WE-12`, `WE-13`, `WE-14`, `WE-15`, `WE-16`, `WE-17`, `WE-18`, `WE-41` through the finished parts, in `backend/crates/tests/qip-acceptance/tests/examples_acquire.rs` (new)
  - Key: ALG-ACQUIRE-EXAMPLES-01
  - Covers: AC-082
  - Needs: ALG-ACQUIRE-BRIEF-01
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test examples_acquire`; every figure, every refusal and every waiting time of the example, on made-up data
  - Break: round a difference away

## Dependencies & Execution Order

- T001 and T004 do not depend on each other. T002 needs T001, and T003 needs T002.
- T005 and T006 need T004.
- T007 joins everything.
- The rule tasks come last and need T001.
- The stories added by the full reading of the blueprint come after the tasks they name in *Needs*.

## Parallel Example

```text
At the start:   T001 beside T004 (separate crates)
Later:          T002 beside T006 or T005
```

## Implementation Strategy

**First useful result**: T001 and T002. The owner can check any deal by hand with the existing command.
**Then** T004, T005 and T006, then T003 and T007.
