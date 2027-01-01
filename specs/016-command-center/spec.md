# Feature Specification: Command Center

**Feature Key**: `ALG-COMMAND` (product outcome `PO-16`)

**Feature Branch**: none; the package lives in `specs/016-command-center`

**Created**: 2027-01-01

**Status**: Draft

**Input**: "One person sees, asks and steers from a phone." Governing source: `docs/blueprint-v4.md`, chapter 41, components `XP-01`, `XP-02`, `XP-03` and `XP-05`.

## Purpose, actors and scope

The owner runs the enterprise from a phone, a few minutes at a time. The first screen answers whether anything needs them. Every figure shows its age and its source. Asking in plain words creates questions and drafts, never approvals. Stopping is quick. Starting again is deliberate.

| Actor | May | May not |
|---|---|---|
| Owner | See, ask, draft, stop, acknowledge | Approve on this surface |
| Steward | See their own area and work on its drafts | See areas they hold no right to |
| Conversation helper | Read records the person may read, explain, prepare drafts | Approve, pay, send, release a halt, or widen what the person may see |
| Assistive technology user | Do everything above | Depend on color, gesture or fine motion |

**In scope**: the home screen, the areas behind it, figures with age and source, questions and drafts in plain words, search, the brakes, notices, summaries, the owner's attention budget, and behavior offline.

**Out of scope**: the approval screen (`ALG-AUTH`), delivery of messages (`ALG-EFFECT`), the content of each area, which belongs to its own feature, windows, workspaces and the full set of applications (`ALG-SHELL`), native phone apps and rooms for outsiders (`ALG-MOBILE`), and any control that could place an order.

**Terms**: *Posture* is the current halt state, H0 (normal) to H4 (everything stopped), together with the label for paper trading. A *draft* is a proposal nobody has approved. *Quiet hours* are times when only the highest severity may disturb the owner.

## Clarifications

### Session 2027-01-01

Answers come from the governing source, not from the owner.

- Q: May a spoken or typed "yes" approve? → A: No. Approval lives on a separate screen with its own proof of presence (§41, `XP-04`). FR-006.
- Q: Is a queued command sent when the phone reconnects? → A: Only after it is shown again. Conditions may have changed. FR-003, FR-007.
- Q: May quiet hours hold back the highest severity? → A: No. FR-010.
- Q: What do the 23 areas contain in this phase? → A: What their own features provide. An empty area says that it is not built. FR-002.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Know in ten seconds (Priority: P1)

One screen answers: is it running, what needs me, and are we safe?

**Why this priority**: most days the answer is that nothing is needed.

**Independent Test**: show the home screen for a calm, a busy and a broken day.

**Acceptance Scenarios**:

1. **AC-001** **Given** any state of the platform, **When** the home screen opens, **Then** it shows posture, PAPER TRADING, waiting decisions, cash, the three tightest limits, duties for seven days, spending and attention used
2. **AC-002** **Given** any figure, **When** it is shown, **Then** it has an age and leads to its record in one tap
3. **AC-003** **Given** a source that is late or missing, **When** its figure is shown, **Then** it is marked late or missing, never left as if current
4. **AC-004** **Given** no connection, **When** the app is opened, **Then** the last state appears with its age, and every action is off
5. **AC-005** **Given** text at twice its size, a screen reader, and no color, **When** each screen is used, **Then** everything can be read and done

---

### User Story 2 - Ask in plain words (Priority: P1)

A request becomes a reading, a question, a task or a draft, shown back before anything starts.

**Why this priority**: the phone is for asking, not for filling forms.

**Independent Test**: type ten requests of different kinds.

**Acceptance Scenarios**:

1. **AC-006** **Given** a request in plain words, **When** it is sent, **Then** the interpretation, its kind and its likely cost are shown first
2. **AC-007** **Given** a request that would pay, send, sign or approve, **When** it is sent, **Then** it becomes at most a draft that waits on the approval screen
3. **AC-008** **Given** the same command sent twice, or repeated after a lost connection, **When** it arrives, **Then** it takes effect once
4. **AC-009** **Given** a person without the right to a record, **When** they search or ask for it, **Then** neither the record nor its existence is shown
5. **AC-010** **Given** an answer that misses some of its sources, **When** it is shown, **Then** it says that it is partial and what is missing

---

### User Story 3 - Stop quickly, start deliberately (Priority: P1)

The brake can be reached from every screen.

**Why this priority**: the brake must work on the worst day.

**Independent Test**: press the brake on a synthetic platform, and try to release it.

**Acceptance Scenarios**:

1. **AC-011** **Given** the brake pressed and held, **When** it is confirmed, **Then** effects stop within 5 seconds and every part confirms within 60 seconds
2. **AC-012** **Given** parts that have not confirmed, **When** the brake screen is shown, **Then** they are listed by name
3. **AC-013** **Given** a request to release a halt, **When** it is made here, **Then** it leads to the separate approval, with the cause and what changed
4. **AC-014** **Given** two people who act at once, **When** one stops and one drafts a release, **Then** the stop stays

---

### User Story 4 - Disturb rarely, and surely (Priority: P2)

Urgent matters arrive by two ways. The rest wait.

**Why this priority**: a phone that buzzes all day is switched off.

**Independent Test**: send a day of mixed notices.

**Acceptance Scenarios**:

1. **AC-015** **Given** a matter of the highest severity, **When** it happens, **Then** two independent ways reach the owner within 5 minutes, at any hour
2. **AC-016** **Given** no acknowledgment, **When** the set time passes, **Then** the next way is tried, and then the named successor
3. **AC-017** **Given** matters of low severity, **When** they happen, **Then** they wait for the digest and stay out of quiet hours
4. **AC-018** **Given** any notice, **When** it is delivered, **Then** it carries an identifier and a severity, and no content
5. **AC-019** **Given** more work for the owner than 300 minutes this week, **When** it is queued, **Then** it is ranked by value for each minute, and what waits is shown
6. **AC-023** **Given** a planted bad proposal among real ones, **When** the owner approves it, **Then** no permit is issued, the owner is told at once, and fewer approvals a day are offered until the next test. Duties are never delayed by the lower number.

---

### User Story 5 - Summaries that cannot invent (Priority: P2)

Each number in a summary points to a record.

**Why this priority**: a wrong number in a smooth sentence is believed.

**Independent Test**: sample generated summaries against records.

**Acceptance Scenarios**:

1. **AC-020** **Given** a summary with a number that matches no cited record, **When** it is generated, **Then** it is not shown, and the plain records appear instead
2. **AC-021** **Given** a summary, **When** it is shown, **Then** it is labelled as generated, and its sources open
3. **AC-022** **Given** a paper result, **When** it appears in any summary, screen or export, **Then** it is labelled paper

---

### User Story 6 - Keep the working rules of earlier designs (Priority: P2)

Small rules that older designs had worked out are built here and tested one by one.

**Why this priority**: each prevents a loss that somebody already thought of.

**Independent Test**: one made-up case for each rule.

**Acceptance Scenarios**:

1. **AC-024** **Given** the rules `RR-A16`, `RR-A17`, `RR-A18` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
2. **AC-025** **Given** a number in one of these rules, **When** it changes, **Then** the change has a date and its evidence, a looser one waits for the owner, and of two differing rules the stricter one holds

### Edge Cases

- The phone is lost: its session ends from any other device, and nothing on it can approve.
- The platform behind the app is down: the app says so and shows the last state.
- A command waits offline: it is not sent later without being shown again.
- The language helper is down: screens, search by field and the brake still work.
- A notice arrives for a matter already settled: it opens the settled record.

## Requirements *(mandatory)*

### Functional Requirements

See

- **FR-001**: The home screen MUST show posture, the paper label, decisions, cash, limits, duties, spending and attention. (AC-001)
- **FR-002**: Every figure MUST show its age and lead to its record. (AC-002, AC-003)
- **FR-003**: Without a connection the last state MUST be shown with its age, and no action offered. (AC-004)
- **FR-004**: Every screen MUST work with large text, a screen reader and no color. (AC-005)

Ask

- **FR-005**: A request MUST be shown back with its kind and cost before work starts. (AC-006)
- **FR-006**: Nothing here MAY approve, pay, send or release; it MAY only draft. (AC-007, AC-013)
- **FR-007**: Commands MUST take effect once. (AC-008)
- **FR-008**: Reading and search MUST respect the person's rights without revealing what is hidden. (AC-009, AC-010)

Stop

- **FR-009**: The brake MUST be reachable from every screen and show who confirmed. (AC-011, AC-012, AC-014)

Notices

- **FR-010**: The highest severity MUST arrive by two independent ways and escalate. (AC-015, AC-016)
- **FR-011**: Other notices MUST wait, carry no content and respect the attention budget. (AC-017 to AC-019)

Summaries

- **FR-012**: A number in a summary MUST match a cited record. (AC-020, AC-021)
- **FR-013**: Paper results MUST be labelled everywhere. (AC-022)

Added after the coverage review

- **FR-014**: The owner's attention MUST be tested, kindly. (AC-023)
- **FR-015**: The working rules of chapter 66 assigned to this feature MUST each be enforced and named in the answer. (§66; AC-024, AC-025)

### Key Entities

- **Home state**: posture, decisions, cash, limits, duties, spending, attention, age of each.
- **Request**: words, interpretation, kind, cost, resulting record.
- **Notice**: identifier, severity, ways tried, acknowledged at.
- **Attention entry**: item, minutes asked, minutes spent, value.
- **Summary**: text, cited records, check result.

### Terms and limits

Section numbers are those of the blueprint. "Proposed" marks a value of this specification that the owner may change.

- **Order of the home screen**: posture, decisions, duties, cash, limits, spending, attention, age of the oldest input. Posture with PAPER TRADING always stays first; anything late or broken moves directly below it.
- **Late**: cash, 3 business days since it was proven (§35.5); limits and spending, 1 hour; duties and attention, 1 day; posture and decisions, 60 seconds; anything else, twice its source's interval (proposed). The last known figure stays visible with its age.
- **Severity**: the four levels of §37.3.
- **Lost or borrowed phone, shared screen**: a lost phone is removed from any other registered device, or by the second administrator. Money, duties and decisions hide after two minutes, and approval always needs the passkey.
- **Without holding**: two separate taps with a pause, a switch or a keyboard do the same as holding.
- **Ten seconds**: at least five people, ten states each, on a phone. Nine in ten answers are right within ten seconds (proposed).

## Success Criteria *(mandatory)*

### Measurable Outcomes

Targets come from the blueprint's design values. None has been measured.

- **SC-001**: A person tells within 10 seconds whether anything needs them.
- **SC-002**: First content appears within 1.5 seconds, and saved readings within 300 ms for 95 of 100.
- **SC-003**: In a sample of 500 summaries, no number lacks its record.
- **SC-004**: All screens pass with text at 200% and with a screen reader.
- **SC-005**: No command on this surface has ever approved anything.

## Assumptions

- The current web app stays the base, installable on a phone. No store app is made in this feature; `ALG-MOBILE` prepares one and waits for `OD-MOBILE`.
- The data behind each area comes from its own feature. Until it exists, the area says so.
- Real delivery of notices needs accounts that the owner opens. Tests use a local stand-in.

## Dependencies

| Needs | From |
|---|---|
| Halt, approval screen, proposals | `ALG-AUTH` |
| Delivery of notices | `ALG-EFFECT` |
| Cash, duties | `ALG-LEDGER` |
| Questions, figures with sources | `ALG-INQUIRY` |
| Spending | `ALG-ALLOC` |

## Open owner decisions

- **OD-OUTREACH**: which ways may reach the owner and the successor. Until set, notices stay in the app and in a local record. Affects FR-010.
- **OD-PARAMS**: quiet hours, weekly minutes and successor. Until set, 300 minutes is shown as a proposal. Affects FR-011.
- **OD-DIRECTION**: which of today's screens stay. None is removed by this feature. Affects FR-001.
