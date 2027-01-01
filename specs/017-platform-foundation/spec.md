# Feature Specification: Platform Foundation

**Feature Key**: `ALG-PLATFORM` (product outcome `PO-17`)

**Feature Branch**: none; the package lives in `specs/017-platform-foundation`

**Created**: 2027-01-01

**Status**: Draft

**Input**: "Everything runs privately, observably and recoverably." Governing source: `docs/blueprint-v4.md`, chapters 4, 5, 6, 33, 34, 37, 38 and 43, components `FN-01` to `FN-11`.

## Purpose, actors and scope

Every other feature stands on this one. Work that takes months must survive a restart. Accounts must not expire unnoticed. Data must leave only through a listed door. A failure must be visible, and a lost database must be replaceable. This phase describes and tests these on paper and on a local machine. It applies nothing to the cloud.

| Actor | May | May not |
|---|---|---|
| Platform steward | Propose settings as reviewed changes; run drills | Change a live setting by hand; hold standing rights to control areas |
| Component | Use its own identity for its own work | Use another's identity; reach the internet without a listed door |
| Agent | Use tools named for one run | Hold a secret, a standing identity or a way out |
| Owner | Open accounts, accept terms, approve applying a change | Be imitated by software |

**In scope**: long-running work, the register of accounts, secrets, messages between parts, telemetry and alarms, backups, the layout of accounts and networks, doors in and out, identities, the daily comparison of settings with their reviewed form, forecasts of limited resources, and a short list of safe repairs.

**Out of scope**: applying any change, buying any service, proving a restore (`ALG-ASSURE`), the halt (`ALG-AUTH`), deployments (`ALG-EFFECT`), and building images (`ALG-EVOLVE`).

**Terms**: A *workflow* is a named sequence of steps that may last from minutes to a year. An *idempotency key* marks a step so that repeating it changes nothing. A *canary secret* is a worthless planted secret whose appearance proves a leak. *Drift* is a difference between a live setting and its reviewed form. A *dead letter* is a message that could not be handled.

## Clarifications

### Session 2027-01-01

Answers come from the governing source, not from the owner.

- Q: Does this phase change the cloud? → A: No. Changes are written and checked; applying them is a separate approval. FR-012.
- Q: Is a late scheduled run repeated? → A: It runs late, once, because each step has a key (§37.5). FR-001.
- Q: Which workflows are built here? → A: The means to run them. The 40 definitions belong to the features they serve. FR-002.
- Q: May an agent ever read a secret? → A: No, not even for a tool it uses (§33.4). FR-008.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Work that survives a restart (Priority: P1)

Each long task is a stored sequence with an owner, and continues where it stopped.

**Why this priority**: a nine-month purchase cannot live in memory.

**Independent Test**: kill a workflow at every step.

**Acceptance Scenarios**:

1. **AC-001** **Given** a workflow killed at any step, **When** it restarts, **Then** the records equal those of an uninterrupted run
2. **AC-002** **Given** a definition without trigger, owner, prerequisites, budget, key, time limit, retries, escalation or stop condition, **When** it is registered, **Then** it is refused, naming what is missing
3. **AC-003** **Given** a wait of a year, or for a person, **When** time passes and the software is replaced, **Then** the wait ends correctly under the version it started with
4. **AC-004** **Given** a step that fails for good, **When** its retries end, **Then** its declared compensation runs once, and the escalation reaches its level
5. **AC-005** **Given** workflows that protect money, **When** the scheduler is down, **Then** the events themselves still start them

---

### User Story 2 - Messages that are not lost (Priority: P1)

State and its message are written together, and a message nobody can handle has an owner.

**Why this priority**: two parts that disagree are worse than one that stopped.

**Independent Test**: crash between the record and the message.

**Acceptance Scenarios**:

1. **AC-006** **Given** a crash between a state change and its message, **When** the part restarts, **Then** both exist or neither does
2. **AC-007** **Given** the same message delivered twice, or out of order, **When** it is handled, **Then** the result is the same
3. **AC-008** **Given** a message of an unknown or incompatible form, **When** it arrives, **Then** it is refused and kept as a dead letter
4. **AC-009** **Given** a dead letter older than its limit, **When** the check runs, **Then** its named owner is told, and it can be replayed
5. **AC-033** **Given** a new version of a message type, **When** a program would send it, **Then** it has a registered shape, an order key and a proof that old readers still work, or it is refused.

---

### User Story 3 - Accounts and secrets under control (Priority: P1)

Every outside account is registered, and every secret has one user.

**Why this priority**: the forgotten account is the open door.

**Independent Test**: compare the register with a synthetic bill.

**Acceptance Scenarios**:

1. **AC-010** **Given** an account, **When** it is registered, **Then** holder, administrators, way to recover, renewal date and scope are required, and no secret is ever stored
2. **AC-011** **Given** a charge, secret or identity without a registered account, **When** the monthly census runs, **Then** it is reported, and settled within five business days
3. **AC-012** **Given** an important account that recovers only through itself, or a renewal coming near, **When** the daily check runs, **Then** it is reported in time
4. **AC-013** **Given** a canary secret that appears in a prompt, log, trace, record or repository, **When** the scan runs, **Then** it is an incident of the highest severity
5. **AC-014** **Given** a secret that is replaced, **When** both versions overlap, **Then** no request fails
6. **AC-026** **Given** sealed emergency access, **When** it is opened, **Then** two separate ways tell the owner, it ends within 60 minutes, and each action is listed for review.
7. **AC-027** **Given** a person with raised rights, or a right nobody reviewed for a quarter, **When** 60 minutes or the quarter end, **Then** the right ends.
8. **AC-028** **Given** a signing or encryption key, **When** its period ends, **Then** a new one takes over without an interruption, and the yearly list of methods and keys is current.
9. **AC-029** **Given** a provider the enterprise depends on, **When** the yearly review is due, **Then** a written way to leave it exists, with the time and cost, or its absence is shown.

---

### User Story 4 - See everything, leak nothing (Priority: P1)

One identifier follows a request from the phone to the receipt, and secrets never enter a log.

**Why this priority**: a control that nobody can see is unproven.

**Independent Test**: follow one request, then silence the telemetry.

**Acceptance Scenarios**:

1. **AC-015** **Given** a request with an effect, **When** its identifier is looked up, **Then** every step from request to receipt and ledger appears in order
2. **AC-016** **Given** a secret or a restricted value on its way into a log, trace or label, **When** it is written, **Then** it is removed at the source
3. **AC-017** **Given** telemetry that stops arriving, **When** 15 minutes pass, **Then** new exposure stops and the steward is told
4. **AC-018** **Given** each service objective, **When** it is measured, **Then** the figure comes from outside the part it describes, and its alarm has an owner and a runbook
5. **AC-032** **Given** telemetry that has stopped arriving, **When** the loss is found, **Then** model calls stop, while books, limits and duties go on.
6. **AC-034** **Given** one of the five grave signals, which are a false signature, an effect without a permit, a broken record, a silent halt and lost telemetry, **When** it happens while the platform itself is down, **Then** the cloud provider's own alarm reaches the owner.

---

### User Story 5 - Doors and walls that are checked (Priority: P2)

The layout of accounts, networks and rights is written down, and each rule refuses a planted mistake.

**Why this priority**: a path that does not exist cannot be left open.

**Independent Test**: test the written layout with planted mistakes.

**Acceptance Scenarios**:

1. **AC-019** **Given** a planted public entrance, route out, standing right or downloaded key, **When** the written layout is checked, **Then** it is refused, and the correct layout is accepted
2. **AC-020** **Given** a request to leave through the door, **When** it is made, **Then** only a registered destination passes, matched exactly and within its size limit
3. **AC-021** **Given** each pair of areas that must never connect, **When** the layout is checked, **Then** no written path joins them
4. **AC-022** **Given** a live setting that differs from its reviewed form, **When** the daily comparison runs, **Then** it is reported with an owner, and nothing is changed automatically
5. **AC-030** **Given** a protected setting loosened outside the reviewed path, **When** it is found, **Then** a halt of effects (`H2`) is asked for and the signed value is ready for one approval.

---

### User Story 6 - Copies that nobody can erase (Priority: P2)

Copies live elsewhere, and the identity that makes them cannot delete them.

**Why this priority**: an attacker deletes the backup first.

**Independent Test**: try to delete a copy with every identity.

**Acceptance Scenarios**:

1. **AC-023** **Given** any identity that can change the original, **When** it tries to delete or shorten a copy, **Then** it is refused
2. **AC-024** **Given** a copy that is late, missing or unreadable, **When** the daily check runs, **Then** it is reported the same day
3. **AC-025** **Given** a full rebuild from the repository, copies and offline keys, **When** it is rehearsed locally, **Then** it succeeds from the written steps
4. **AC-031** **Given** a flaw found in a dependency, **When** the platform must be rebuilt, **Then** an image built before the flaw and kept for 90 days is used.
5. **AC-035** **Given** the code repository, **When** each night, **Then** a complete copy is stored outside its host.

---

### User Story 7 - Technology that looks after itself (Priority: P3)

The platform forecasts what will run out, opens work before something fails, and repairs only what is on a rehearsed list.

**Why this priority**: one person cannot watch every quota, certificate and version.

**Independent Test**: give it a synthetic history in which a quota fills, a certificate ends and a part fails.

**Acceptance Scenarios**:

1. **AC-036** **Given** the recorded use of each limited resource, **When** the weekly forecast runs, **Then** it states the expected use at 7, 30 and 90 days with its error, and a limit that would be passed opens work with an owner
2. **AC-037** **Given** a certificate, quota, disk, queue, version or contract with an end, **When** its lead time begins, **Then** work is opened before the end, and an unknown end is listed as unknown
3. **AC-038** **Given** a fault with a listed repair, **When** it is found, **Then** the repair runs inside its standing permission, is checked and can be undone, and after three attempts a person is asked. In this phase it runs against stand-ins only
4. **AC-039** **Given** a fault without a listed repair, **When** it is found, **Then** nothing is changed, and the report names recent changes and dependencies and marks each cause *proved* or *suspected*
5. **AC-040** **Given** a debt or a repeated fault, **When** it is reviewed, **Then** it becomes an item with its yearly cost in hours, incidents and risk, and no code is changed by this feature

---

### User Story 8 - Keep the working rules of earlier designs (Priority: P2)

Small rules that older designs had worked out are built here and tested one by one.

**Why this priority**: each prevents a loss that somebody already thought of.

**Independent Test**: one made-up case for each rule.

**Acceptance Scenarios**:

1. **AC-041** **Given** the rules `RR-A06`, `RR-A07`, `RR-A08`, `RR-A09`, `RR-A10`, `RR-A11`, `RR-A12`, `RR-A20` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
2. **AC-042** **Given** the rules `RR-A25`, `RR-A29`, `RR-A30`, `RR-A33`, `RR-A34`, `RR-A36`, `RR-A37` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
3. **AC-043** **Given** a number in one of these rules, **When** it changes, **Then** the change has a date and its evidence, a looser one waits for the owner, and of two differing rules the stricter one holds

### Edge Cases

- The register of accounts is down: the printed calendar still shows renewals and recovery.
- Two workers take the same step: one wins, and the other does nothing.
- The clock moves back or the zone changes: waits use recorded instants, never local time.
- The secret detector is down: calls to models stop, since nothing could be screened.
- A provider changes its terms: the account waits for a person.

## Requirements *(mandatory)*

### Functional Requirements

Long work

- **FR-001**: Every workflow step MUST be stored, keyed and resumable. (AC-001, AC-005)
- **FR-002**: Every definition MUST declare its required parts and keep its version for running work. (AC-002, AC-003)
- **FR-003**: A failed step MUST compensate once and escalate. (AC-004)

Messages

- **FR-004**: State and message MUST be written together, and handling MUST be repeatable. (AC-006, AC-007)
- **FR-005**: Unknown forms MUST be refused, and dead letters MUST have an owner and an age limit. (AC-008, AC-009)

Accounts and secrets

- **FR-006**: Every account MUST be registered without its secret and compared monthly. (AC-010, AC-011)
- **FR-007**: Recovery and renewal MUST be checked daily. (AC-012)
- **FR-008**: Secrets MUST never leave their store, and a planted one MUST reveal a leak. (AC-013, AC-014)

Visibility

- **FR-009**: One identifier MUST follow a request end to end, without sensitive values. (AC-015, AC-016)
- **FR-010**: Silence MUST be treated as a failure. (AC-017)
- **FR-011**: Objectives MUST be measured from outside, with an owner and a runbook. (AC-018)

Walls

- **FR-012**: The written layout MUST refuse each planted mistake and accept the correct form. (AC-019, AC-021)
- **FR-013**: Traffic out MUST pass one door with an exact list from the source register. (AC-020)
- **FR-014**: Drift MUST be reported daily. (AC-022)

Copies

- **FR-015**: Copies MUST be out of reach of the identities that change the originals. (AC-023, AC-024)
- **FR-016**: The platform MUST be rebuildable from what is written down. (AC-025)

Added after the coverage review

- **FR-017**: Emergency access MUST be sealed, short and loud, and rehearsed. (AC-026)
- **FR-018**: Raised rights MUST end by themselves, and all rights MUST be reviewed each quarter. (AC-027)
- **FR-019**: Keys MUST be replaced on schedule and listed each year. (AC-028)
- **FR-020**: Every important provider MUST have a way out. (AC-029)
- **FR-021**: A loosened setting MUST stop new exposure until it is put back. (AC-030)
- **FR-022**: Clean images MUST be kept for 90 days. (AC-031)
- **FR-023**: Model calls MUST stop when nobody can see them. (AC-032)

Added after the coverage review

- **FR-024**: Every message type MUST be registered before use. (AC-033)
- **FR-025**: Grave alarms MUST also travel without the platform. (AC-034)
- **FR-026**: The code MUST have a copy outside its host. (AC-035)

Added with Part X of the blueprint

- **FR-027**: Limited resources MUST be forecast, and work MUST open before a limit or an end is reached. (§62.7; AC-036, AC-037)
- **FR-028**: A repair MUST be listed, reversible, rehearsed and permitted, and MUST stop after three attempts. (§62.7; AC-038)
- **FR-029**: A fault without a listed repair MUST go to a person, with causes marked as proved or suspected. (§62.7; AC-039, AC-040)
- **FR-030**: The working rules of chapter 66 assigned to this feature MUST each be enforced and named in the answer. (§66; AC-041, AC-042, AC-043)

### Key Entities

- **Workflow definition**: version, trigger, owner, steps, limits, escalation, stop condition.
- **Workflow run**: definition version, current step, timers, outcomes.
- **Message**: identifier, form and version, subject, cause, digest.
- **Dead letter**: message, reason, owner, age.
- **Account**: provider, holder, administrators, recovery way, renewal, scope, tier.
- **Secret reference**: name, account, one user, age, overlap.
- **Objective**: indicator, target, owner, runbook.
- **Copy**: store, time, place, checked at.
- **Drift finding**: setting, reviewed value, live value, owner.
- **Resource forecast**: resource, limit, expected use at three dates, error, owner.
- **Listed repair**: fault, action, undo, check, permission, attempts.

### Terms and limits

Section numbers are those of the blueprint. "Proposed" marks a value of this specification that the owner may change.

- **Nine properties**: trigger, owner, prerequisites, budget, key against repetition, time limit, retries, escalation, stop condition.
- **Accounts**: the fourteen classes of §34.2, each with its tier. An account in no class counts as tier A until a person decides.
- **Restricted value**: anything of the classes confidential, restricted or secret in §33.4.
- **Limit of a dead letter**: older than 2 days is reported; money topics, 4 hours (§12.9); authority and effect messages, 1 hour (proposed).
- **What is live today is not known** from this repository. `ALG-PLATFORM-ACCOUNTS-01` and `ALG-PLATFORM-DRIFT-01` find out, with a person who can read the cloud.

## Success Criteria *(mandatory)*

### Measurable Outcomes

Targets come from the blueprint's design values. None has been measured.

- **SC-001**: Killing a workflow at every step gives the same records each time.
- **SC-002**: No accepted message is lost across 1,000 injected crashes.
- **SC-003**: Every planted mistake in the layout is refused, and the correct layout passes.
- **SC-004**: No canary secret is found in any store.
- **SC-005**: Silent telemetry is noticed within 15 minutes.
- **SC-006**: Every recurring charge maps to a registered account.

## Assumptions

- The smallest of the three published profiles, for one person, is the target. Larger ones need a new decision.
- Nothing is applied, bought or opened. What is live today is unknown and is checked by a person later.
- The present layout of areas in the repository differs from the blueprint's. The difference is listed, not silently changed.

## Dependencies

| Needs | From |
|---|---|
| Record and seals | `ALG-ASSURE` |
| Halt levels | `ALG-AUTH` |
| Source register | `ALG-EVIDENCE` |
| Duties and bills | `ALG-LEDGER` |

## Open owner decisions

- **OD-STORE**: where live state is kept. Workflows, messages and accounts use the store interface until then. Affects FR-001, FR-004.
- **OD-ADR**: messages between parts use an in-house broker today, while the blueprint chooses a managed service. A decision record is needed before either is removed. Affects FR-004.
- **OD-PARAMS**: monthly ceiling, availability hours, successor. Until set, nothing that costs money is proposed for applying. Affects FR-011.
