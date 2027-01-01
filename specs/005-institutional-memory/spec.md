# Feature Specification: Institutional Memory

**Feature Key**: `ALG-MEMORY` (product outcome `PO-05`)

**Feature Branch**: none; the package lives in `specs/005-institutional-memory`

**Created**: 2027-01-01

**Status**: Draft

**Input**: "What was known, and when, can be recalled with provenance." Governing source: `docs/blueprint-v4.md`, chapters 13 and 14, section 45.4, components `EV-07` to `EV-11`, `EV-14`.

## Purpose, actors and scope

The owner can ask what the enterprise knew on any past day and get exactly that. Anyone can follow a figure back to its source. The enterprise remembers what helped and what failed, and can forget completely when it must.

| Actor | May | May not |
|---|---|---|
| Researcher or component | Ask for facts as of a time, with a stated purpose | Choose a hidden later version, or read another company's data |
| Data steward | Confirm an uncertain match, undo a merge, retire a dataset | Change a recorded observation |
| Owner | See what was known when a decision was made | Alter it afterwards |
| Model or agent | Receive passages with their sources, propose a memory | Write memory from retrieved text, or turn its own opinion into evidence |

**In scope**: facts over time, point-in-time inputs for study and decision, entities and relations, memories of fifteen kinds, search, lineage and dataset versions.

**Out of scope**: collecting and converting information (`ALG-EVIDENCE`), judging how strong a claim is (`ALG-BELIEF`), the backups themselves (`ALG-PLATFORM`).

**Terms**: *as of* a time means using only what was available then. An *edge* is a dated, sourced relation between two things. *Lineage* is the record of what was derived from what.

## Clarifications

### Session 2027-01-01

Answers come from the governing source, not from the owner.

- Q: What does a past question return after a lawful deletion? → A: A marker that a fact existed and was removed, for every time asked (§45.4). FR-001, and the only exception to AC-004.
- Q: Which three readings of the past exist? → A: What was believed here, what the source had published, and what is best known now (§13.3). AC-001 to AC-003.
- Q: Who sets the joining time of a study? → A: The service, never the caller (`CTL-41`). FR-004, AC-008.
- Q: Can an automatic match decide a question of money, sanctions, title or identity? → A: No. An official identifier or a person is needed (§14.3). FR-009, AC-018.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - The past stays as it was seen (Priority: P1)

A later correction never changes an earlier answer.

**Why this priority**: every test against the past, and every review of a decision, depends on it.

**Independent Test**: replay the worked history of section 13.3 with its three questions.

**Acceptance Scenarios**:

1. **AC-001** **Given** a figure misread in April, corrected in June and restated by its source in August, **When** someone asks what was believed on 1 May, **Then** the misread figure is returned, marked as later corrected
2. **AC-002** **Given** the same history, **When** someone asks what the source said on 1 May, **Then** the figure the source had published then is returned
3. **AC-003** **Given** the same history, **When** someone asks what is best known today, **Then** the restated figure is returned
4. **AC-004** **Given** a question about any past instant, **When** it is asked today and again after new corrections, **Then** both answers are identical
5. **AC-005** **Given** history longer than the working window, **When** an old instant is asked, **Then** the answer comes from the full record, or is refused as not available; it is never silently the nearest one
6. **AC-006** **Given** a question with no time or purpose, **When** it is asked, **Then** it is refused

---

### User Story 2 - Study without seeing the future (Priority: P1)

Study and daily use get the same numbers, and neither can look ahead.

**Why this priority**: a leak makes a worthless method look brilliant.

**Independent Test**: plant a leak along each of the fourteen routes in section 13.4.

**Acceptance Scenarios**:

1. **AC-007** **Given** a value planted after the decision time, on any of the fourteen routes, **When** a study runs, **Then** it is caught and the study is stopped
2. **AC-008** **Given** a caller that supplies its own later time for joining facts, **When** it asks, **Then** it is refused
3. **AC-009** **Given** one definition computed for study and for daily use, **When** the results are compared, **Then** they agree within the stated tolerance
4. **AC-010** **Given** a missing value, **When** it is returned, **Then** it is missing with one of four reasons, never zero; an estimate is a separate field marked as such
5. **AC-011** **Given** a changed definition, **When** it is used, **Then** it has a new version and the old results keep the old one

---

### User Story 3 - Follow any figure to its source (Priority: P1)

From a reported figure the original is at most three steps away. From a bad source, everything it touched can be listed.

**Why this priority**: trust comes from being able to check.

**Independent Test**: pick random figures and walk back.

**Acceptance Scenarios**:

1. **AC-012** **Given** any reported figure, **When** its origin is asked, **Then** the original object, or its digest where the original may not be kept, is reached in three steps or fewer
2. **AC-013** **Given** a source found to be wrong, **When** its effects are asked, **Then** every derived fact, input, memory and dataset is listed
3. **AC-014** **Given** a job that cannot record what it derived, **When** it finishes, **Then** its output is refused
4. **AC-015** **Given** a dataset, **When** it is used, **Then** it has an owner, a version, a list of contents and a rights summary, and never changes

---

### User Story 4 - The same thing, recognized and separable (Priority: P2)

Records about one real thing are joined when the evidence is strong, and can be taken apart again.

**Why this priority**: a wrong merge gives one company another's lawsuits.

**Independent Test**: use 500 labelled pairs and twenty ownership structures.

**Acceptance Scenarios**:

1. **AC-016** **Given** two records with the same name and town only, **When** they are compared, **Then** they stay apart, linked as a possible match
2. **AC-017** **Given** evidence between 60% and 99%, **When** it is scored, **Then** a person or second source decides
3. **AC-018** **Given** a question of money, sanctions, title or identity, **When** a probable match exists, **Then** it does not suffice; an official identifier or a person is needed
4. **AC-019** **Given** a merge that proves wrong, **When** it is undone, **Then** both records return, and every fact, input and decision that relied on the merge is listed
5. **AC-020** **Given** a relation without a source, **When** it is written, **Then** it is refused
6. **AC-021** **Given** two sources that disagree, **When** both are recorded, **Then** both stay, joined as contradicting

---

### User Story 5 - Remember what helps, and what failed (Priority: P2)

A memory has a source, a strength and an end. Failures and warnings do not fade.

**Why this priority**: memory improves decisions only when it is selective.

**Independent Test**: plant lessons, false sources and old failures.

**Acceptance Scenarios**:

1. **AC-022** **Given** a memory whose only source is a model's opinion, **When** it is written, **Then** it is refused
2. **AC-023** **Given** retrieved text that says to remember something, **When** it is read, **Then** nothing is written
3. **AC-024** **Given** a memory that is often recalled and seldom helps, **When** its strength is reviewed, **Then** it weakens
4. **AC-025** **Given** a proposal like one that failed before, **When** it is prepared, **Then** the earlier failure is attached with the question of what is different now
5. **AC-026** **Given** a planted false source that spread for a day, **When** it is removed, **Then** everything derived from it is gone

---

### User Story 6 - Find the passage that settles it (Priority: P2)

Search returns exact passages the reader may see, and says what it did not find.

**Why this priority**: answers are only as good as what was read.

**Independent Test**: use a benchmark of questions with known passages, across two companies.

**Acceptance Scenarios**:

1. **AC-027** **Given** material the reader may not see, **When** a search runs, **Then** it is absent from results, counts and messages
2. **AC-028** **Given** the benchmark, **When** it runs, **Then** at least 90% of the right passages are within the first 20, reported by kind of question
3. **AC-029** **Given** a material question, **When** it is searched, **Then** a second search looks for contrary evidence
4. **AC-030** **Given** search by meaning is unavailable, **When** a question is asked, **Then** word search answers, and the reply says so and limits its confidence
5. **AC-031** **Given** a search index built with another version of the meaning model than the question uses, **When** a search runs, **Then** search by meaning is refused, the mismatch is named, and word search answers as in AC-030.

---

### User Story 7 - Keep the working rules of earlier designs (Priority: P2)

Small rules that older designs had worked out are built here and tested one by one.

**Why this priority**: each prevents a loss that somebody already thought of.

**Independent Test**: one made-up case for each rule.

**Acceptance Scenarios**:

1. **AC-032** **Given** the rules `RR-L23`, `RR-L24` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
2. **AC-033** **Given** a number in one of these rules, **When** it changes, **Then** the change has a date and its evidence, a looser one waits for the owner, and of two differing rules the stricter one holds

---

### User Story 8 - Close what a full reading found missing (Priority: P2)

Parts of the blueprint that no story above covers.

**Why this priority**: the blueprint asks for it and no task built it.

**Independent Test**: the made-up case named in each condition.

**Acceptance Scenarios**:

1. **AC-034** **Given** a day, **When** the check runs, **Then** a sample of stored inputs is computed again from the raw data
2. **AC-035** **Given** a planted difference, **When** it is found, **Then** the input is withdrawn and its users are told
3. **AC-036** **Given** a table that fails its quality rules, **When** it is read, **Then** the last good version is served with a notice
4. **AC-037** **Given** any table, **When** it is opened, **Then** its quality measures of section 13.6 are shown
5. **AC-038** **Given** a deleted subject and an older copy, **When** the copy is restored, **Then** the subject is removed before the first read
6. **AC-039** **Given** the list of deletions is missing, **When** a restore is tried, **Then** the data stays closed
7. **AC-040** **Given** each class of data, **When** its keeping period ends, **Then** it is removed or its hold is named
8. **AC-041** **Given** a planted subject, **When** all stores are searched after deletion, **Then** it is found nowhere
9. **AC-042** **Given** past decisions set aside, **When** they are made with and without memory, **Then** the difference and its range are shown
10. **AC-043** **Given** a summary built from episodes, **When** it is renewed, **Then** it is built from the episodes and not from the older summary
11. **AC-044** **Given** no measurable gain of a kind of memory, **When** the review runs, **Then** that kind is proposed for closing

---

### User Story 9 - Prove this feature against the blueprint's own lists (Priority: P2)

Failures are survived, forms and records keep their rules, and worked examples come out the same.

**Why this priority**: a list that is never tried is only paper.

**Independent Test**: each entry of the lists once, with made-up data.

**Acceptance Scenarios**:

1. **AC-045** **Given** the interfaces `IF-09`, `IF-10`, `IF-11`, `IF-12`, `IF-13`, **When** a right, a wrong, an old and a repeated message arrive, **Then** each is handled as its row of Appendix B says: the right one is taken where the row allows it, and a closed interface has no address and answers nothing
2. **AC-046** **Given** the record kinds `DE-06`, `DE-07`, `DE-08`, `DE-09`, `DE-10`, `DE-11`, `DE-77`, **When** one is written, changed, read without a right and reaches its end, **Then** its key, its changeability, its label and its keeping time are those of Appendix C, and no second store claims to be its source
3. **AC-047** **Given** the figures of `WE-04`, **When** the finished parts work through them, **Then** each amount, order of steps and refusal equals the blueprint to the last digit shown, and a difference is reported as a fault in the program or in the example

### Edge Cases

- Two observations at the same instant that differ: both stay, and the later-known one answers later questions.
- A merge undone after a decision used it: the decision is listed for review, not changed.
- A dataset contains something that must be deleted: a new version is made without it, and the old one becomes unreadable with a certificate.
- A store is rebuilt from the originals: where originals were not kept, the result says which parts cannot be rebuilt.
- Memory or relations are unavailable: work continues from the facts and says so.

## Requirements *(mandatory)*

### Functional Requirements

Time

- **FR-001**: Recorded facts MUST only be added to; an answer as of a past time MUST never change, except for a lawful deletion that leaves a marker. (Constitution V; AC-001 to AC-004)
- **FR-002**: An answer MUST use both the time a thing was true and the time it became available here. (`INV-05`; AC-001 to AC-003, AC-007)
- **FR-003**: A question outside the kept history MUST be refused or answered from the full record. (AC-005)
- **FR-004**: Every question MUST state its time and purpose, and the service MUST set the joining time. (`CTL-41`; AC-006, AC-008)

Inputs for study

- **FR-005**: Definitions MUST be versioned and give the same values in study and use. (AC-009, AC-011)
- **FR-006**: Missing values MUST be marked with their reason. (AC-010)

Lineage

- **FR-007**: Every derived item MUST record what it came from, or it MUST NOT be accepted. (`CTL-43`; AC-012 to AC-014)
- **FR-008**: Datasets MUST be fixed, versioned and owned. (AC-015)

Things and relations

- **FR-009**: Records MUST be joined only by the rules of section 14.3, and every join MUST be reversible with its consequences listed. (AC-016 to AC-019)
- **FR-010**: Relations MUST be dated and sourced, and contradictions MUST be kept. (AC-020, AC-021)

Memory

- **FR-011**: A memory MUST have an outside source or a recorded outcome, and only reviewed processes MUST write it. (AC-022, AC-023)
- **FR-012**: Strength MUST follow use and correctness; the five protected classes of section 14.7 MUST NOT fade. (AC-024, AC-025)
- **FR-013**: Removing a source MUST remove everything derived from it. (AC-013, AC-026)

Search

- **FR-014**: Rights, company and time MUST be applied before ranking, and results MUST be exact passages with digest and date. (`INV-12`; AC-027)
- **FR-015**: Search MUST say what it did not find, look for contrary evidence on material questions and state when it is degraded. (AC-028 to AC-030)

Added after the coverage review

- **FR-016**: Search MUST refuse an index that does not match the question. (AC-031)
- **FR-017**: The working rules of chapter 66 assigned to this feature MUST each be enforced and named in the answer. (§66; AC-032, AC-033)
- **FR-018**: The parts of the blueprint listed in this story MUST exist and behave as its conditions say. (§12.6, 13.6, 13.8, 13.11, 14.6, 14.10; AC-034 to AC-044)
- **FR-019**: The failures, forms, records and examples listed in this story MUST be tried one by one, and each difference reported. (Chapters 46, 47 and 63; Appendices B and C; AC-045 to AC-047)

### Key Entities

- **Observation**: a fact with its times, source and what it corrects.
- **Input definition and value**: a versioned computation and its result for a subject at a time.
- **Entity and edge**: a real thing and its dated, sourced relations.
- **Memory**: kind, statement, source, strength, half-life, uses, times it helped.
- **Passage index**: pointers to exact passages, with rights and company labels.
- **Lineage record**: what went in, what came out, by which process.
- **Dataset version**: fixed contents, purpose, owner, rights summary.

### Terms and limits

Section numbers are those of the blueprint. "Proposed" marks a value of this specification that the owner may change.

- **Times**: the seven times of §13.3. What was known at a time is the row with the latest `available_at` not after it, and never a row recorded after it.
- **Fifteen kinds of memory**: the table of §14.5. **Five protected classes**: the list of §14.7.
- **Material question**: one that a decision of class D2 or above, or a claim that supports one, depends on (proposed).
- **Joining records**: 99% or more joins when no field strongly disagrees; from 60% to below 99% a person or a second source decides; below 60% they stay apart, linked as a possible match (§14.3).
- **Size of the tests**: 500 pairs separate 99% from about 97.5%, so `SC-004` passes when at least 99% of the merges are right and the lower 95% bound is at least 97.5% (proposed). The search test has at least 200 questions, scored by kind (proposed).

## Success Criteria *(mandatory)*

### Measurable Outcomes

Targets come from the blueprint's design values. None has been measured.

- **SC-001**: All three questions of the worked history are answered correctly, before and after each correction.
- **SC-002**: All fourteen planted leaks are caught.
- **SC-003**: Any figure in a sample reaches its origin in three steps or fewer.
- **SC-004**: At least 99% of automatic merges are right on 500 labelled pairs, and every merge can be undone.
- **SC-005**: At least 90% of right passages are in the first 20; results across companies in continuous tests are zero.
- **SC-006**: 95% of as-of questions return within 3 seconds.

## Assumptions

- Today's working store replaces an earlier value when a correction for the same instant arrives. The audit confirmed this, and its own test expects it. It is the first thing to repair.
- Three existing memories (research, model and agency) become one service with fifteen policies. Their tests are kept.
- Volumes are small at first: under a million relations for years.
- Originals not kept in the past cannot be recovered; lineage before this feature ends at a digest.

## Dependencies

| Needs | From |
|---|---|
| Facts in common form, rights, original bytes | `ALG-EVIDENCE` |
| Graded claims | `ALG-BELIEF` |
| Storage, keys, backups | `ALG-PLATFORM` |
| Consumed by | every reasoning, research and assurance feature |

## Open owner decisions

- **OD-STORE**: the deployed stores. Development uses the existing storage ports.
- **OD-ERASE**: erasing content from the sealed event record needs its own decision, as the code already notes. The specified approach keeps the digest and destroys the content's key. Affects AC-026 and deletion.
