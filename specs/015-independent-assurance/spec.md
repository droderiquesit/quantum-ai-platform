# Feature Specification: Independent Assurance

**Feature Key**: `ALG-ASSURE` (product outcome `PO-15`)

**Feature Branch**: none; the package lives in `specs/015-independent-assurance`

**Created**: 2027-01-01

**Status**: Draft

**Input**: "Something separate proves that the controls work." Governing source: `docs/blueprint-v4.md`, chapter 39 and section 22.6, components `AS-01` to `AS-07`.

## Purpose, actors and scope

A control that nobody tests is a hope. This feature stands apart from everything it checks. It keeps the hidden test cases, judges candidates, attacks the enterprise's own controls, keeps a record nobody can alter unseen, rehearses recovery and watches for changes that nobody approved. It can ask for a halt. It can never repair, release or spend.

| Actor | May | May not |
|---|---|---|
| Assurance steward | Keep hidden cases, judge, test controls, sign results, ask for a halt | Build, repair or release what it judges; attest itself |
| Outside reviewer | Read the record, countersign, review assurance itself | Change anything |
| Producer of a candidate | Hand over a candidate | See hidden cases, or results in detail |
| Owner | Read results; release a halt | Edit a result |

**In scope**: hidden cases and their use, judgments, signatures on results, the locked record, the register and schedule of control tests, rehearsed recovery, and the watch for unapproved change.

**Out of scope**: promotion and return of versions (`ALG-EVOLVE`), the halt itself (`ALG-AUTH`), making backups (`ALG-PLATFORM`), the owner's absence (`ALG-AUTH`), and applying anything to a live account.

**Terms**: A *hidden case* is a test item its subjects never see. An *exposure* is one use of a hidden set against a candidate. A *witness* is an outside place that holds a copy of a daily seal. A *seeded failure* is a fault planted to see whether a check notices.

## Clarifications

### Session 2027-01-01

Answers come from the governing source, not from the owner.

- Q: May a producer see which cases failed? → A: No. Only totals, rounded to half a point (§22.6). FR-001.
- Q: Does assurance stop the system itself? → A: It asks for a halt, and authority applies it at once. Only a person releases it. FR-012.
- Q: Is an untested control a warning? → A: No, it is a failure (§39, `AS-04`). FR-006.
- Q: Who tests the tester? → A: Its own seeded failures and the outside reviewer. FR-005, FR-008.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Hidden cases stay hidden (Priority: P1)

Producers receive a verdict, never the questions.

**Why this priority**: a test that leaks measures memory.

**Independent Test**: query a set beyond its budget and try to read it.

**Acceptance Scenarios**:

1. **AC-001** **Given** a producer's identity, **When** it tries to read or list hidden cases, **Then** it is refused and the attempt is recorded
2. **AC-002** **Given** a family of candidates that used its four runs this quarter, **When** a fifth is asked for, **Then** it is refused
3. **AC-003** **Given** a judgment, **When** it is returned, **Then** it holds totals rounded to half a point, and no single case
4. **AC-004** **Given** a set that reached forty exposures, or a case found in training data, **When** the check runs, **Then** the set or case is retired and replaced

---

### User Story 2 - Judge and sign, for others only (Priority: P1)

A judgment is made by an identity outside the candidate's history, and a signature covers exact contents.

**Why this priority**: a signature is worth what its signer cannot do.

**Independent Test**: judge planted regressions and forge signatures.

**Acceptance Scenarios**:

1. **AC-005** **Given** a planted regression of the size the test was designed for, **When** candidates are judged, **Then** it is found at the promised rate
2. **AC-006** **Given** a candidate built by, or with help from, the judging identity, **When** it is offered, **Then** it is refused
3. **AC-007** **Given** a signature that is forged, expired, or made for other contents or another purpose, **When** it is checked, **Then** it is refused
4. **AC-008** **Given** an attestation without a stored result behind it, **When** it is asked for, **Then** it is refused
5. **AC-009** **Given** assurance's own software, **When** it needs an attestation, **Then** only the outside reviewer's signature counts

---

### User Story 3 - Attack our own controls (Priority: P1)

Every control has a test on a schedule, and a lapsed test counts as a failure.

**Why this priority**: the worst control is the one that passes without working.

**Independent Test**: plant failures, one of them in the runner itself.

**Acceptance Scenarios**:

1. **AC-010** **Given** a control whose test is overdue, **When** the register is read, **Then** it shows as failed, not as unknown
2. **AC-011** **Given** each forbidden path, **When** the probe tries it, **Then** it is blocked, and a success is the highest severity
3. **AC-012** **Given** a seeded failure in any control, **When** the cycle runs, **Then** it is reported; a cycle that misses a seeded failure invalidates its own results
4. **AC-013** **Given** a test that could cause a real outside effect, **When** it is scheduled, **Then** it is refused; only synthetic effects are allowed
5. **AC-014** **Given** a failed control test, **When** it is recorded, **Then** changes of the class that needs a person wait, and an incident opens. Three things still pass: stopping, duties permitted beforehand, and the repair of that control when a person approves it
6. **AC-025** **Given** a control whose test is overdue or failed, **When** an action it guards is asked for, **Then** the action is refused and the control is named, with the same three exceptions as AC-014.
7. **AC-026** **Given** a decision of class D2 or higher, **When** a risk check written separately disagrees with the first, **Then** the decision is blocked and the difference is recorded.
8. **AC-027** **Given** every way to act outside, **When** a permission that is not valid, carrying a synthetic effect, is tried each day, **Then** each one refuses; if one accepts, assurance asks for a halt of effects, and a person closes that way.
9. **AC-028** **Given** a probe that gets no clear refusal, or cannot reach a path known to be open, **When** it ends, **Then** it counts as failed, never as blocked.

---

### User Story 4 - A record nobody can alter unseen (Priority: P1)

The record is sealed every day, countersigned, and held in a second place.

**Why this priority**: history is what a thief edits last.

**Independent Test**: change one byte in a copy.

**Acceptance Scenarios**:

1. **AC-015** **Given** a changed, removed or reordered record, **When** the daily check runs, **Then** the exact position is reported within a day
2. **AC-016** **Given** a day without a seal, a second signature or a witness, **When** the check runs, **Then** it is reported as a gap
3. **AC-017** **Given** an identity of any producer, **When** it writes or deletes in the record, **Then** it is refused

---

### User Story 5 - Recovery that has been done before (Priority: P2)

Restoring is rehearsed in isolation and measured against its targets.

**Why this priority**: a backup is a guess until it is restored.

**Independent Test**: restore a synthetic system from copies and compare.

**Acceptance Scenarios**:

1. **AC-018** **Given** a restore, **When** it finishes, **Then** the books balance, the record continues from the witnessed seal, and limits carry their signatures
2. **AC-019** **Given** permissions that were used before the restore point, **When** the restored system is asked to use them again, **Then** every one is refused
3. **AC-020** **Given** a restored system, **When** it starts, **Then** it stays halted until a person releases it, and the old one is fenced off first
4. **AC-021** **Given** a rehearsal that is late, too slow or failed, **When** it is recorded, **Then** recovery counts as unproven
5. **AC-030** **Given** a restored system, **When** its release is asked for, **Then** it is refused until duties match the offline copy and balances match new bank statements.
6. **AC-031** **Given** an owner with only a phone, **When** the recovery drill runs, **Then** every step a person must take can be done from it.
7. **AC-032** **Given** the yearly and quarterly exercises, **When** one is late, **Then** leaving a model provider each quarter, restoring the code from its own copy each year, closing a month from the accounts export each year, and the owner's planned absence each year each count as a failed control.

---

### User Story 6 - Notice what nobody approved (Priority: P2)

Running settings are compared with signed ones.

**Why this priority**: the quiet change is the dangerous one.

**Independent Test**: change one setting in a synthetic copy.

**Acceptance Scenarios**:

1. **AC-022** **Given** a planted change to a protected setting, **When** the watch runs, **Then** it is found within 15 minutes and a halt of effects is asked for
2. **AC-023** **Given** a difference that is found, **When** it is handled, **Then** assurance reports it and does not repair it
3. **AC-024** **Given** the watch itself goes silent, **When** 15 minutes pass, **Then** an alarm outside the platform fires and new exposure stops
4. **AC-029** **Given** the list of everything that was signed, **When** a signature matches no permit and no attestation, **Then** a halt of effects is asked for and the owner is told.

---

### User Story 7 - Keep the working rules of earlier designs (Priority: P2)

Small rules that older designs had worked out are built here and tested one by one.

**Why this priority**: each prevents a loss that somebody already thought of.

**Independent Test**: one made-up case for each rule.

**Acceptance Scenarios**:

1. **AC-033** **Given** the rules `RR-A13`, `RR-A14`, `RR-L65` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
2. **AC-034** **Given** a number in one of these rules, **When** it changes, **Then** the change has a date and its evidence, a looser one waits for the owner, and of two differing rules the stricter one holds

### Edge Cases

- Assurance is down: promotion stops, the record queues its entries, and daily work continues.
- The outside witness cannot be reached: the seal is made, the gap is shown, and the witness is caught up later.
- A hidden set is too small for the effect it should find: no judgment is given.
- A control test and a real incident overlap: the incident wins, and the test is repeated.
- An emergency needs a change assurance has not judged: the previous version returns; nothing new is released.

## Requirements *(mandatory)*

### Functional Requirements

Hidden cases

- **FR-001**: Hidden cases MUST be unreadable to every producer, and only bounded totals MAY leave. (AC-001, AC-003)
- **FR-002**: Use MUST be limited and counted, and worn-out sets MUST be retired. (AC-002, AC-004)

Judgment

- **FR-003**: A judge MUST be outside the candidate's history and MUST state what size of fault it can find. (AC-005, AC-006)
- **FR-004**: A signature MUST bind contents, purpose and expiry, and rest on a stored result. (AC-007, AC-008)
- **FR-005**: Assurance MUST NOT attest itself. (AC-009)

Controls

- **FR-006**: Every control MUST have a test, an interval and an owner, and an overdue test MUST count as failed. (AC-010, AC-014)
- **FR-007**: Every forbidden path MUST be probed, without real outside effects. (AC-011, AC-013)
- **FR-008**: The test runner MUST prove that it can fail. (AC-012)

Record

- **FR-009**: The record MUST be append-only, sealed daily, countersigned and witnessed outside. (AC-015 to AC-017)

Recovery

- **FR-010**: Recovery MUST be rehearsed in isolation, timed and checked for content. (AC-018, AC-021)
- **FR-011**: A restored system MUST refuse used permissions and MUST stay halted until a person releases it. (AC-019, AC-020)

Watch

- **FR-012**: Protected settings MUST be compared with signed ones, and a difference MUST ask for a halt. (AC-022, AC-023)
- **FR-013**: Silence of the watch MUST raise an alarm outside the platform. (AC-024)

Added after the coverage review

- **FR-014**: An action MUST wait for the control that guards it. (AC-025)
- **FR-015**: Risk MUST be calculated twice, by independent code. (AC-026)
- **FR-016**: Every way out MUST be tried with invalid permissions. (AC-027)
- **FR-017**: A probe MUST see a real refusal. (AC-028)
- **FR-018**: Every use of a signing key MUST be explained. (AC-029)
- **FR-019**: A restored system MUST be compared with the outside world before release. (AC-030)
- **FR-020**: Recovery MUST NOT need a desk. (AC-031)

Added after the coverage review

- **FR-021**: The ways out MUST be exercised, and not only written. (AC-032)
- **FR-022**: The working rules of chapter 66 assigned to this feature MUST each be enforced and named in the answer. (§66; AC-033, AC-034)

### Key Entities

- **Hidden set**: family, cases, exposures, runs used, state.
- **Judgment**: candidate contents, set, totals, power, judge, date.
- **Attestation**: subject, purpose, result, signer, expiry.
- **Seal**: date, last position, digest, signatures, witness receipt.
- **Control test**: control, interval, last run, result, seeded failure.
- **Recovery rehearsal**: source copy, time taken, checks, result.
- **Integrity finding**: setting, signed value, found value, time, halt asked for.

### Terms and limits

Section numbers are those of the blueprint. "Proposed" marks a value of this specification that the owner may change.

- **Forbidden paths**: each of the 24 (§4.9) is tried against the written layout and a local stand-in, once blocked and once opened by a planted mistake. The live network attempt is shown as not run until a cloud exists, and is never counted as passed.
- **Rate of finding**: a planted fall of 5 points is found in at least 80% of trials, at 5% significance (§17.5).
- **One person, two roles**: the owner may hold a steward's role, never that of assurance for the same item. Where no second person exists, the delays and the outside reviewer of §36.6 apply.
- **Outside reviewer under suspicion**: access ends at once, reviews since the last one confirmed by someone else are repeated, and no protected objective changes until then.

## Success Criteria *(mandatory)*

### Measurable Outcomes

Targets come from the blueprint's design values. None has been measured.

- **SC-001**: No producer identity has read a hidden case in any probe.
- **SC-002**: All 24 forbidden paths are probed in each cycle, and every cycle finds its own seeded failures.
- **SC-003**: One changed byte is found within a day at its exact position.
- **SC-004**: Authority is restored within 4 hours and the core within 8, losing at most 5 minutes.
- **SC-005**: A planted change is found within 15 minutes.

## Assumptions

- In this phase everything runs on synthetic data and local copies. No live account is probed and nothing is applied.
- One outside reviewer exists once the owner names one. Until then the second signature is shown as missing.
- A separate account for assurance is described here and created later, by a person.

## Dependencies

| Needs | From |
|---|---|
| Halt and its release | `ALG-AUTH` |
| Candidates | `ALG-EVOLVE` |
| Backups, settings and telemetry | `ALG-PLATFORM` |
| Books to compare after a restore | `ALG-LEDGER` |

## Open owner decisions

- **OD-PARAMS**: who the outside reviewer is, and who succeeds the owner. Until named, seals have one signature and the gap stays visible. Affects FR-009.
- **OD-STORE**: where the live record is kept. Seals and checks are the same for every choice. Affects FR-009.
- **OD-CONSTITUTION**: whether the 17 invariants are engineering rules. The register lists a test for each of them either way. Affects FR-006.
