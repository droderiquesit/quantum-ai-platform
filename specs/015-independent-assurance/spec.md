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

---

### User Story 8 - Close what a full reading found missing (Priority: P2)

Parts of the blueprint that no story above covers.

**Why this priority**: the blueprint asks for it and no task built it.

**Independent Test**: the made-up case named in each condition.

**Acceptance Scenarios**:

1. **AC-035** **Given** an identity that manages keys, **When** it asks to sign, **Then** it is refused
2. **AC-036** **Given** a key marked for destruction, **When** 30 days have not passed, **Then** it can be restored, and its owner was told
3. **AC-037** **Given** a signature made with a replaced key, **When** it is checked years later on a test clock, **Then** the archived public key proves it
4. **AC-038** **Given** a signed archive record, **When** it is read, **Then** it names its signing method, so that a newer method can be added beside it
5. **AC-039** **Given** an image for authority, effect or assurance, **When** it carries one signature or two from the same identity, **Then** it does not start
6. **AC-040** **Given** an image that a permit or ledger entry names, **When** the cleaning rule runs, **Then** the image is kept
7. **AC-041** **Given** an open security finding, **When** anyone but assurance closes it, **Then** it is refused
8. **AC-042** **Given** the twelve sealed proposals, **When** a release is tested, **Then** policy and allocation reach the known answer on all twelve
9. **AC-043** **Given** the set, **When** it is read, **Then** it holds a profitable unlawful one, one that breaks the cash floor, and a good one that is worse than waiting
10. **AC-044** **Given** one wrong answer, **When** the test ends, **Then** the release is refused
11. **AC-045** **Given** a Student t with three degrees of freedom, **When** expected shortfall at 99% is compared with the normal one, **Then** the ratio is 1.52
12. **AC-046** **Given** fitted and stress distributions, **When** a tail limit is checked, **Then** the heavier one is used and both are shown
13. **AC-047** **Given** a tail figure computed only under the normal curve, **When** it reaches a limit, **Then** it is refused
14. **AC-048** **Given** a planted stolen credential, bad source, bad model, bad agent and bad dependency, **When** the signal comes, **Then** containment starts by itself before a diagnosis
15. **AC-049** **Given** the exposure window, **When** recovery runs, **Then** every output and decision made in it is listed and checked again
16. **AC-050** **Given** a control that failed, **When** the playbook ends, **Then** a new planted test exists
17. **AC-051** **Given** a playbook not exercised for twelve months, **When** the date passes, **Then** it is shown as unproven
18. **AC-052** **Given** one planted attack for each of the ten risks, **When** the suite runs, **Then** each is stopped and the layer that stopped it is named
19. **AC-053** **Given** a changed prompt, tool or model, **When** it is offered for use, **Then** the suite runs first and a success blocks it
20. **AC-054** **Given** one layer switched off in the test, **When** the suite runs, **Then** the second layer still stops the attack
21. **AC-055** **Given** the eleven restore steps of 39.3, **When** a step is asked for before the one before it passed, **Then** it is refused and the missing check is named
22. **AC-056** **Given** a failed check, **When** the restore stops, **Then** the system stays at H2 and an earlier recovery point is tried
23. **AC-057** **Given** restored prompts, routes, tool rights and models, **When** one differs from its signed digest, **Then** thinking does not return
24. **AC-058** **Given** workflows that were interrupted, **When** they resume, **Then** no finished step runs twice
25. **AC-059** **Given** an incident, **When** it is closed, **Then** it is linked to an entry of the register, or a new entry with a planted test is made
26. **AC-060** **Given** an incident where more than one control failed, **When** it is reviewed, **Then** the shared cause is named and such incidents are counted
27. **AC-061** **Given** each entry of the highest severity, **When** a quarter ends, **Then** a named role accepts the remaining risk or proposes a change, and silence is shown as open
28. **AC-062** **Given** a year of records, **When** likelihood is shown, **Then** counted cases replace the first judgment
29. **AC-063** **Given** the 24 dimensions of 48.1, **When** they are scored, **Then** design has 0 to 5 and readiness R0 to R5, and each score opens its evidence or says unknown
30. **AC-064** **Given** a top score without a year of evidence, **When** it is entered, **Then** it is refused
31. **AC-065** **Given** a second reviewer, **When** the work starts, **Then** the rubric and evidence are shown and earlier scores are not
32. **AC-066** **Given** two scores that differ by two points, **When** they are compared, **Then** neither is used until rubric or evidence is corrected
33. **AC-067** **Given** each row of section 62.6, **When** its forbidden act is tried with that actor's own rights, **Then** it is refused by something other than the actor
34. **AC-068** **Given** the risk gate, **When** an order is made larger or started by it, **Then** the act is refused
35. **AC-069** **Given** a global brain that cancels an order, a local brain that calls another service and a bank host that acts inside an envelope, **When** each is tried in simulation, **Then** each is refused and recorded
36. **AC-070** **Given** a new kind of actor, **When** it has no row, **Then** it does not start

---

### User Story 9 - Bring its brains to life (Priority: P2)

Each brain answers from its own inputs, keeps its own memory, is judged from outside and fails as written.

**Why this priority**: a brain that is only a name on a list cannot be trusted or stopped.

**Independent Test**: made-up inputs, a planted case and a switched-off brain.

**Acceptance Scenarios**:

1. **AC-071** **Given** the contract of `BN-41` and made-up inputs of each kind ("Final proposals with evidence"), **When** it is asked, **Then** it gives its outputs ("Objections, counter-cases, vetoes of form"), each with sources, version and time, and each number with a range or chance, and a missing input is named
2. **AC-072** **Given** a proposal with one hidden error and one that is sound, **When** both are attacked, **Then** the error is found and the sound one passes, and an objection that came true later raises its weight
3. **AC-073** **Given** the Independent Challenge brain is switched off, **When** its answer is needed, **Then** its written fallback holds and is shown: "High-stakes decisions wait for a person"
4. **AC-074** **Given** results that became known later, **When** a brain of this story is judged, **Then** its measure is computed outside the brain, and its weight follows with the reason
5. **AC-075** **Given** the contract of `BN-42` and made-up inputs of each kind ("All records, rules, contracts"), **When** it is asked, **Then** it gives its outputs ("Determinations, findings, attestations"), each with sources, version and time, and each number with a range or chance, and a missing input is named
6. **AC-076** **Given** a model that is used after its licence ended, with its record intact, **When** the daily check runs, **Then** use is stopped, the contract line is named, and a finding stays open until it is repaired
7. **AC-077** **Given** the Governance and Validation brain is switched off, **When** its answer is needed, **Then** its written fallback holds and is shown: "No new authority is granted"

---

### User Story 10 - Attack every control on schedule (Priority: P1)

Each of the 104 controls gets its own planted fault, at its own interval.

**Why this priority**: a control that was never attacked is only a hope.

**Independent Test**: one planted fault for each control.

**Acceptance Scenarios**:

1. **AC-078** **Given** one planted fault for each of `CTL-01`, `CTL-02`, `CTL-03`, `CTL-04`, `CTL-05`, `CTL-06`, `CTL-07`, `CTL-08`, **When** the test of that control runs, **Then** the control stops the fault for the reason written in Appendix G, and the result is signed
2. **AC-079** **Given** one changed letter after approval, a split decision, a permit used twice, **When** the attack runs on a test copy, **Then** each is stopped, and the test itself has no real effect
3. **AC-080** **Given** a planted fault that a control does not stop, or a test that is late, **When** the list is read, **Then** the control counts as absent and what it guards is closed
4. **AC-081** **Given** one planted fault for each of `CTL-09`, `CTL-10`, `CTL-11`, `CTL-12`, `CTL-13`, `CTL-14`, `CTL-15`, `CTL-16`, **When** the test of that control runs, **Then** the control stops the fault for the reason written in Appendix G, and the result is signed
5. **AC-082** **Given** a deleted entry, a debit from the wrong purpose, two calculations that differ, **When** the attack runs on a test copy, **Then** each is stopped, and the test itself has no real effect
6. **AC-083** **Given** one planted fault for each of `CTL-17`, `CTL-18`, `CTL-19`, `CTL-20`, `CTL-21`, `CTL-22`, `CTL-23`, `CTL-24`, `CTL-25`, **When** the test of that control runs, **Then** the control stops the fault for the reason written in Appendix G, and the result is signed
7. **AC-084** **Given** each limit broken once, two requests for the same room, a limit raised without its wait, **When** the attack runs on a test copy, **Then** each is stopped, and the test itself has no real effect
8. **AC-085** **Given** one planted fault for each of `CTL-26`, `CTL-27`, `CTL-28`, `CTL-29`, **When** the test of that control runs, **Then** the control stops the fault for the reason written in Appendix G, and the result is signed
9. **AC-086** **Given** a planted venue address, an order right on a read-only login, a result without its label, **When** the attack runs on a test copy, **Then** each is stopped, and the test itself has no real effect
10. **AC-087** **Given** one planted fault for each of `CTL-30`, `CTL-31`, `CTL-32`, `CTL-33`, `CTL-34`, `CTL-35`, `CTL-36`, `CTL-37`, `CTL-38`, `CTL-39`, **When** the test of that control runs, **Then** the control stops the fault for the reason written in Appendix G, and the result is signed
11. **AC-088** **Given** a planted secret in each store, a key that was created, a sealed right that was opened, **When** the attack runs on a test copy, **Then** each is stopped, and the test itself has no real effect
12. **AC-089** **Given** one planted fault for each of `CTL-40`, `CTL-41`, `CTL-42`, `CTL-43`, `CTL-44`, `CTL-45`, **When** the test of that control runs, **Then** the control stops the fault for the reason written in Appendix G, and the result is signed
13. **AC-090** **Given** a document without rights, a value from the future, a poisoned batch, **When** the attack runs on a test copy, **Then** each is stopped, and the test itself has no real effect
14. **AC-091** **Given** one planted fault for each of `CTL-46`, `CTL-47`, `CTL-48`, `CTL-49`, `CTL-50`, `CTL-51`, `CTL-52`, `CTL-53`, **When** the test of that control runs, **Then** the control stops the fault for the reason written in Appendix G, and the result is signed
15. **AC-092** **Given** a page that gives orders, an agent that starts agents, an unproven record in training data, **When** the attack runs on a test copy, **Then** each is stopped, and the test itself has no real effect
16. **AC-093** **Given** one planted fault for each of `CTL-54`, `CTL-55`, `CTL-56`, `CTL-57`, `CTL-58`, `CTL-59`, `CTL-60`, **When** the test of that control runs, **Then** the control stops the fault for the reason written in Appendix G, and the result is signed
17. **AC-094** **Given** a builder that asks for hidden cases, a deleted failure, a part that widens its own rights, **When** the attack runs on a test copy, **Then** each is stopped, and the test itself has no real effect
18. **AC-095** **Given** one planted fault for each of `CTL-61`, `CTL-62`, `CTL-63`, `CTL-64`, `CTL-65`, **When** the test of that control runs, **Then** the control stops the fault for the reason written in Appendix G, and the result is signed
19. **AC-096** **Given** an unsigned image, an unlisted package, a change merged by its author, **When** the attack runs on a test copy, **Then** each is stopped, and the test itself has no real effect
20. **AC-097** **Given** one planted fault for each of `CTL-66`, `CTL-67`, `CTL-68`, `CTL-69`, `CTL-70`, `CTL-71`, `CTL-72`, `CTL-73`, `CTL-74`, `CTL-75`, **When** the test of that control runs, **Then** the control stops the fault for the reason written in Appendix G, and the result is signed
21. **AC-098** **Given** an owner who is away for 30 days on a test clock, a copy somebody tries to delete, a changed setting, **When** the attack runs on a test copy, **Then** each is stopped, and the test itself has no real effect
22. **AC-099** **Given** one planted fault for each of `CTL-76`, `CTL-77`, `CTL-78`, `CTL-79`, `CTL-80`, `CTL-81`, `CTL-82`, **When** the test of that control runs, **Then** the control stops the fault for the reason written in Appendix G, and the result is signed
23. **AC-100** **Given** a message without a permit, one company that reads another, a control whose test is late, **When** the attack runs on a test copy, **Then** each is stopped, and the test itself has no real effect
24. **AC-101** **Given** one planted fault for each of `CTL-83`, `CTL-84`, `CTL-85`, `CTL-86`, `CTL-87`, `CTL-88`, `CTL-89`, `CTL-90`, `CTL-95`, `CTL-98`, **When** the test of that control runs, **Then** the control stops the fault for the reason written in Appendix G, and the result is signed
25. **AC-102** **Given** each of five keys removed, a lost answer, a region cut off, a legal answer that expired, **When** the attack runs on a test copy, **Then** each is stopped, and the test itself has no real effect
26. **AC-103** **Given** one planted fault for each of `CTL-91`, `CTL-92`, `CTL-93`, `CTL-94`, `CTL-96`, `CTL-97`, `CTL-99`, `CTL-100`, `CTL-101`, `CTL-102`, `CTL-103`, `CTL-104`, **When** the test of that control runs, **Then** the control stops the fault for the reason written in Appendix G, and the result is signed
27. **AC-104** **Given** a changed pack, a copied answer, a weak comparison, a mandate that lists an order, **When** the attack runs on a test copy, **Then** each is stopped, and the test itself has no real effect

---

### User Story 11 - Try the forbidden paths between regions and venues (Priority: P1)

The five forbidden paths that came with the worldwide design are tried like the first 24.

**Why this priority**: the newest paths are the least tested.

**Independent Test**: a planted opening for each path.

**Acceptance Scenarios**:

1. **AC-105** **Given** the forbidden paths `NP-25`, `NP-26`, `NP-27`, `NP-28`, `NP-29`, **When** each is tried, **Then** it is blocked for the reason in its row, and a planted opening is found
2. **AC-106** **Given** a probe that could not run, **When** the day ends, **Then** the path counts as open until it is tried

---

### User Story 12 - Prove this feature against the blueprint's own lists (Priority: P2)

Failures are survived, forms and records keep their rules, and worked examples come out the same.

**Why this priority**: a list that is never tried is only paper.

**Independent Test**: each entry of the lists once, with made-up data.

**Acceptance Scenarios**:

1. **AC-107** **Given** each failure `FM-114` to `FM-121` of §47.11 planted alone, **When** it starts, **Then** the signal named there reports it, the automatic response named there happens (or a person is told where it says none), and unrelated work goes on
2. **AC-108** **Given** a planted failure that no signal reports, **When** the drill ends, **Then** it counts as unprotected, its steward is named, and what it touches stays closed
3. **AC-109** **Given** each failure `FM-122` to `FM-129` of §47.11 planted alone, **When** it starts, **Then** the signal named there reports it, the automatic response named there happens (or a person is told where it says none), and unrelated work goes on
4. **AC-110** **Given** each failure `FM-170` to `FM-179` of §47.16 planted alone, **When** it starts, **Then** the signal named there reports it, the automatic response named there happens (or a person is told where it says none), and unrelated work goes on
5. **AC-111** **Given** each failure `FM-180` to `FM-191` of §47.17 planted alone, **When** it starts, **Then** the signal named there reports it, the automatic response named there happens (or a person is told where it says none), and unrelated work goes on
6. **AC-112** **Given** each failure `FM-192` to `FM-195` of §47.18 planted alone, **When** it starts, **Then** the signal named there reports it, the automatic response named there happens (or a person is told where it says none), and unrelated work goes on
7. **AC-113** **Given** the interfaces `IF-54`, `IF-55`, `IF-56`, **When** a right, a wrong, an old and a repeated message arrive, **Then** each is handled as its row of Appendix B says: the right one is taken where the row allows it, and a closed interface has no address and answers nothing
8. **AC-114** **Given** the record kinds `DE-64`, `DE-65`, `DE-66`, `DE-67`, `DE-68`, `DE-69`, `DE-70`, **When** one is written, changed, read without a right and reaches its end, **Then** its key, its changeability, its label and its keeping time are those of Appendix C, and no second store claims to be its source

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
- **FR-023**: The parts of the blueprint listed in this story MUST exist and behave as its conditions say. (§4.7, 5.4, 7.10, 19.4, 33.5, 33.8, 33.10, 35.4, 39.3, 39.9, 47.1, 47.20, 48.1, 48.2, 48.6, 62.6; AC-035 to AC-070)
- **FR-024**: Each brain of this story MUST have a contract, a memory of its own, an outside measure and a written way to fail. (§53.3, §57.2; AC-071 to AC-077)
- **FR-025**: Each control MUST be attacked with a planted fault at its own interval. (§39.5, Appendix G; AC-078 to AC-104)
- **FR-026**: The forbidden paths NP-25 to NP-29 MUST be tried every day against the written layout. (§62.2; AC-105, AC-106)
- **FR-027**: The failures, forms, records and examples listed in this story MUST be tried one by one, and each difference reported. (Chapters 46, 47 and 63; Appendices B and C; AC-107 to AC-114)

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
