# Feature Specification: Belief and Calibration

**Feature Key**: `ALG-BELIEF` (product outcome `PO-07`)

**Feature Branch**: none; the package lives in `specs/007-belief-and-calibration`

**Created**: 2027-01-01

**Status**: Draft

**Input**: "Claims and forecasts are scored and corrected." Governing source: `docs/blueprint-v4.md`, chapter 10 and section 19.4, components `CG-05`, `CG-08` and `CG-12`.

## Purpose, actors and scope

The costliest errors come from a confident sentence nobody checked. This feature keeps an account of what the enterprise believes, why, and how strongly; scores every forecast when its date arrives; and corrects whatever rested on something that turned out wrong.

| Actor | May | May not |
|---|---|---|
| Any person | Read a belief with its evidence; correct it with a source | Delete a belief that was wrong |
| Intelligence steward | Define forecast types and retire them | Change a forecast after its cutoff |
| Claim author (person or software) | State claims with evidence | Raise confidence by repeating |
| Decision maker | Accept a gap in writing | Have a model's invention count as evidence |

**In scope**: the record of claims, grades and confidence, contradictions, forecasts and their scores, calibration, correction of everything downstream, and estimates of what an action caused.

**Out of scope**: asking and researching (`ALG-INQUIRY`), challenge and experiments (`ALG-LAB`), history of facts (`ALG-MEMORY`), returns by strategy (`ALG-INVEST`).

**Terms**: A *grade*, `G0` to `G5`, is the weakest necessary link behind a claim. *Calibration* compares stated confidence with what happened. *Skill* is improvement over a dull forecast fixed beforehand.

## Clarifications

### Session 2027-01-01

Answers come from the governing source, not from the owner.

- Q: Who may accept an input below the needed grade? → A: The person who owns the decision, in writing (§10.3). FR-002, AC-004.
- Q: What starts the minute for correction? → A: The recording of the retraction (`CG-08`, accepted when). FR-005, AC-011.
- Q: What about forecasts whose outcome is never published? → A: They are listed as overdue, then closed as unresolvable and counted; the blueprint requires scoring and names no exception. FR-009.
- Q: Is association worthless? → A: No, it is kept under that name and may justify a test. FR-012, AC-023.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Know what a belief rests on (Priority: P1)

Each claim has a state, a grade, its evidence, what it depends on and when it was first available.

**Why this priority**: a decision is only as good as its weakest input.

**Independent Test**: record claims of every grade and ask for decisions of every class.

**Acceptance Scenarios**:

1. **AC-001** **Given** a claim without a source or the time it became available, **When** it is recorded, **Then** it is refused
2. **AC-002** **Given** a statement made by a model without a document, **When** it is recorded, **Then** its grade is `G0`, and it can support no decision, only a question
3. **AC-003** **Given** a claim with several pieces of evidence, **When** its grade is set, **Then** the grade is that of the weakest necessary piece, never an average
4. **AC-004** **Given** a decision of a given class, **When** its inputs are checked, **Then** every input that could reverse it has the grade that class needs, or a person accepted the gap in writing
5. **AC-005** **Given** the claim record is unavailable, **When** a proposal of class D2 or above is made, **Then** it waits
6. **AC-026** **Given** a citation whose passage does not support the claim, **When** the claim is recorded, **Then** the citation is refused and the grade falls.

---

### User Story 2 - Compute confidence (Priority: P1)

Confidence starts from how often such things are true, moves with evidence, and is reduced for copies and for a poor record.

**Why this priority**: a felt number cannot be argued with.

**Independent Test**: use worked cases with copied sources and poor past accuracy.

**Acceptance Scenarios**:

1. **AC-006** **Given** ten sources that repeat one original, **When** confidence is computed, **Then** they count as one
2. **AC-007** **Given** the same claim stated again without new evidence, **When** it is recorded, **Then** confidence does not rise
3. **AC-008** **Given** a domain whose 90% claims came true 70% of the time, **When** a 90% claim is shown, **Then** it reads 70%, with the original beside it
4. **AC-009** **Given** a domain with fewer than 30 scored forecasts, **When** a claim is shown for a class D1 decision, **Then** confidence is capped at 70%
5. **AC-010** **Given** a claim that has aged, **When** it is read, **Then** its strength has fallen at the rate for that kind of fact
6. **AC-027** **Given** a claim and a check that rest on the same source, **When** the check is counted, **Then** it is marked weak and raises no confidence.

---

### User Story 3 - Correct everything downstream (Priority: P1)

When support fails, all that rested on it is found, recomputed or marked at risk.

**Why this priority**: a corrected source that leaves its conclusions standing has corrected nothing.

**Independent Test**: retract planted sources and count what is found.

**Acceptance Scenarios**:

1. **AC-011** **Given** a source that is retracted, **When** the retraction is recorded, **Then** every dependent claim is flagged within a minute, at any depth
2. **AC-012** **Given** an open proposal or unused approval resting on it, **When** the same moment, **Then** the proposal returns to analysis and the approval is revoked
3. **AC-013** **Given** a decision already carried out, **When** its support fails, **Then** the record stays as it was, with a note, and a review opens if money is still exposed
4. **AC-014** **Given** a belief shown to be wrong, **When** it is read later, **Then** it is still there, marked wrong, linked to what it had supported
5. **AC-031** **Given** an assumption under a belief or a strategy in use, **When** it stops being true, **Then** the belief is marked at risk, and its owner is told the same day
6. **AC-015** **Given** a claim that depends on itself through others, **When** it is recorded, **Then** it is refused

---

### User Story 4 - Forecast and be scored (Priority: P1)

A forecast is a distribution with a date, a source of truth and a fixed dull alternative. It is scored once, automatically.

**Why this priority**: a forecast nobody scores teaches nothing.

**Independent Test**: replay a year of forecasts with known endings.

**Acceptance Scenarios**:

1. **AC-016** **Given** a forecast without a date, a source of truth or a distribution, **When** it is recorded, **Then** it is refused
2. **AC-017** **Given** a forecast after its cutoff, **When** someone edits it, **Then** it is refused
3. **AC-018** **Given** a date that arrives, **When** the outcome is known, **Then** the forecast is scored against the dull alternative; if the outcome is missing, it is listed as overdue
4. **AC-019** **Given** the forecast method is unavailable, **When** a forecast is needed, **Then** the dull forecast is given and named as such
5. **AC-020** **Given** a forecast type whose skill is not above zero with 90% confidence, or whose intervals miss by more than 5 points, **When** it is reviewed, **Then** it is retired
6. **AC-028** **Given** a forecast from outside that has no range, **When** a decision of class D2 or higher uses it, **Then** the decision is refused and the missing range is named.
7. **AC-029** **Given** a quarter of the owner's approvals with known outcomes, **When** the quarter ends, **Then** the comparison is shown to the owner and to nobody else.
8. **AC-030** **Given** a question that resolves within 90 days and was made for practice, **When** it is scored, **Then** it improves calibration and is counted apart from decisions that matter

---

### User Story 5 - Keep contradictions in the open (Priority: P2)

A contradiction gets a type and a next step. It is never averaged away.

**Why this priority**: two claims that cannot both hold mark the place where something is wrong.

**Independent Test**: plant differences of unit, period, name and fact.

**Acceptance Scenarios**:

1. **AC-021** **Given** two claims that differ only in unit, period, definition, subject or time of knowledge, **When** they are compared, **Then** the type is named and the repair proposed
2. **AC-022** **Given** a real conflict that matters to a class D3 decision or above, **When** the decision is requested, **Then** it is blocked until resolved or both versions are carried with probabilities

---

### User Story 6 - Say what we caused (Priority: P2)

An effect needs a design chosen beforehand, an interval and tests that try to refute it.

**Why this priority**: credit for luck repeats mistakes.

**Independent Test**: use simulated histories with a known effect and with none.

**Acceptance Scenarios**:

1. **AC-023** **Given** a claim of cause without a design, **When** it is recorded, **Then** it is refused or kept as association only
2. **AC-024** **Given** a placebo or a control that shows an effect where none can be, **When** the estimate is made, **Then** the effect is recorded as unknown
3. **AC-025** **Given** simulated data with a known effect, **When** it is estimated, **Then** the interval covers the truth at its stated rate

---

### User Story 7 - Keep the working rules of earlier designs (Priority: P2)

Small rules that older designs had worked out are built here and tested one by one.

**Why this priority**: each prevents a loss that somebody already thought of.

**Independent Test**: one made-up case for each rule.

**Acceptance Scenarios**:

1. **AC-032** **Given** the rules `RR-L14`, `RR-L15`, `RR-L16`, `RR-L25`, `RR-L30`, `RR-L42`, `RR-L43` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
2. **AC-033** **Given** the rules `RR-L44`, `RR-L45`, `RR-L46`, `RR-L60`, `RR-L61`, `RR-L62`, `RR-L72` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
3. **AC-034** **Given** a number in one of these rules, **When** it changes, **Then** the change has a date and its evidence, a looser one waits for the owner, and of two differing rules the stricter one holds

---

### User Story 8 - Close what a full reading found missing (Priority: P2)

Parts of the blueprint that no story above covers.

**Why this priority**: the blueprint asks for it and no task built it.

**Independent Test**: the made-up case named in each condition.

**Acceptance Scenarios**:

1. **AC-035** **Given** a quarter of scored decisions, **When** the report is made, **Then** it shows the measures of section 9.6, each with its number of cases
2. **AC-036** **Given** too few cases, **When** a measure is asked for, **Then** it says not enough to say
3. **AC-037** **Given** a planted worse method, **When** the report is made, **Then** at least one measure falls
4. **AC-038** **Given** each of the twelve signs of section 10.10 planted once, **When** the conclusion is checked, **Then** it carries the mark with its reason
5. **AC-039** **Given** a marked conclusion, **When** an automatic action asks for it, **Then** it is refused, and confidence is at most 60%
6. **AC-040** **Given** a marked conclusion, **When** a person opens it, **Then** the reason comes first
7. **AC-041** **Given** a sample of briefs with changed wording or order of evidence, **When** the answer changes, **Then** the mark is set

---

### User Story 9 - Bring its brains to life (Priority: P2)

Each brain answers from its own inputs, keeps its own memory, is judged from outside and fails as written.

**Why this priority**: a brain that is only a name on a list cannot be trusted or stopped.

**Independent Test**: made-up inputs, a planted case and a switched-off brain.

**Acceptance Scenarios**:

1. **AC-042** **Given** the contract of `BN-22` and made-up inputs of each kind ("Graph, experiments, natural tests"), **When** it is asked, **Then** it gives its outputs ("Effect estimates, intervention plans"), each with sources, version and time, and each number with a range or chance, and a missing input is named
2. **AC-043** **Given** two series that move together because of a third one, **When** an effect is asked for, **Then** it answers that no effect is shown, names the hidden cause and proposes a test that could tell
3. **AC-044** **Given** the Causal brain is switched off, **When** its answer is needed, **Then** its written fallback holds and is shown: "Correlations are labelled as such"
4. **AC-045** **Given** results that became known later, **When** a brain of this story is judged, **Then** its measure is computed outside the brain, and its weight follows with the reason
5. **AC-046** **Given** the contract of `BN-23` and made-up inputs of each kind ("Flows, surveys, aggregate behavior, own decisions"), **When** it is asked, **Then** it gives its outputs ("Crowding, sentiment, own biases"), each with sources, version and time, and each number with a range or chance, and a missing input is named
6. **AC-047** **Given** a year of the owner's own decisions with one habit planted in them, **When** habits are looked for, **Then** the habit is found in the whole and never tied to a private person outside
7. **AC-048** **Given** the Behavioral brain is switched off, **When** its answer is needed, **Then** its written fallback holds and is shown: "Signals dropped; no individual is profiled"
8. **AC-049** **Given** the contract of `BN-24` and made-up inputs of each kind ("News, official acts, expert sources"), **When** it is asked, **Then** it gives its outputs ("Event probabilities, exposure by country"), each with sources, version and time, and each number with a range or chance, and a missing input is named
9. **AC-050** **Given** a new trade restriction that two sources report and one denies, **When** exposure is asked for, **Then** each affected country and holding is listed, the event has a probability, and the denial is shown
10. **AC-051** **Given** the Geopolitical brain is switched off, **When** its answer is needed, **Then** its written fallback holds and is shown: "Affected countries are treated as restricted"

---

### User Story 10 - Prove this feature against the blueprint's own lists (Priority: P2)

Failures are survived, forms and records keep their rules, and worked examples come out the same.

**Why this priority**: a list that is never tried is only paper.

**Independent Test**: each entry of the lists once, with made-up data.

**Acceptance Scenarios**:

1. **AC-052** **Given** each failure `FM-041` to `FM-050` of §47.5 planted alone, **When** it starts, **Then** the signal named there reports it, the automatic response named there happens (or a person is told where it says none), and unrelated work goes on
2. **AC-053** **Given** a planted failure that no signal reports, **When** the drill ends, **Then** it counts as unprotected, its steward is named, and what it touches stays closed
3. **AC-054** **Given** the interfaces `IF-19`, `IF-22`, **When** a right, a wrong, an old and a repeated message arrive, **Then** each is handled as its row of Appendix B says: the right one is taken where the row allows it, and a closed interface has no address and answers nothing
4. **AC-055** **Given** the record kinds `DE-16`, `DE-19`, `DE-20`, `DE-24`, **When** one is written, changed, read without a right and reaches its end, **Then** its key, its changeability, its label and its keeping time are those of Appendix C, and no second store claims to be its source

### Edge Cases

- An outcome is corrected after scoring: a new score is added and the first remains.
- Two reference classes are defensible: the spread between them widens the interval.
- An outcome never becomes knowable: the forecast is closed as unresolvable and counted, so they cannot hide failures.
- A conclusion would relax a control on the system itself: it carries the distrust mark and a person sees it first.

## Requirements *(mandatory)*

### Functional Requirements

Claims

- **FR-001**: A claim MUST carry evidence, grade, state, dependencies, author and the time it became available. (`INV-05`; AC-001, AC-002)
- **FR-002**: A grade MUST equal the weakest necessary link, and decisions MUST meet the grade for their class. (AC-003, AC-004)
- **FR-003**: No claim record MUST mean no new proposal of class D2 or above. (AC-005)

Confidence

- **FR-004**: Confidence MUST be computed from stored parts: prior, evidence, dependence, calibration and age. (AC-006 to AC-010)

Correction

- **FR-005**: Failure of support MUST reach every dependent item, proposal and unused approval. (AC-011, AC-012)
- **FR-006**: Wrong beliefs and past decisions MUST stay in the record with their correction. (AC-013, AC-014)
- **FR-007**: Dependencies MUST NOT form a circle. (AC-015)

Forecasts

- **FR-008**: A forecast MUST state a distribution, a date and a source of truth, and MUST NOT change after its cutoff. (`BR-07`; AC-016, AC-017)
- **FR-009**: Every forecast MUST be scored once when its date arrives, or listed as overdue. A corrected outcome adds a new score beside the first; the first stays. (`INV-10`; AC-018)
- **FR-010**: Forecasting MUST fall back to the dull forecast by name, and retire types that do not beat it. (AC-019, AC-020)

Contradictions and causes

- **FR-011**: A contradiction MUST be typed, kept and, when material, MUST block decisions of class D3 and above. (AC-021, AC-022)
- **FR-012**: A causal effect MUST come from a stated design with an interval and refutation tests, or be recorded as unknown. (AC-023 to AC-025)

Added after the coverage review

- **FR-013**: A cited passage MUST support the claim it is given for. (AC-026)
- **FR-014**: A check MUST say which sources it shares with what it checks. (AC-027)
- **FR-015**: Larger decisions MUST NOT rest on a forecast without a range. (AC-028)

Added after the coverage review

- **FR-016**: The owner's own judgment MUST be measured, privately. (AC-029)
- **FR-017**: Short practice questions MUST be scored apart, and a failed assumption MUST be reported the same day. (§64.8; AC-030, AC-031)
- **FR-018**: The working rules of chapter 66 assigned to this feature MUST each be enforced and named in the answer. (§66; AC-032, AC-033, AC-034)
- **FR-019**: The parts of the blueprint listed in this story MUST exist and behave as its conditions say. (§9.6, 10.10; AC-035 to AC-041)
- **FR-020**: Each brain of this story MUST have a contract, a memory of its own, an outside measure and a written way to fail. (§53.3, §57.2; AC-042 to AC-051)
- **FR-021**: The failures, forms, records and examples listed in this story MUST be tried one by one, and each difference reported. (Chapters 46, 47 and 63; Appendices B and C; AC-052 to AC-055)

### Key Entities

- **Claim**: statement, state, grade, evidence, dependencies, confidence and its parts, times.
- **Forecast**: question, distribution, date, source of truth, dull alternative, method, score.
- **Calibration record**: domain, author, stated confidence, outcomes.
- **Contradiction**: the two claims, type, discriminating observation, resolution.
- **Causal estimate**: design, assumptions, effect, interval, refutations.

### Terms and limits

Section numbers are those of the blueprint. "Proposed" marks a value of this specification that the owner may change.

- **States of a claim**: draft → active → contested, superseded or retracted. Contested may return to active. Superseded and retracted are final, and nothing is deleted.
- **Input that could reverse**: moving it to the edge of its 90% range changes the choice. The calculation does this for every input, so two people get the same list (proposed method).
- **Material contradiction**: its two sides lead to different choices.
- **30 and 80 forecasts**: as in §10.3. Below 30 in a subject, confidence is capped at 70%; class D3 needs 80, or a reference class from outside data.
- **Small numbers**: calibration is always shown with the number of forecasts and its 95% range.
- **Retraction while an approval is used**: if the permit is not yet consumed, the revocation wins and nothing is sent. If it is consumed, the effect is completed and recorded, and the owner is told at once.

## Success Criteria *(mandatory)*

### Measurable Outcomes

Targets come from the blueprint's design values. None has been measured.

- **SC-001**: Every planted retraction reaches every dependent item within one minute.
- **SC-002**: No forecast past its date is unscored and unlisted.
- **SC-003**: Calibration error is reported weekly for each domain with enough outcomes.
- **SC-004**: On sixty sealed cases, planted defects are found and ordinary cases are not refused at the rates assurance sets (rates not yet set).

## Assumptions

- Exact thresholds for grades by decision class come from section 10.3.
- Market forecasts already scored by existing code become one forecast type among others; their scores are kept.
- Calibration needs about 81 outcomes at one level to be known within ten points, so early values are shown with their uncertainty.

## Dependencies

| Needs | From |
|---|---|
| History and lineage | `ALG-MEMORY` |
| Calculation and model access | `ALG-INQUIRY` |
| Revoking approvals | `ALG-AUTH` |
| Sealed cases | `ALG-ASSURE` |
| Consumed by | every feature that proposes a decision |

## Open owner decisions

- **OD-PARAMS**: none of the owner parameters blocks this feature.
- **OD-DIRECTION**: whether market beliefs inside the trading kernel move to this record or stay beside it. Both are kept until decided. Affects FR-001.
