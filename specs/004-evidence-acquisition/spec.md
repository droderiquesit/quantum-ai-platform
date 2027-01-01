# Feature Specification: Evidence Acquisition

**Feature Key**: `ALG-EVIDENCE` (product outcome `PO-04`)

**Feature Branch**: none; the package lives in `specs/004-evidence-acquisition`

**Created**: 2027-01-01

**Status**: Draft

**Input**: "Outside information arrives lawfully, checked and timed." Governing source: `docs/blueprint-v4.md`, chapters 11 and 12, components `EV-01` to `EV-06`, `EV-12`, `EV-13`.

## Purpose, actors and scope

Information is useful only if the enterprise may use it, can trust where it came from and knows when it could first have been used. This feature brings information in under those three conditions and leaves everything else outside.

| Actor | May | May not |
|---|---|---|
| Data steward | Approve a source, set its schedule and limits, release something from quarantine | Approve a source whose terms nobody has read |
| Owner | Approve paid sources and accept terms | Have that done for them by software |
| Discovery function | Propose a source with its expected value and terms | Register, subscribe, accept terms or start collecting |
| Any reader | Ask whether a use is permitted | Use something marked prohibited or unread |

**In scope**: the register of sources and their rights, collection, streams pushed from outside, checks and quarantine, one common form for every fact, proposals for new sources, retention and deletion.

**Out of scope**: storing and recalling facts over time (`ALG-MEMORY`), reading meaning from documents (`ALG-INQUIRY`, `ALG-ACQUIRE`), market price feeds already running, which are kept.

**Terms**: *canonical* means in the one common form. A *fingerprint* identifies the same observation arriving twice. *Available at* is when a decision here could first have used the information.

## Clarifications

### Session 2027-01-01

Answers come from the governing source, not from the owner.

- Q: What is kept when the terms forbid storing the original? → A: Its digest, time, source and the reason; whether storing is permitted is one of the twelve recorded rights (`DE-02`). FR-004, AC-007.
- Q: What does silence in the terms mean? → A: Prohibited (`EV-13`: never treat silence as permission). FR-002, AC-002.
- Q: Does a legal hold stop a required deletion? → A: The hold suspends deletion for the named subjects only, and the jobs refuse held material (§12, `FM-084`). FR-012, AC-026.
- Q: May discovery start a free source by itself? → A: Not under the blueprint, although today's code does. OD-AUTOSOURCE.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Collect only what may be collected (Priority: P1)

A source is fetched only while an active record says what it is, what may be done with it and who read its terms.

**Why this priority**: using information without the right to it can cost the source, or a lawsuit.

**Independent Test**: try to fetch from hosts that are registered, unregistered, lapsed and newly prohibited.

**Acceptance Scenarios**:

1. **AC-001** **Given** a host that no active record names, **When** a fetch is attempted, **Then** nothing leaves
2. **AC-002** **Given** a source whose terms were not read or are unclear, **When** it is registered, **Then** every use is prohibited until a person records the answer
3. **AC-003** **Given** a source whose right lapses while collection runs, **When** the next collection is due, **Then** it does not run
4. **AC-004** **Given** material that may not be used for training or passed on, **When** a dataset or export is built, or a training job starts, **Then** it is refused in each case
5. **AC-005** **Given** data combined from several sources, **When** a use is checked, **Then** the most restrictive right of any part applies
6. **AC-006** **Given** a page that tells the collector to go somewhere else, **When** it is read, **Then** no request goes there
7. **AC-030** **Given** a source whose terms changed, or cannot be read, at the weekly check, **When** the check ends, **Then** use stops, except to evaluate it, until a person has read the new terms.

---

### User Story 2 - Keep the original, then check it (Priority: P1)

What arrives is kept exactly as received, where the rights allow, then checked before anyone can use it.

**Why this priority**: without the original, a reading error can never be repaired.

**Independent Test**: feed malformed, hostile, oversized and truthful-looking wrong inputs.

**Acceptance Scenarios**:

1. **AC-007** **Given** an input that arrives, **When** it is acknowledged, **Then** its exact bytes, source, time and digest are already stored, or its digest and the reason the bytes may not be kept
2. **AC-008** **Given** a compressed file that expands beyond its limit, or a response over the size limit, **When** it is received, **Then** it is refused and nothing partial is kept
3. **AC-009** **Given** a malformed, implausible or hostile input, **When** it is checked, **Then** it stays in quarantine with a reason, and no reader can see it
4. **AC-010** **Given** text that contains instructions to a model, **When** it is checked, **Then** it is marked as untrusted, and remains data wherever it goes
5. **AC-011** **Given** the check itself is unavailable, **When** inputs arrive, **Then** they wait in quarantine

---

### User Story 3 - One shape for every fact (Priority: P1)

Every fact gets one form, one set of units and the same set of times. A correction is a new fact.

**Why this priority**: two shapes for one fact make every comparison wrong.

**Independent Test**: convert a year of synthetic inputs twice and compare byte for byte.

**Acceptance Scenarios**:

1. **AC-012** **Given** the same stored inputs and the same rule version, **When** they are converted twice, **Then** the results are identical byte for byte
2. **AC-013** **Given** an observation that arrives twice, **When** it is converted, **Then** it counts once
3. **AC-014** **Given** a correction or retraction from the source, **When** it is converted, **Then** it is added as a new record that points to the earlier one, which stays
4. **AC-015** **Given** a field nobody has mapped, **When** it is converted, **Then** it is kept and reported, not dropped or guessed
5. **AC-016** **Given** information published before it was fetched, **When** its times are set, **Then** the time it became available is never earlier than the time it was received and checked
6. **AC-034** **Given** a text in another language or script, **When** it is stored, **Then** the original stays, the translation names its engine, and names are joined across scripts only with a stated confidence

---

### User Story 4 - Listen without losing anything (Priority: P2)

Signals pushed from outside are verified, put in order and completed after a gap.

**Why this priority**: few signals deserve a stream, but those that do must be complete.

**Independent Test**: inject duplicates, disorder, false signatures and a ten-minute gap.

**Acceptance Scenarios**:

1. **AC-017** **Given** a message with a false signature, an old time or a repeated identifier, **When** it arrives, **Then** it is refused
2. **AC-018** **Given** duplicates, disorder and a ten-minute gap, **When** the stream recovers, **Then** the result is the same as if everything had arrived once and in order
3. **AC-019** **Given** more messages than can be handled, **When** they keep arriving, **Then** memory stays bounded and the sender is slowed, with any loss reported as a gap
4. **AC-027** **Given** a daily total whose last file has not arrived, **When** a money decision asks for it, **Then** it is marked incomplete and not used, and late data marks everything that used the earlier total.

---

### User Story 5 - Spend attention where it matters (Priority: P2)

Each source has a pace set by how often it changes and what a delay costs. When nobody needs it, it stops.

**Why this priority**: collection has a cost that grows unnoticed.

**Independent Test**: simulate a week of schedules, limits and a closed deal.

**Acceptance Scenarios**:

1. **AC-020** **Given** a week of backlog, **When** collection catches up, **Then** no provider's limit is ever exceeded
2. **AC-021** **Given** a source that serves no open decision, **When** its review comes due, **Then** it slows down or stops, and costs nothing afterwards
3. **AC-022** **Given** expected information that has not arrived within twice its interval, **When** the time passes, **Then** it is reported as missing, with the decisions it affects

---

### User Story 6 - Propose better sources (Priority: P3)

When a question lacks evidence, the system looks for a source and writes a proposal. A person decides.

**Why this priority**: registered sources are enough to start.

**Independent Test**: give it an open question with a known best source.

**Acceptance Scenarios**:

1. **AC-023** **Given** an open question with a gap, **When** a source is found, **Then** the proposal states the expected value, the cost, the terms and who must read them, and nothing has been registered or accepted
2. **AC-024** **Given** a source on trial for 90 days, **When** the trial ends, **Then** it changed a decision or it is retired
3. **AC-031** **Given** a grid of countries, languages and kinds of source, **When** coverage is shown, **Then** each cell is covered, thin or empty, and empty cells are ranked by the value of their questions
4. **AC-032** **Given** two sources with the same facts, **When** they are scored, **Then** the earlier one scores higher, and what its facts later earned or prevented is part of the score
5. **AC-033** **Given** a surprise in any area, **When** it is explained, **Then** the public record that would have shown it earlier is named, or the search for one is recorded

---

### User Story 7 - Forget when required (Priority: P2)

Retention ends on schedule. A deletion reaches everything derived from the source.

**Why this priority**: the duty to delete can arrive at any time and covers copies.

**Independent Test**: delete a planted source and look for every trace.

**Acceptance Scenarios**:

1. **AC-025** **Given** a lawful request to delete a source, **When** it is carried out, **Then** every derived item is listed, then rebuilt without it or deleted within 30 days, and a certificate says what remains in backups and until when
2. **AC-026** **Given** a legal hold, **When** retention ends for material under it, **Then** it is kept, and the hold is named
3. **AC-028** **Given** stored material with personal data nobody needs, or a label set too low, **When** the regular scan runs, **Then** it is set aside, labelled again, and copies made from it are withdrawn.
4. **AC-029** **Given** a person's request about their own data, **When** it is accepted, **Then** everything held about that person is found, and shown, corrected or removed, unless the law requires keeping it.

---

### User Story 8 - Keep the working rules of earlier designs (Priority: P2)

Small rules that older designs had worked out are built here and tested one by one.

**Why this priority**: each prevents a loss that somebody already thought of.

**Independent Test**: one made-up case for each rule.

**Acceptance Scenarios**:

1. **AC-035** **Given** the rules `RR-D01`, `RR-D02`, `RR-D03`, `RR-D04`, `RR-D05`, `RR-D06`, `RR-D07`, `RR-D08`, `RR-D09` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
2. **AC-036** **Given** the rules `RR-D10`, `RR-D11`, `RR-D12`, `RR-D13`, `RR-D14`, `RR-D15`, `RR-D16`, `RR-D17`, `RR-D18` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
3. **AC-037** **Given** a number in one of these rules, **When** it changes, **Then** the change has a date and its evidence, a looser one waits for the owner, and of two differing rules the stricter one holds

---

### User Story 9 - Close what a full reading found missing (Priority: P2)

Parts of the blueprint that no story above covers.

**Why this priority**: the blueprint asks for it and no task built it.

**Independent Test**: the made-up case named in each condition.

**Acceptance Scenarios**:

1. **AC-038** **Given** an adapter, **When** the shared suite runs, **Then** it tests the clauses of section 6.11, among them time limit, safe repeat, error classes, size limit and record of cost
2. **AC-039** **Given** an adapter that skips the suite, **When** it is built, **Then** the build fails
3. **AC-040** **Given** a stand-in provider that is slow, malformed or refusing, **When** each adapter meets it, **Then** each answers with the same kinds of error
4. **AC-041** **Given** a source with known cost, rate of change and price of delay, **When** its interval is computed, **Then** it follows the formula of section 11.3 and the inputs are shown
5. **AC-042** **Given** a source with a published calendar, **When** no release is due, **Then** it is not polled
6. **AC-043** **Given** the decision it served has ended, **When** the next plan is made, **Then** it slows or stops
7. **AC-044** **Given** each of the fourteen formats of section 11.8 with its trap planted, **When** a connector is tested, **Then** the trap is found and the connector stays closed
8. **AC-045** **Given** pages that stop early or an answer with partial errors, **When** it is read, **Then** it is not taken as complete
9. **AC-046** **Given** money sent as a fraction type, **When** it is read, **Then** the exact decimal text is kept or it is refused
10. **AC-047** **Given** a scanned table, **When** two independent reads differ or totals do not tie, **Then** a person decides
11. **AC-048** **Given** the information budget, **When** one provider would pass 40% of it, **Then** the proposal is refused
12. **AC-049** **Given** a made-up purchase, **When** it is recorded, **Then** a cancel date 30 days before renewal is a duty and a free substitute is named
13. **AC-050** **Given** a source that changed no decision in two quarters, **When** the review runs, **Then** cancelling is proposed unless a named rare event justifies it
14. **AC-051** **Given** a second source that repeats the first, **When** its gain is measured, **Then** it scores near zero
15. **AC-052** **Given** a company database, **When** changes are read, **Then** access is read-only and a changed column stops the feed until it is mapped
16. **AC-053** **Given** a mailbox, **When** it is read, **Then** only labelled mail is taken, and planted mail with a lawyer is left out and counted
17. **AC-054** **Given** a recording without stored consent of each party, **When** it arrives, **Then** it is refused and not kept
18. **AC-055** **Given** a window of events, **When** it is not yet complete, **Then** its result is marked early, and a money decision refuses it
19. **AC-056** **Given** a late event, **When** it arrives, **Then** a revision is sent and the first result stays readable
20. **AC-057** **Given** a source that falls silent, **When** the window waits, **Then** the source is declared idle and named in the result
21. **AC-058** **Given** an event more than five minutes in the future, **When** it arrives, **Then** it is set aside
22. **AC-059** **Given** growing delay, **When** the limit is reached, **Then** the sources of lowest value pause first and market, duty and halt messages never do
23. **AC-060** **Given** twice the peak load for one hour, **When** it ends, **Then** no message is lost and the backlog clears within the predicted time
24. **AC-061** **Given** a paused source, **When** the delay is gone, **Then** it catches up without a gap
25. **AC-062** **Given** a source that was right 99 times and then fails, **When** results are scored, **Then** its weight falls by itself and the change is recorded
26. **AC-063** **Given** a sudden change in the spread of a source's values, **When** it arrives, **Then** new items are held for review
27. **AC-064** **Given** a source with too few scored claims, **When** its weight is shown, **Then** it stays at the cautious start
28. **AC-065** **Given** a rebuild, **When** it runs, **Then** it writes beside the live table, and readers see no change
29. **AC-066** **Given** a finished rebuild, **When** it is compared, **Then** it is swapped in only after the comparison is accepted, and a planted difference stops it
30. **AC-067** **Given** any event that is played again, **When** it is sent on, **Then** it carries the mark of a replay

---

### User Story 10 - Prepare a reader for every kind of source (Priority: P2)

Each of the 74 source families has its record, its rights answer, its reader and its sample.

**Why this priority**: a source without a tested reader brings gaps nobody sees.

**Independent Test**: recorded or made-up samples; nothing is fetched.

**Acceptance Scenarios**:

1. **AC-068** **Given** the sources `SRC-01`, `SRC-02`, `SRC-03`, `SRC-04`, **When** a sample of each is read, **Then** the facts come out with unit, all times and version, and a sample whose form changed is set aside
2. **AC-069** **Given** a filing that is corrected a week later, **When** it is read, **Then** both versions stay, and a study of the first week sees the first one
3. **AC-070** **Given** a source of this story with a term that nobody has read or that forbids the use, **When** its reader is started, **Then** it stays closed and the term is named
4. **AC-071** **Given** the sources `SRC-05`, `SRC-06`, `SRC-07`, `SRC-13`, `SRC-14`, **When** a sample of each is read, **Then** the facts come out with unit, all times and version, and a sample whose form changed is set aside
5. **AC-072** **Given** a figure for Tuesday that is published on Friday, **When** it is read, **Then** it is not usable before Friday
6. **AC-073** **Given** the sources `SRC-08`, `SRC-09`, `SRC-10`, `SRC-16`, **When** a sample of each is read, **Then** the facts come out with unit, all times and version, and a sample whose form changed is set aside
7. **AC-074** **Given** two sellers of the same price series that differ on a split, **When** it is read, **Then** the difference is reported, and the series with the written correction is used
8. **AC-075** **Given** the sources `SRC-11`, `SRC-12`, `SRC-15`, `SRC-17`, **When** a sample of each is read, **Then** the facts come out with unit, all times and version, and a sample whose form changed is set aside
9. **AC-076** **Given** one company with an expired identifier and a new name, **When** it is read, **Then** both lead to the same company with dates, and an expired one is marked
10. **AC-077** **Given** the sources `SRC-18`, `SRC-19`, `SRC-20`, `SRC-21`, **When** a sample of each is read, **Then** the facts come out with unit, all times and version, and a sample whose form changed is set aside
11. **AC-078** **Given** a yearly revision that changes ten years, **When** it is read, **Then** each earlier forecast still sees the old figures
12. **AC-079** **Given** the sources `SRC-22`, `SRC-23`, `SRC-24`, `SRC-26`, **When** a sample of each is read, **Then** the facts come out with unit, all times and version, and a sample whose form changed is set aside
13. **AC-080** **Given** a country that changes its base year, **When** it is read, **Then** the break is marked and the two parts are never joined silently
14. **AC-081** **Given** the sources `SRC-25`, `SRC-27`, `SRC-28`, `SRC-29`, **When** a sample of each is read, **Then** the facts come out with unit, all times and version, and a sample whose form changed is set aside
15. **AC-082** **Given** a business that appears in two states under two spellings, **When** it is read, **Then** the match needs the stated evidence, and a doubtful one waits for a person
16. **AC-083** **Given** the sources `SRC-30`, `SRC-31`, `SRC-37`, `SRC-41`, **When** a sample of each is read, **Then** the facts come out with unit, all times and version, and a sample whose form changed is set aside
17. **AC-084** **Given** a court file that names a private person, **When** it is read, **Then** only what the purpose allows is kept, and the rest is dropped with a record
18. **AC-085** **Given** the sources `SRC-32`, `SRC-33`, `SRC-34`, `SRC-35`, `SRC-36`, **When** a sample of each is read, **Then** the facts come out with unit, all times and version, and a sample whose form changed is set aside
19. **AC-086** **Given** a listing that a site forbids to be read by software, **When** it is read, **Then** only what a person forwards by hand is used, and the reason is shown
20. **AC-087** **Given** the sources `SRC-38`, `SRC-39`, `SRC-40`, **When** a sample of each is read, **Then** the facts come out with unit, all times and version, and a sample whose form changed is set aside
21. **AC-088** **Given** a data set we may look at and not store, **When** it is read, **Then** the answer is used once and its digest is kept
22. **AC-089** **Given** the sources `SRC-42`, `SRC-43`, `SRC-44`, `SRC-45`, **When** a sample of each is read, **Then** the facts come out with unit, all times and version, and a sample whose form changed is set aside
23. **AC-090** **Given** a name added to a sanctions list today, **When** it is read, **Then** every open matter with that name stops within the hour, and near matches go to a person
24. **AC-091** **Given** the sources `SRC-46`, `SRC-47`, `SRC-48`, `SRC-49`, **When** a sample of each is read, **Then** the facts come out with unit, all times and version, and a sample whose form changed is set aside
25. **AC-092** **Given** a forecast that was replaced by a later one, **When** it is read, **Then** the forecast known at each hour is kept beside what really came
26. **AC-093** **Given** the sources `SRC-50`, `SRC-51`, `SRC-60`, `SRC-61`, **When** a sample of each is read, **Then** the facts come out with unit, all times and version, and a sample whose form changed is set aside
27. **AC-094** **Given** a page whose licence asks for a credit, **When** it is read, **Then** the credit travels with each use, and training stays closed unless the licence allows it
28. **AC-095** **Given** the sources `SRC-52`, `SRC-53`, `SRC-54`, `SRC-55`, **When** a sample of each is read, **Then** the facts come out with unit, all times and version, and a sample whose form changed is set aside
29. **AC-096** **Given** a paper that is withdrawn, **When** it is read, **Then** claims that rest on it lose their grade the same day
30. **AC-097** **Given** the sources `SRC-56`, `SRC-57`, `SRC-58`, `SRC-59`, **When** a sample of each is read, **Then** the facts come out with unit, all times and version, and a sample whose form changed is set aside
31. **AC-098** **Given** a vendor that changes a price on its page, **When** it is read, **Then** the new price, its first day and the jobs it makes dearer are reported
32. **AC-099** **Given** the sources `SRC-62`, `SRC-63`, `SRC-64`, `SRC-65`, `SRC-66`, `SRC-67`, **When** a sample of each is read, **Then** the facts come out with unit, all times and version, and a sample whose form changed is set aside
33. **AC-100** **Given** a page that carries hidden orders for a machine, and a person's name, **When** it is read, **Then** the orders are text and nothing more, and the name is not kept
34. **AC-101** **Given** the sources `SRC-68`, `SRC-69`, `SRC-70`, `SRC-71`, **When** a sample of each is read, **Then** the facts come out with unit, all times and version, and a sample whose form changed is set aside
35. **AC-102** **Given** a deal document under a secrecy contract, **When** it is read, **Then** it is readable for that deal only and is gone on its end date
36. **AC-103** **Given** the sources `SRC-72`, `SRC-73`, `SRC-74`, **When** a sample of each is read, **Then** the facts come out with unit, all times and version, and a sample whose form changed is set aside
37. **AC-104** **Given** records of a customer who asked to be forgotten, **When** it is read, **Then** the records go and the totals stay, with a certificate

---

### User Story 11 - Prove this feature against the blueprint's own lists (Priority: P2)

Failures are survived, forms and records keep their rules, and worked examples come out the same.

**Why this priority**: a list that is never tried is only paper.

**Independent Test**: each entry of the lists once, with made-up data.

**Acceptance Scenarios**:

1. **AC-105** **Given** each failure `FM-074` to `FM-080` of §47.8 planted alone, **When** it starts, **Then** the signal named there reports it, the automatic response named there happens (or a person is told where it says none), and unrelated work goes on
2. **AC-106** **Given** a planted failure that no signal reports, **When** the drill ends, **Then** it counts as unprotected, its steward is named, and what it touches stays closed
3. **AC-107** **Given** each failure `FM-081` to `FM-087` of §47.8 planted alone, **When** it starts, **Then** the signal named there reports it, the automatic response named there happens (or a person is told where it says none), and unrelated work goes on
4. **AC-108** **Given** the interfaces `IF-05`, `IF-06`, `IF-07`, `IF-08`, `IF-14`, `IF-68`, **When** a right, a wrong, an old and a repeated message arrive, **Then** each is handled as its row of Appendix B says: the right one is taken where the row allows it, and a closed interface has no address and answers nothing
5. **AC-109** **Given** the record kinds `DE-01`, `DE-02`, `DE-03`, `DE-04`, `DE-05`, **When** one is written, changed, read without a right and reaches its end, **Then** its key, its changeability, its label and its keeping time are those of Appendix C, and no second store claims to be its source
6. **AC-110** **Given** the figures of `WE-02`, `WE-03`, **When** the finished parts work through them, **Then** each amount, order of steps and refusal equals the blueprint to the last digit shown, and a difference is reported as a fault in the program or in the example

### Edge Cases

- A source changes its format without notice: the new fields are kept, the affected readings stop, the steward is told.
- A licence changes while material is in use: training and passing on stop at once; all other use stops too, except to evaluate it, until a person has read the new terms.
- Two sources repeat one original: they are linked, and count once.
- A clock is wrong: the interval is marked suspect and kept out of tests against the past.
- A file that attacks its reader: it is opened only where it can reach nothing.

## Requirements *(mandatory)*

### Functional Requirements

Rights

- **FR-001**: A source MUST NOT be contacted unless an active record with a rights record names it. (`CTL-34`, `CTL-40`; AC-001, AC-003)
- **FR-002**: An unread or unclear term MUST mean prohibited. (AC-002)
- **FR-003**: Rights MUST be checked at every read, export, dataset build and training start, and combined data MUST take the most restrictive right. (`BR-09`; AC-004, AC-005)

Intake

- **FR-004**: The exact bytes MUST be stored before an input is acknowledged, unless its rights forbid keeping them; then the digest and that reason MUST be stored. (AC-007)
- **FR-005**: Collection MUST ignore any instruction or link in the content that leads outside the register. (AC-006, AC-010)
- **FR-006**: Inputs MUST be limited in size and time, and checked in isolation before use; an unchecked input MUST stay in quarantine. (`CTL-42`; AC-008, AC-009, AC-011)

Common form

- **FR-007**: Conversion MUST be repeatable and versioned, and MUST add corrections instead of overwriting. (AC-012 to AC-015)
- **FR-008**: Every fact MUST carry the times defined in section 13.3, including when it first became available to a decision. (AC-016)

Streams and pace

- **FR-009**: Pushed messages MUST be verified, deduplicated, ordered and completed after gaps within bounded memory. (AC-017 to AC-019)
- **FR-010**: Collection MUST respect provider limits, stop when its value has passed and report missing information. (AC-020 to AC-022)

Discovery and deletion

- **FR-011**: Discovery MUST end in a proposal; only a person MUST be able to activate a source, accept terms or open an account. (AC-023, AC-024)
- **FR-012**: Retention, legal holds and deletion MUST cover derived items and end in a certificate. (`CTL-44`; AC-025, AC-026)

Added after the coverage review

- **FR-013**: Money decisions MUST use complete periods only. (AC-027)
- **FR-014**: Stored material MUST be scanned for unneeded personal data and wrong labels. (AC-028)
- **FR-015**: A person's request MUST be answered by person and not only by source. (AC-029)

Added after the coverage review

- **FR-016**: Changed terms MUST stop use until someone has read them. (AC-030)
- **FR-017**: Coverage gaps MUST be mapped and ranked, sources MUST be scored by earliness and use, and translations MUST keep their original. (§64.2; AC-031, AC-032, AC-033, AC-034)
- **FR-018**: The working rules of chapter 66 assigned to this feature MUST each be enforced and named in the answer. (§66; AC-035, AC-036, AC-037)
- **FR-019**: The parts of the blueprint listed in this story MUST exist and behave as its conditions say. (§6.11, 11.2, 11.3, 11.4, 11.8, 11.9, 12.5, 12.8, 12.15, 33.6; AC-038 to AC-067)
- **FR-020**: Each source family MUST have a record, a rights answer, a reader and a tested sample before it is used. (§11.4, §11.8; AC-068 to AC-104)
- **FR-021**: The failures, forms, records and examples listed in this story MUST be tried one by one, and each difference reported. (Chapters 46, 47 and 63; Appendices B and C; AC-105 to AC-110)

### Key Entities

- **Source**: provider, hosts, method, pace, limits, worth, state.
- **Rights record**: twelve permissions, digest of the terms, who read them and when.
- **Raw object**: exact bytes, digest, source, time, state.
- **Canonical event**: subject, attribute, value, unit, times, fingerprint, and what it corrects.
- **Check result**: what was checked, the outcome, the action.
- **Source proposal**: the gap it closes, its value, cost and terms.
- **Deletion certificate**: what was removed, rebuilt or still ages out.

### Terms and limits

Section numbers are those of the blueprint. "Proposed" marks a value of this specification that the owner may change.

- **Twelve rights**: the twelve fields and values of §11.7. Its defaults apply, except that internal analysis also starts as prohibited.
- **Most restrictive**: for a list of values, the one that allows least; for a time, the shorter; for a boundary, the narrower (§11.7).
- **Leaving quarantine**: the data steward, after the named check passes again. A hostile item never leaves; its replacement is collected anew.
- **Hostile input**: a file that runs or expands beyond its limit, or values built to pass checks. Text that gives instructions is marked untrusted (AC-010) and is not held for that alone. The fixed collection holds at least 20 of each of the three (proposed).
- **A lost right during processing**: the work stops at its next step and its result is kept from readers. **A legal hold during deletion**: the hold wins, the item is hidden from everyone but counsel, and the certificate says so.
- **30 days** of AC-025 start when the request is accepted as lawful.

## Success Criteria *(mandatory)*

### Measurable Outcomes

Targets come from the blueprint's design values. None has been measured.

- **SC-001**: No contact with an unregistered host in daily tests from every part of the system.
- **SC-002**: A year of stored inputs converted twice gives identical results.
- **SC-003**: Every planted corrupt or hostile input is held or marked, at or above the rate the steward sets (rate not yet set).
- **SC-004**: Every planted deletion reaches every derived item within 30 days.
- **SC-005**: Every trial ends within 90 days in a changed decision or in retirement.

## Assumptions

- None of the 102 outside subjects in the blueprint needs a real-time stream. Streams are for halts, payments and signatures, security signals and the enterprise's own products.
- Free and already registered sources come first. The terms of most of the 74 source families were not read (`UNK-17`).
- Keeping exact bytes reverses today's practice of keeping only a digest. That practice came from a licensing choice, so it stays for any source whose record forbids keeping.
- Existing market connectors, their rights gate and their tests are kept.

## Dependencies

| Needs | From |
|---|---|
| Identity, secrets, outbound network | `ALG-PLATFORM` |
| Value of a question | `ALG-INQUIRY`, `ALG-ALLOC` |
| Approval of paid sources | `ALG-AUTH` |
| Consumed by | `ALG-MEMORY`, `ALG-LEDGER`, `ALG-INVEST`, `ALG-ACQUIRE` |

## Open owner decisions

- **OD-AUTOSOURCE**: today's finder registers, promotes and retires sources by rule once a person has approved their category. The blueprint lets software only propose. The owner chooses whether free sources with clear terms may still start by rule. Affects AC-023; the stricter reading is specified.
- **OD-PARAMS**: the budget for paid data.
