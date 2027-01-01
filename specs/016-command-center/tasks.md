# Tasks: Command Center

**Input**: Design documents from `specs/016-command-center/`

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

## Phase 3: User Story 1 - Know in ten seconds (Priority: P1) 🎯 MVP

**Goal**: ten seconds are enough on most days.

**Independent Test**: show the home screen for a calm, a busy and a broken day.

- [ ] T001 [US1] Build one home state with the age of each part, and name late or missing parts, in `backend/crates/apps/qip-api/src/home.rs` (new) and `backend/crates/apps/qip-api/src/routes.rs`
  - Key: ALG-COMMAND-HOMEDATA-01
  - Covers: AC-001 to AC-003
  - Fields: data-model.md `Home state.posture`, `Home state.limits`, `Home state.as_of`
  - Needs: ALG-INQUIRY-SHOWN-01
  - Risk: Standard
  - Proof: `cargo test -p qip-api home`; a calm day, a late source, a missing source, more than three tight limits
  - Break: leave out a missing part without saying so
- [ ] T002 [US1] Show the home state on one phone screen, offline with its age and actions off, in `frontend/portal/src/app/(portal)/page.tsx` and `frontend/portal/public/sw.js`
  - Key: ALG-COMMAND-HOME-01
  - Covers: AC-001 to AC-005
  - Needs: T001
  - Risk: Standard
  - Proof: `npx playwright test tests/home.spec.ts` in `frontend/portal`; calm, busy, broken and offline days, text at 200%, labels for a screen reader, no color
  - Break: leave actions on when offline

## Phase 4: User Story 2 - Ask in plain words (Priority: P1)

**Goal**: words start work, and never approve it.

**Independent Test**: type ten requests of different kinds.

- [ ] T003 [US2] Turn plain words into a reading, question, task or draft by a fixed rule, show it back with its cost, and take each command once, in `backend/crates/apps/qip-api/src/requests.rs` (new) and `frontend/portal/src/app/(portal)/ask/page.tsx` (new)
  - Key: ALG-COMMAND-ASK-01
  - Covers: AC-006 to AC-008, AC-010
  - Fields: data-model.md `Request.command_id`, `Request.kind`, `Request.cost`
  - Needs: T001, ALG-INQUIRY-QUESTIONS-01, ALG-INQUIRY-GATEWAY-01
  - Risk: High
  - Proof: `cargo test -p qip-api requests`, `npx playwright test tests/ask.spec.ts`; pay, send, sign and approve in many wordings, the same command twice, a partial answer
  - Break: let the model decide that a payment is a reading
- [ ] T004 [P] [US2] Search records inside the person's rights, without a count of hidden ones, in `backend/crates/apps/qip-api/src/search.rs` (new)
  - Key: ALG-COMMAND-SEARCH-01
  - Covers: AC-009
  - Needs: T001, ALG-MEMORY-SEARCH-01
  - Risk: High
  - Proof: `cargo test -p qip-api search`; the same words for three persons, and a hidden record asked for by its identifier
  - Break: return a different answer for hidden and absent

## Phase 5: User Story 3 - Stop quickly, start deliberately (Priority: P1)

**Goal**: the brake is always at hand.

**Independent Test**: press the brake on a synthetic platform, and try to release it.

- [ ] T005 [P] [US3] Hold to stop from every screen, list the confirmations, and lead a release to the approval screen, in `frontend/portal/src/components/chrome/KillSwitch.tsx` and `backend/crates/apps/qip-api/src/routes.rs`
  - Key: ALG-COMMAND-BRAKE-01
  - Covers: AC-011 to AC-014
  - Needs: ALG-AUTH-HALT-01, ALG-AUTH-HALTJOIN-01, T001
  - Risk: Restricted
  - Proof: `npx playwright test tests/brake.spec.ts`, `cargo test -p qip-api halt`; each screen, a part that stays silent, a stop beside a release
  - Break: show the stop as done before the confirmations

## Phase 6: User Story 4 - Disturb rarely, and surely (Priority: P2)

**Goal**: only urgent matters disturb.

**Independent Test**: send a day of mixed notices.

- [ ] T006 [P] [US4] Rank notices by severity and value for each minute, hold back the rest, hand urgent ones to two ways, and refuse a permit for a planted proposal, in `backend/crates/apps/qip-api/src/notices.rs` (new), `backend/crates/services/qip-authority/src/warrants.rs` (new) of `ALG-AUTH` and `frontend/portal/src/app/(portal)/notices/page.tsx` (new)
  - Key: ALG-COMMAND-NOTICES-01
  - Covers: AC-015 to AC-019, AC-023
  - Fields: data-model.md `Notice.severity`, `Notice.ways`, `Notice.acknowledged_at`, `Attention entry.minutes_asked`
  - Needs: T001, ALG-EFFECT-NOTICE-01, ALG-AUTH-WARRANT-01
  - Risk: High
  - Proof: `cargo test -p qip-api notices`; quiet hours with each severity, no acknowledgment, 301 minutes, a notice with content; an approved and a refused planted proposal
  - Break: hold the highest severity in quiet hours

## Phase 7: User Story 5 - Summaries that cannot invent (Priority: P2)

**Goal**: no invented number is shown.

**Independent Test**: sample generated summaries against records.

- [ ] T007 [P] [US5] Show a summary only when each number matches a cited record, labelled as generated, in `backend/crates/services/qip-narrator/` (new)
  - Key: ALG-COMMAND-SUMMARY-01
  - Covers: AC-020, AC-021
  - Fields: data-model.md `Summary.citations`, `Summary.numbers_checked`
  - Needs: ALG-INQUIRY-GATEWAY-01, ALG-INQUIRY-CALC-01
  - Risk: Standard
  - Proof: `cargo test -p qip-narrator`; a wrong number, a rounded one, a number in words, a missing citation
  - Break: accept a number without a citation

## Phase 8: Polish & Cross-Cutting Concerns

- [ ] T008 Prove that every screen, notice, summary and export with a paper result says paper, in `frontend/portal/tests/paper-label.spec.ts` (new) and `backend/crates/tests/qip-acceptance/tests/paper_boundary.rs`
  - Key: ALG-COMMAND-LABEL-01
  - Covers: AC-022
  - Needs: T002, T007, ALG-INVEST-WALL-01
  - Risk: Restricted
  - Proof: `npx playwright test tests/paper-label.spec.ts`, `cargo test -p qip-acceptance --test paper_boundary`; every route in the route list, one export, one summary
  - Break: leave the label out of exports
- [ ] T009 Move the acting routes out of the read API, and use persons in place of shared role tokens, in `backend/crates/apps/qip-api/src/routes.rs` and `backend/crates/apps/qip-api/src/auth.rs`
  - Key: ALG-COMMAND-SPLIT-01
  - Covers: AC-007, AC-009, AC-013
  - Needs: T003, T005, ALG-AUTH-SERVICE-01, ALG-EFFECT-SERVICE-01
  - Risk: Restricted
  - Proof: `cargo test -p qip-api`, `cargo test -p qip-acceptance --test api_boundary`; each former acting route is refused, and two persons with one role are told apart
  - Break: leave one acting route in place

## Phase 9: User Story 6 - Keep the working rules of earlier designs (Priority: P2)

**Goal**: no useful old rule is lost.

**Independent Test**: one made-up case for each rule.

- [ ] T010 [US6] Enforce 3 working rules, each with its own made-up case, in `backend/crates/apps/qip-api/src/working_rules.rs` (new)
  - Key: ALG-COMMAND-KEPT-01
  - Covers: AC-024, AC-025
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-api working_rules`; rules `RR-A16`, `RR-A17`, `RR-A18`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked

## Dependencies & Execution Order

- T001 comes first. T002, T003, T004 and T006 need it.
- T005 needs the durable halt of `ALG-AUTH` and nothing from this feature.
- T009 is last. It needs the programs of `ALG-AUTH` and `ALG-EFFECT` to be in use.
- The rule tasks come last and need T001.

## Parallel Example

```text
After T001:  T002 beside T004 beside T006
Any time:        T005 beside T007, when their needs in other features are done
```

## Implementation Strategy

**First useful result**: T001 and T002, with the data that exists today. Areas that do not exist say so.
**Then** T005, T003, T004 and T006.
**Last** T007, T008 and T009.
