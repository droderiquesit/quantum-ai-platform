# Tasks: Phone, Tablet and Outside Portals

**Input**: Design documents from `specs/026-mobile-and-portals/`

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

## Phase 3: User Story 1 - Manage from the phone (Priority: P1) 🎯 MVP

**Goal**: everything can be managed from a phone.

**Independent Test**: complete five journeys on a real phone.

- [ ] T001 [US1] Put contracts, display rules, offline store and waiting actions in one core in `frontend/mobile/core/` (new)
  - Key: ALG-MOBILE-CORE-01
  - Covers: AC-010, AC-011
  - Fields: data-model.md `Waiting action.kind`, `Waiting action.checked_at`
  - Needs: none
  - Risk: Standard
  - Proof: `cargo test` in the core; an old state, an action sent twice, a wrong phone clock
  - Break: store approvals as waiting actions
- [ ] T002 [US1] Give the web page five places, each application in its promised form and open work that follows the person, in `frontend/portal/src/shell/phone/` (new)
  - Key: ALG-MOBILE-PHONE-01
  - Covers: AC-001, AC-002, AC-003, AC-004, AC-021
  - Needs: T001, ALG-SHELL-FRAME-01
  - Risk: Standard
  - Proof: `npx playwright test tests/phone.spec.ts`; all 59 applications in three taps, a refused action with its reason, two sizes; speed on a real older phone; each place and widget without its label
  - Break: hide what a phone may not do

## Phase 4: User Story 2 - Stop from anywhere (Priority: P1)

**Goal**: the brake tells the truth.

**Independent Test**: stop with a weak network.

- [ ] T003 [US2] Try a second route and say *not confirmed* until the stop is, in `frontend/portal/src/components/chrome/KillSwitch.tsx`
  - Key: ALG-MOBILE-STOP-01
  - Covers: AC-005, AC-006
  - Needs: T002, ALG-AUTH-HALTREAD-01, ALG-COMMAND-BRAKE-01
  - Risk: High
  - Proof: `npx playwright test tests/phone.spec.ts`; first route cut, both cut, a locked phone; no way to release
  - Break: show stopped after sending

## Phase 5: User Story 3 - Be told in time (Priority: P1)

**Goal**: notices arrive and keep secrets.

**Independent Test**: send a thousand test notices.

- [ ] T004 [US3] Record arrival for each device, keep private facts off the locked screen and allow only safe buttons, in `backend/crates/apps/qip-api/src/devices.rs` (new)
  - Key: ALG-MOBILE-NOTICES-01
  - Covers: AC-007, AC-008, AC-009
  - Fields: data-model.md `Notice receipt.arrived_at`, `Notice receipt.sent_at`
  - Needs: T006, ALG-COMMAND-NOTICES-01
  - Risk: Standard
  - Proof: `cargo test -p qip-api`; content on a locked phone, an approving button refused; delivery on real phones over 30 days, reported as not run until then
  - Break: count sent as arrived

## Phase 6: User Story 4 - Work without a connection (Priority: P2)

**Goal**: old facts cannot cause new actions.

**Independent Test**: use the app in flight mode for a day.

- [ ] T005 [US4] Show the last state with its time, send waiting actions once and block approvals, in `frontend/portal/public/sw.js`
  - Key: ALG-MOBILE-OFFLINE-01
  - Covers: AC-010, AC-011, AC-012
  - Fields: data-model.md `Waiting action.made_at`, `Waiting action.result`
  - Needs: T001, ALG-COMMAND-HOME-01
  - Risk: High
  - Proof: `npx playwright test tests/phone.spec.ts`; a day without connection, a question whose object has changed, an approval offline
  - Break: send an approval when the connection returns

## Phase 7: User Story 5 - Keep a lost phone harmless (Priority: P1)

**Goal**: a lost phone is only a lost phone.

**Independent Test**: report a phone as lost in the middle of a session.

- [ ] T006 [US5] Register devices by hardware key, end a lost one within a minute and let an unproven one only read, in `backend/crates/apps/qip-api/src/devices.rs` (new)
  - Key: ALG-MOBILE-LOST-01
  - Covers: AC-013, AC-014, AC-019, AC-020
  - Fields: data-model.md `Device.key`, `Device.proof`, `Device.state`
  - Needs: ALG-AUTH-STORE-01, ALG-COMMAND-SPLIT-01
  - Risk: High
  - Proof: `cargo test -p qip-api`; a loss in mid-session, a copied key, an unproven device; a new device with each part missing, a confirmation before the wait ends, a password reset
  - Break: let open sessions run out

## Phase 8: User Story 6 - Give outsiders their own door (Priority: P2)

**Goal**: outsiders see their matter and nothing else.

**Independent Test**: try to reach the core from each portal.

- [ ] T007 [US6] Open rooms for one matter with published copies and an end, in `frontend/rooms/` (new) and `backend/crates/apps/qip-api/src/extracts.rs` (new), and check the public pages
  - Key: ALG-MOBILE-ROOMS-01
  - Covers: AC-015, AC-016, AC-018
  - Fields: data-model.md `Room.matter`, `Room.extracts`, `Room.ends_at`
  - Needs: ALG-PLATFORM-DOOR-01, ALG-COMMAND-SPLIT-01
  - Risk: High
  - Proof: `npx playwright test` in `frontend/rooms`; another matter, an ended room, each address of the core; a planted figure on a public page
  - Break: read the core with a filter
- [ ] T008 [US6] Keep the investor portal closed without a legal answer in `backend/crates/apps/qip-api/src/extracts.rs`
  - Key: ALG-MOBILE-INVESTOR-01
  - Covers: AC-017
  - Fields: data-model.md `Room.audience`
  - Needs: T007, ALG-EXECUTE-LAW-01
  - Risk: High
  - Proof: `cargo test -p qip-api`; no answer, an ended answer, a direct address
  - Break: open it for a test person

## Phase 9: Polish & Cross-Cutting Concerns

- [ ] T009 Build the Android and iOS apps on the core with widgets and hardware keys in `frontend/mobile/android/` (new) and `frontend/mobile/ios/` (new)
  - Key: ALG-MOBILE-NATIVE-01
  - Covers: AC-001, AC-005, AC-009, AC-013
  - Needs: T002, T003, T004, T005, T006, OD-MOBILE
  - Risk: High
  - Proof: Tests of each platform and the same journeys on two real phones; no approval from a notice, widget or watch
  - Break: calculate a figure on the phone

## Dependencies & Execution Order

- T001, then T002 and T005, then T003. T006 before T004.
- T007 before T008. T009 waits for the owner's decision and for everything a phone needs.

## Parallel Example

```text
At the start:  T001, T006, T007
Later:         T002, T005, T004, T008
```

## Implementation Strategy

**First useful result**: T002 and T003 on the web page that exists today.
**Then** T005, T006 and T004, then T007.
**If wanted**: T009.
