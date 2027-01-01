# Feature Specification: Phone, Tablet and Outside Portals

**Feature Key**: `ALG-MOBILE` (product outcome `PO-26`)

**Feature Branch**: none; the package lives in `specs/026-mobile-and-portals`

**Created**: 2027-01-01

**Status**: Draft

**Input**: "The phone is a full place to manage from, and outsiders get their own doors." Governing source: `docs/blueprint-v4.md`, sections 61.8 and 61.9, components `XP-10` and `XP-11`.

## Purpose, actors and scope

The owner works mostly from a phone. This feature gives phone and tablet native applications that can read, ask, decide and stop, and that refuse the few things a phone must not do. It also keeps investors, partners, companies and auditors in separate rooms with nothing behind the walls.

| Actor | May | May not |
|---|---|---|
| Owner | See everything; decline, ask, stop; approve by class in the separate console; confirm there what a desktop has already signed | Loosen a limit or open trading with a phone alone |
| Delegate or successor | Use what was granted, until it ends | Use it after that |
| Partner, adviser, company manager | Use one room for one matter | See other matters or the enterprise's view |
| Investor | Nothing yet; the portal is closed | See strategies or other investors |

**In scope**: the shared core of the apps, five places, notices and widgets, offline use, device keys, hand-over between devices, the public site, and rooms for partners, companies and auditors.

**Out of scope**: the approval console and its rules (`ALG-AUTH`), what is worth a notice (`ALG-COMMAND`), screens for large displays (`ALG-SHELL`), and taking money from investors.

**Terms**: A *device key* is a secret that cannot leave the device. A *room* is a portal limited to one matter with an end date. An *extract* is a published copy of chosen records.

## Clarifications

### Session 2027-01-01

Answers come from the governing source, not from the owner.

- Q: Is the phone only a window and a brake? → A: No longer. It is a full place to manage from, with a short list of things it refuses (§61.1, §61.8). FR-001.
- Q: May a phone approve? → A: In the separate console with the device key, by class; never from a notice, widget or watch (§61.8). FR-006.
- Q: Why not one web page for all? → A: Widgets, reliable notices with actions, hardware keys and background work need the platform (§61.8, `DEC-65`). It is the owner's decision, because it adds languages and cost. FR-001.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Manage from the phone (Priority: P1)

Five places hold everything, and each thing a phone may not do says where it can be done.

**Why this priority**: the owner is away from a desk most of the time.

**Independent Test**: complete five journeys on a real phone.

**Acceptance Scenarios**:

1. **AC-001** **Given** Home, Money, Ask, Work and More, **When** any of 59 applications is looked for, **Then** it is found in at most three taps, in the form its table promises
2. **AC-002** **Given** an action that a phone may not perform, **When** it is opened, **Then** the app says why and where it can be done
3. **AC-003** **Given** a deal open on the phone, **When** the person continues at a desk, **Then** the same object and scenario open within 5 seconds
4. **AC-004** **Given** an older phone with a slow network, **When** Home is opened, **Then** it is usable within 2 seconds from a cold start at the 75th percentile, measured
5. **AC-021** **Given** the home screen, a widget or a notice that shows money or posture, **When** it is drawn, **Then** it carries `PAPER TRADING` or its other environment

---

### User Story 2 - Stop from anywhere (Priority: P1)

The brake is on every screen and never claims more than it knows.

**Why this priority**: the brake matters most when things are bad.

**Independent Test**: stop with a weak network.

**Acceptance Scenarios**:

1. **AC-005** **Given** a hold on the brake, **When** the network is weak, **Then** another route is tried, and the app says *not confirmed* until the stop is confirmed
2. **AC-006** **Given** a locked phone, a watch or a widget, **When** the brake is used, **Then** the phone must be unlocked first, then a watch or widget offers only `H1`, and the unlocked app offers every halt level

---

### User Story 3 - Be told in time (Priority: P1)

Notices arrive, say enough, and reveal nothing on a locked screen.

**Why this priority**: a missed notice is a missed deadline.

**Independent Test**: send a thousand test notices.

**Acceptance Scenarios**:

1. **AC-007** **Given** a notice, **When** it is shown on a locked phone, **Then** it holds no amount or name
2. **AC-008** **Given** a thousand test notices over 30 days, **When** delivery is measured, **Then** 99.5% reach a device and 99% do so within 15 seconds
3. **AC-009** **Given** a button in a notice, **When** it is pressed, **Then** it can decline, acknowledge or wait, and never approve

---

### User Story 4 - Work without a connection (Priority: P2)

Old facts carry their age, questions wait, and approvals do not.

**Why this priority**: an approval from yesterday's facts is dangerous.

**Independent Test**: use the app in flight mode for a day.

**Acceptance Scenarios**:

1. **AC-010** **Given** no connection, **When** the app is opened, **Then** the last known state is shown with its time
2. **AC-011** **Given** questions and refusals made offline, **When** the connection returns, **Then** they are checked again and sent once
3. **AC-012** **Given** an approval or a loosening, **When** there is no connection, **Then** it is not possible

---

### User Story 5 - Keep a lost phone harmless (Priority: P1)

The key stays in the device, and a lost device is useless.

**Why this priority**: a phone is the easiest thing to lose.

**Independent Test**: report a phone as lost in the middle of a session.

**Acceptance Scenarios**:

1. **AC-013** **Given** a lost phone, **When** it is reported from another device, **Then** its sessions and key end within a minute, and waiting actions are refused
2. **AC-014** **Given** a device that was changed by force or cannot prove itself, **When** it connects, **Then** it may read what is allowed and cannot confirm anything
3. **AC-019** **Given** a new device, **When** it is added, **Then** an existing device, a security key and a waiting period of 24 hours are needed, every device is told, and the new one cannot confirm anything before the end
4. **AC-020** **Given** all devices are lost, **When** access is asked for, **Then** only the successor or adviser path of §36 opens it, and a password reset gives reading rights at most

---

### User Story 6 - Give outsiders their own door (Priority: P2)

Each audience has its own address, identity and data, and no way in.

**Why this priority**: one shared door is one shared mistake.

**Independent Test**: try to reach the core from each portal.

**Acceptance Scenarios**:

1. **AC-015** **Given** a partner's room, **When** it is open, **Then** it shows one matter, every view is recorded, and it closes on its date
2. **AC-016** **Given** a portal that is taken over completely, **When** every address, name and identity of the core is tried from inside it, **Then** none answers, and only published extracts can be read
3. **AC-017** **Given** the investor portal, **When** anyone asks for it, **Then** it is closed, until a lawyer confirms that an offering is lawful
4. **AC-018** **Given** the public site, **When** it is read, **Then** it has no live figure, no promise of return and no private fact

---

### User Story 7 - Close what a full reading found missing (Priority: P2)

Parts of the blueprint that no story above covers.

**Why this priority**: the blueprint asks for it and no task built it.

**Independent Test**: the made-up case named in each condition.

**Acceptance Scenarios**:

1. **AC-022** **Given** an adviser or auditor, **When** the evidence room is open, **Then** only the selected records up to a cut-off date are readable, each view is recorded, and a later record is absent
2. **AC-023** **Given** an owned company with its own identities, **When** it uses its interface, **Then** it sees its own closes, requests and services, and no other company and none of the owner's finances
3. **AC-024** **Given** an operator with a security key, **When** the administration is opened, **Then** it shows settings and no balances, and it has no way to approve
4. **AC-025** **Given** one identity of any door, **When** it is used at another, **Then** it is refused
5. **AC-026** **Given** a successor whose access was opened in a drill, **When** they sign in with their own key, **Then** one page lists what runs, what is due with dates and money, and whom to call, in plain words
6. **AC-027** **Given** a person who has never seen the system, **When** the drill runs, **Then** within the first hour they have read what runs, what is due and whom to call, and know how to stop everything
7. **AC-028** **Given** a successor who has not been activated, **When** they sign in, **Then** nothing is shown
8. **AC-029** **Given** the platform is down, **When** the page is needed, **Then** the last dated copy can be read without it

---

### User Story 8 - Prove this feature against the blueprint's own lists (Priority: P2)

Failures are survived, forms and records keep their rules, and worked examples come out the same.

**Why this priority**: a list that is never tried is only paper.

**Independent Test**: each entry of the lists once, with made-up data.

**Acceptance Scenarios**:

1. **AC-030** **Given** the interfaces `IF-92`, **When** a right, a wrong, an old and a repeated message arrive, **Then** each is handled as its row of Appendix B says: the right one is taken where the row allows it, and a closed interface has no address and answers nothing
2. **AC-031** **Given** the record kinds `DE-99`, **When** one is written, changed, read without a right and reaches its end, **Then** its key, its changeability, its label and its keeping time are those of Appendix C, and no second store claims to be its source
3. **AC-032** **Given** the figures of `WE-43`, **When** the finished parts work through them, **Then** each amount, order of steps and refusal equals the blueprint to the last digit shown, and a difference is reported as a fault in the program or in the example

### Edge Cases

- A store refuses or removes the app: the web version does the same, without widgets.
- The owner changes phones: the new one is registered with a security key, and the old one ends.
- The clock of the phone is wrong: age is computed from the server's time.
- A partner is invited by mistake: the room is closed and the record of views shows what was seen.

## Requirements *(mandatory)*

### Functional Requirements

Use

- **FR-001**: Every application MUST be reachable on a phone in the form its table promises. (AC-001, AC-002)
- **FR-002**: Open work MUST follow the person between devices; approval windows MUST NOT. (AC-003)
- **FR-003**: Speed MUST be measured on a named older phone. (AC-004)

Brake

- **FR-004**: The brake MUST be on every screen, try a second route and report only what is confirmed. (AC-005)
- **FR-005**: It MUST need an unlocked device and MUST NOT release anything. (AC-006)

Notices

- **FR-006**: Notices MUST reveal nothing private when locked and MUST NOT approve. (AC-007, AC-009)
- **FR-007**: Delivery MUST be measured against its target. (AC-008)

Offline

- **FR-008**: Old state MUST show its time, waiting actions MUST be checked again, and approvals MUST need a connection. (AC-010 to AC-012)

Devices

- **FR-009**: Keys MUST stay in hardware and end when a device is lost. (AC-013)
- **FR-010**: A device that cannot prove itself MUST NOT confirm. (AC-014)

Portals

- **FR-011**: Each audience MUST have its own address, identity, data and expiry, and no route to the core. (`CTL-99`; AC-015, AC-016)
- **FR-012**: The investor portal MUST stay closed without a legal answer. (AC-017)
- **FR-013**: Public pages MUST have no live figure or promise. (AC-018)
- **FR-014**: Adding a device MUST need an existing device, a security key and a wait, and losing all MUST use the succession path. (AC-019, AC-020)
- **FR-015**: The environment MUST be named on every phone screen, widget and notice. (AC-021)
- **FR-016**: The parts of the blueprint listed in this story MUST exist and behave as its conditions say. (§61.9, 61.10, 61.12; AC-022 to AC-029)
- **FR-017**: The failures, forms, records and examples listed in this story MUST be tried one by one, and each difference reported. (Chapters 46, 47 and 63; Appendices B and C; AC-030 to AC-032)

### Key Entities

- **Device**: person, key, proof, last seen, state.
- **Notice receipt**: notice, device, sent, arrived, opened.
- **Waiting action**: kind, object, made at, checked, result.
- **Room**: audience, matter, people, extracts, ends.

## Success Criteria *(mandatory)*

### Measurable Outcomes

Targets come from the blueprint's design values. None has been measured.

- **SC-001**: The five journeys of §61.10 that start on a phone are completed on real devices within their targets.
- **SC-002**: The server refuses every attempt to approve from a notice, widget, watch or the shell, and every attempt by a phone alone to loosen a limit or open trading.
- **SC-003**: A lost phone is useless within one minute.
- **SC-004**: From inside each portal no address of the core answers.

## Assumptions

- Until the owner decides on native apps, the installed web page does everything here except widgets, reliable background work and hardware keys.
- Store accounts and signing keys belong to the owner, cost money and are not created here.
- Portals other than the public site open only when a matter exists.

## Dependencies

| Needs | From |
|---|---|
| Shell, applications, figures | `ALG-SHELL` |
| Notices, ask, brake states | `ALG-COMMAND`, `ALG-AUTH` |
| Separate identities and networks | `ALG-PLATFORM` |
| Consumed by | `ALG-ACQUIRE`, `ALG-OPERATE` |

## Open owner decisions

- **OD-MOBILE**: whether to build native apps for Android and iOS, which means two more languages, two store accounts and more upkeep, or stay with the installed web page. Until answered, stories 1 to 4 are met as far as a web page can. Affects FR-001 to FR-010.
- **OD-ACTIVITIES**: whether an investor portal is ever wanted. Until answered it stays closed. Affects FR-012.
