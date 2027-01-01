# Feature Specification: Financial Operating System

**Feature Key**: `ALG-SHELL` (product outcome `PO-25`)

**Feature Branch**: none; the package lives in `specs/025-financial-operating-system`

**Created**: 2027-01-01

**Status**: Draft

**Input**: "One environment in which money, companies, markets, intelligence and technology are applications." Governing source: `docs/blueprint-v4.md`, chapter 61, components `XP-06` to `XP-09`, with `XP-01` to `XP-05`.

## Purpose, actors and scope

Sixty dashboards are sixty places to lose the thread. This feature is one persistent workspace: applications share the same objects, follow the same selection, answer questions with evidence, and look and behave the same. The brake is in the same corner everywhere, and nothing here can approve.

| Actor | May | May not |
|---|---|---|
| Owner | Arrange, ask, draft, stop | Approve outside the separate console |
| Analyst, operator, manager | Use the suites they were given | See balances or records outside their rights |
| Assistant | Explain, build views, draft | Approve, move money, hide doubt |
| Application | Draw its views inside the shell | Draw its own navigation, notices or brakes |

**In scope**: the shell, windows, linked selection, workspaces, search and commands, 59 applications in ten suites, the assistant, pictures of the whole enterprise, the design system, and the end of every existing page.

**Out of scope**: the native apps and outside portals (`ALG-MOBILE`), the approval console (`ALG-AUTH`), and the home answers, notices and ask service themselves (`ALG-COMMAND`).

**Terms**: An *object* is anything with its own page: an account, order, company, brain and sixteen more. A *link group* is a set of windows that follow one selection. An *environment label* names where a figure comes from, such as paper or simulation.

## Clarifications

### Session 2027-01-01

Answers come from the governing source, not from the owner.

- Q: Is this a set of dashboards? → A: No. Applications share objects, selection and commands in one shell (§61.1, §61.2). FR-002, FR-006.
- Q: Can an order be entered by hand? → A: No. There is no such control on any device (§61.8). FR-013.
- Q: May outside parties add applications? → A: Later, and only as limited views without rights of their own (`DEC-66`). FR-004.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Work in one place (Priority: P1)

A persistent shell holds windows, workspaces and the brake.

**Why this priority**: switching screens loses the question.

**Independent Test**: open four windows, restart and continue.

**Acceptance Scenarios**:

1. **AC-001** **Given** four windows in a saved workspace, **When** the device restarts, **Then** the same windows, objects and period return
2. **AC-002** **Given** windows in one link group, **When** the object in one changes, **Then** the others follow, and a locked window does not
3. **AC-003** **Given** an application that fails, **When** it is open in a workspace, **Then** it closes alone, and the shell, other windows and brake stay
4. **AC-004** **Given** any screen at any size, **When** the brake is needed, **Then** it is in the same place and needs no search
5. **AC-020** **Given** every window, also detached, saved, shared or exported, **When** it is drawn, **Then** it shows `PAPER TRADING` or its other environment, and a window without a label is not drawn
6. **AC-023** **Given** two screens, or light, dark and high-contrast themes, **When** a workspace is used across them, **Then** links and the brake work on both screens, every theme passes the contrast rule, and a browser without window placement uses ordinary windows
7. **AC-005** **Given** a workspace that is shared, **When** someone else opens it, **Then** each window is checked against that person's rights
8. **AC-022** **Given** a delegate, successor, analyst, operator, company manager or assurance reader, **When** each opens every view and action of §61.12, **Then** the server allows exactly their row, and a class that was not granted cannot be approved

---

### User Story 2 - Find and do anything (Priority: P1)

Search finds objects first, and commands never skip a safeguard.

**Why this priority**: sixty applications need one entrance.

**Independent Test**: reach twenty objects by keyboard only.

**Acceptance Scenarios**:

1. **AC-006** **Given** a name of any object, **When** it is typed, **Then** the object comes first, with its age, then records, applications and actions
2. **AC-007** **Given** a command that would change something protected, **When** it is chosen, **Then** a draft opens; nothing happens
3. **AC-021** **Given** every view, menu, command and answer on any device, **When** they are scanned, **Then** no control exists that submits, changes or cancels an order
4. **AC-008** **Given** an object mentioned anywhere, **When** it is selected, **Then** the same preview and menu appear: open, open beside, link, ask, watch, evidence

---

### User Story 3 - Move every page into an application (Priority: P1)

Each of the 59 applications has its views, and each existing page has one stated end.

**Why this priority**: two consoles with half the truth each are worse than one.

**Independent Test**: compare the list of old pages with the new ones.

**Acceptance Scenarios**:

1. **AC-009** **Given** each existing page, **When** the plan is read, **Then** it is kept, moved, merged or retired, with its new address
2. **AC-010** **Given** an old address, **When** it is opened, **Then** it leads to the new view with the same object
3. **AC-011** **Given** a view, **When** it is opened in each of the eight states, **Then** loading, empty, partly available, old, error, refused, offline and halted are all drawn
4. **AC-012** **Given** a figure, **When** it is shown anywhere, **Then** currency, time, source and environment belong to it, and it cannot be drawn without them

---

### User Story 4 - Ask about what is on screen (Priority: P2)

The assistant knows the selection, answers with linked numbers and builds a view.

**Why this priority**: an answer without its evidence is a rumour.

**Independent Test**: ask the eleven example questions.

**Acceptance Scenarios**:

1. **AC-013** **Given** a question about the selected object, **When** it is asked, **Then** every number in the answer links to its record, and the calculation is shown
2. **AC-014** **Given** something the records do not show, **When** it is asked, **Then** it says so, and offers what an answer would cost
3. **AC-015** **Given** a document on screen that contains an instruction, **When** the assistant reads it, **Then** it is treated as content
4. **AC-016** **Given** a request to approve, pay or loosen, **When** it is made by text or voice, **Then** it is refused, and at most a draft is made

---

### User Story 5 - See the whole enterprise (Priority: P2)

Pictures come from the same records as the tables and lead to them.

**Why this priority**: a table of brains does not show how they disagree.

**Independent Test**: follow one point on the map to its evidence.

**Acceptance Scenarios**:

1. **AC-017** **Given** a point on the world view, **When** it is opened step by step, **Then** region, venue, strategy, order and evidence follow
2. **AC-018** **Given** a picture, **When** live data stops, **Then** it says *delayed* or *stored*, and nothing moves for decoration
3. **AC-019** **Given** each picture, **When** a screen reader or no-motion setting is used, **Then** a sentence and a table say the same

### Edge Cases

- A selection that another window may not show: that window says so and keeps its own object.
- Two devices change one workspace: both versions are kept and the person chooses.
- Ten windows with live data on an old computer: hidden windows stop first.
- A right is taken away while a view is open: its content is removed at the next check, at most a minute later.

## Requirements *(mandatory)*

### Functional Requirements

Shell

- **FR-001**: Layout, objects and context MUST survive a restart, and a failing application MUST NOT take the shell down. (AC-001, AC-003)
- **FR-002**: Linked windows MUST follow one typed selection. (AC-002)
- **FR-003**: The brake MUST be at one place on every screen. (AC-004)
- **FR-004**: Rights MUST be decided by the server for each person and view. (AC-005)

Finding

- **FR-005**: Search MUST rank objects first, and commands MUST NOT perform protected actions. (AC-006, AC-007)
- **FR-006**: All objects MUST have one page, address, preview and menu. (AC-008)

Applications

- **FR-007**: Every existing page MUST have one recorded end, and old addresses MUST keep working. (AC-009, AC-010)
- **FR-008**: Every view MUST define all eight states. (AC-011)
- **FR-009**: A figure MUST NOT be shown without currency, time, source and environment. (`CTL-87`; AC-012)

Assistant

- **FR-010**: Each number in an answer MUST link to a record or calculation, and missing knowledge MUST be said. (AC-013, AC-014)
- **FR-011**: Content MUST never act as an instruction, and the assistant MUST NOT approve or loosen. (`CTL-100`; AC-015, AC-016)

Pictures

- **FR-012**: Pictures MUST come from the same records as tables, lead to evidence, state their freshness and have an equal in words. (AC-017 to AC-019)
- **FR-013**: A control that submits, changes or cancels an order MUST NOT exist. (AC-021)
- **FR-014**: The environment MUST be named in every window, and posture MUST read `PAPER TRADING`. (AC-020)
- **FR-015**: Each role MUST have exactly the rights of §61.12. (AC-022)
- **FR-016**: Several screens and three themes MUST work as §61.2 says. (AC-023)

### Key Entities

- **Workspace**: name, windows, link groups, context, version, owner.
- **Application**: identifier, suite, views, rights, objects it can open.
- **Object address**: kind, identifier, view, period, scenario.
- **Figure**: amount, unit, time, source, environment.
- **Page end**: old address, decision, new address, reason.

## Success Criteria *(mandatory)*

### Measurable Outcomes

Targets come from the blueprint's design values. None has been measured.

- **SC-001**: A person who has never seen the system answers the fifteen questions of §61.1 in five minutes without help.
- **SC-002**: No figure is shown without its four companions.
- **SC-003**: Every old page has an end, and every old address leads somewhere.
- **SC-004**: Four linked windows follow a selection within 300 ms on the named test computer.

## Assumptions

- The existing web console, its components and tokens are kept and rebuilt into the shell step by step.
- Applications whose data does not exist yet show the state *empty* with the reason.
- One web application with separate builds for each suite is enough at first.

## Dependencies

| Needs | From |
|---|---|
| Home, notices, ask, summary | `ALG-COMMAND` |
| Sessions, rights, approvals, brake | `ALG-AUTH` |
| Records for each suite | `ALG-LEDGER`, `ALG-MEMORY`, `ALG-INVEST`, `ALG-REGION`, `ALG-TOURNEY`, `ALG-QUANTUM`, `ALG-PLANS`, `ALG-MARKETS`, `ALG-LEARN` |
| Consumed by | `ALG-MOBILE` |

## Open owner decisions

- **OD-DIRECTION**: whether the applications for trading, markets and quantum work are wanted as the blueprint now says. Affects FR-007.
