# Tasks: Financial Operating System

**Input**: Design documents from `specs/025-financial-operating-system/`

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

## Phase 3: User Story 1 - Work in one place (Priority: P1) 🎯 MVP

**Goal**: one workspace that survives.

**Independent Test**: open four windows, restart and continue.

- [ ] T001 [US1] Hold windows, link groups, the context and the brake in `frontend/portal/src/shell/` (new) and keep the shell when an application fails
  - Key: ALG-SHELL-FRAME-01
  - Covers: AC-001, AC-002, AC-003, AC-004, AC-020, AC-023
  - Fields: data-model.md `Workspace.windows`, `Workspace.links`, `Workspace.context`
  - Needs: none
  - Risk: Standard
  - Proof: `npx playwright test tests/shell.spec.ts`; restart, a failing application, a locked window, four widths, keyboard only; the label in a detached window, a window without one; two screens, three themes, a browser without window placement
  - Break: pass the selection as text
- [ ] T002 [US1] Store workspaces by version and decide rights for each person and view in `backend/crates/apps/qip-api/src/workspaces.rs` (new)
  - Key: ALG-SHELL-SAVE-01
  - Covers: AC-001, AC-005, AC-022
  - Fields: data-model.md `Workspace.version`, `Workspace.owner`, `Application.rights`
  - Needs: T001, ALG-AUTH-POLICY-01
  - Risk: High
  - Proof: `cargo test -p qip-api`; a shared workspace with fewer rights, two devices, a right taken away; every role against every row
  - Break: trust the rights stored in the workspace

## Phase 4: User Story 2 - Find and do anything (Priority: P1)

**Goal**: everything is one search away.

**Independent Test**: reach twenty objects by keyboard only.

- [ ] T003 [US2] Give nineteen kinds of object one address, preview and menu, search them first and turn protected commands into drafts, in `backend/crates/apps/qip-api/src/objects.rs` (new) and `frontend/portal/src/components/chrome/CommandPalette.tsx`
  - Key: ALG-SHELL-OBJECTS-01
  - Covers: AC-006, AC-007, AC-008
  - Fields: data-model.md `Object address.kind`
  - Needs: T001, ALG-COMMAND-SEARCH-01
  - Risk: Standard
  - Proof: `npx playwright test tests/objects.spec.ts`; twenty objects by keyboard, a protected command, a record without rights
  - Break: rank by text match alone

## Phase 5: User Story 3 - Move every page into an application (Priority: P1)

**Goal**: no page is lost and no figure is bare.

**Independent Test**: compare the list of old pages with the new ones.

- [ ] T004 [US3] Make a figure without unit, time, source and environment impossible to draw, and draw eight states, in `frontend/packages/ui/`
  - Key: ALG-SHELL-FIGURE-01
  - Covers: AC-011, AC-012
  - Fields: data-model.md `Figure.as_of`, `Figure.source`, `Figure.environment`
  - Needs: none
  - Risk: High
  - Proof: `npm test` of the package and `npx playwright test tests/states.spec.ts`; each companion missing, each state, contrast in both themes
  - Break: make the environment optional
- [ ] T005 [US3] Move the pages of Home, Money, Invest and Control into applications and lead old addresses to them, in `frontend/portal/src/apps/` (new)
  - Key: ALG-SHELL-MONEY-01
  - Covers: AC-009, AC-010, AC-021
  - Fields: data-model.md `Page end.decision`, `Page end.new`, `Application.views`
  - Needs: T003, T004, ALG-LEDGER-STATEMENT-01
  - Risk: Standard
  - Proof: `npx playwright test tests/page-ends.spec.ts`; each page in the list, each old address; no order control exists; a scan of every control and route for an order
  - Break: delete an old page before its view exists
- [ ] T006 [US3] Move the pages of Trade, Discover, Companies, Intelligence, Knowledge and Technology, and build the views whose records exist, in `frontend/portal/src/apps/`
  - Key: ALG-SHELL-SUITES-01
  - Covers: AC-009, AC-010, AC-011
  - Fields: data-model.md `Application.opens`
  - Needs: T005
  - Risk: Standard
  - Proof: `npx playwright test tests/page-ends.spec.ts`; views without records show why they are empty
  - Break: show sample data in an empty view

## Phase 6: User Story 4 - Ask about what is on screen (Priority: P2)

**Goal**: answers stand on records.

**Independent Test**: ask the eleven example questions.

- [ ] T007 [US4] Show the assistant beside any selection with linked numbers and built views in `frontend/portal/src/shell/assistant/` (new)
  - Key: ALG-SHELL-PANEL-01
  - Covers: AC-013, AC-014, AC-015, AC-016
  - Needs: T003, T004, ALG-COMMAND-ASK-01
  - Risk: High
  - Proof: `npx playwright test tests/assistant.spec.ts`; the eleven questions, a planted instruction in a document, a request to approve by text and voice
  - Break: show a number without its link

## Phase 7: User Story 5 - See the whole enterprise (Priority: P2)

**Goal**: the whole can be seen and followed to proof.

**Independent Test**: follow one point on the map to its evidence.

- [ ] T008 [US5] Draw world, intelligence, opportunity, capital and agent views from the same records, with words and tables, in `frontend/portal/src/apps/pictures/` (new)
  - Key: ALG-SHELL-PICTURES-01
  - Covers: AC-017, AC-018, AC-019
  - Needs: T006, ALG-REGION-BRAINS-01
  - Risk: Standard
  - Proof: `npx playwright test tests/pictures.spec.ts`; a path from region to evidence, data that stops, no motion, a screen reader
  - Break: animate while data is stored

## Phase 8: Polish & Cross-Cutting Concerns

None. Each task documents its own behavior.

## Dependencies & Execution Order

- T001 and T004 start alone. T002 and T003 need T001. T005 needs T003 and T004, then T006, then T008. T007 needs T003 and T004.

## Parallel Example

```text
At the start:  T001, T004
Later:         T002 beside T003; T007 beside T006
```

## Implementation Strategy

**First useful result**: T001, T003, T004 and T005: a working place for money and decisions.
**Then** T002, T006, T007 and T008.
