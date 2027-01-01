# Feature Specification: Competing Models and Collective Judgment

**Feature Key**: `ALG-TOURNEY` (product outcome `PO-19`)

**Feature Branch**: none; the package lives in `specs/019-competing-models`

**Created**: 2027-01-01

**Status**: Draft

**Input**: "Several independent answers compete, are scored, and are paid by what they add." Governing source: `docs/blueprint-v4.md`, chapters 54 and 56, component `CG-17`, with `CG-05` to `CG-08`.

## Purpose, actors and scope

One model that is confidently wrong is the most expensive failure of intelligence. This feature lets rivals answer the same question without seeing each other, scores them on what happens, and combines them by what each adds. When the best single model wins, it says so and uses that one.

| Actor | May | May not |
|---|---|---|
| Brain or model | Answer, object, revise once | See another answer before all are sealed; score itself |
| Challenger | Attack the strongest answer | Vote |
| Intelligence steward | Set questions, register rivals, retire the weak | Change an answer or a score |
| Any reader | See who agreed, who did not, and why | See only the average |

**In scope**: sealed answers, scoring, weights, independence of opinions, disputes, competing world models and the comparison with the best single model.

**Out of scope**: how a model is trained (`ALG-EVOLVE`, `ALG-QUANTUM`), claims and calibration of one source (`ALG-BELIEF`), and sizing of a decision (`ALG-ALLOC`).

**Terms**: *Effective opinions* is the number of independent views a group is worth. *Marginal contribution* is how much worse the group would have been without one member.

## Clarifications

### Session 2027-01-01

Answers come from the governing source, not from the owner.

- Q: Does the majority win? → A: No. Nobody votes; weights come from scores (§54.3, §54.5). FR-008.
- Q: Can this authorize an action? → A: No. It produces a belief, which can support a proposal (§54.3). FR-007.
- Q: Is the group assumed to be better than one good model? → A: No. It is a hypothesis with a test (§52.5, `UNK-41`). FR-009.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Answer without looking (Priority: P1)

Each rival commits to an answer before any is shown.

**Why this priority**: answers that were copied look like agreement.

**Independent Test**: give one brain early sight of another and see it found.

**Acceptance Scenarios**:

1. **AC-001** **Given** a question without a rule for how and when it is settled, **When** a round opens, **Then** it is refused
2. **AC-002** **Given** a rival that has sealed its answer, **When** the round is open, **Then** no other answer is visible to it
3. **AC-003** **Given** an answer that arrives after the first reveal, **When** it is offered, **Then** it does not count in this round
4. **AC-004** **Given** a revision, **When** objections were shown, **Then** one is allowed, and both versions are kept

---

### User Story 2 - Score what happened (Priority: P1)

A proper score rewards honest probability, per question and horizon.

**Why this priority**: confidence without a score is opinion.

**Independent Test**: settle 200 past questions.

**Acceptance Scenarios**:

1. **AC-005** **Given** a settled question, **When** it is scored, **Then** every sealed answer is scored by the same rule, including answers of retired rivals
2. **AC-006** **Given** a horizon that has not ended, **When** scores are shown, **Then** the question is open and is not counted as right or wrong
3. **AC-007** **Given** a question settled wrongly and later corrected, **When** the correction arrives, **Then** scores are computed again and the old ones are kept
4. **AC-017** **Given** the structural, statistical, agent-based and contrarian world models, **When** they answer one question, **Then** each is scored on its own, and the contrarian one also on rare large events

---

### User Story 3 - Pay for what is added (Priority: P1)

Weights follow marginal contribution and independence.

**Why this priority**: five copies of one model are one opinion.

**Independent Test**: add four copies of the best model.

**Acceptance Scenarios**:

1. **AC-008** **Given** five copies of one model, **When** weights are set, **Then** together they get the weight of one
2. **AC-009** **Given** a rival that is weak alone but corrects the group, **When** weights are set, **Then** it keeps a weight that matches what it adds
3. **AC-010** **Given** a new rival, **When** it joins, **Then** it is scored from the start and gets weight only after enough settled questions
4. **AC-011** **Given** a rival whose contribution is not above zero over the review period, **When** the review runs, **Then** it loses weight and its retirement is proposed to a person
5. **AC-018** **Given** a liquid market price, **When** our view is used, **Then** the price takes part as a rival, and the weight of our difference from it is zero until scores support more

---

### User Story 4 - Keep disagreement visible (Priority: P2)

The spread and the strongest objection reach the decision.

**Why this priority**: an average hides the one who was right.

**Independent Test**: run a question where a minority is right.

**Acceptance Scenarios**:

1. **AC-012** **Given** rivals that disagree widely, **When** the answer is used, **Then** the spread is part of the answer and a wider spread never makes a decision larger
2. **AC-013** **Given** a dispute that new evidence could settle, **When** its value is above its cost, **Then** a question is opened to get that evidence
3. **AC-014** **Given** an error in arithmetic or data, **When** it is found in an answer, **Then** it is corrected by calculation and not by a vote
4. **AC-019** **Given** forecasts for neighboring horizons that cannot both be true, **When** they are compared, **Then** a question is opened, they are not averaged, and a short horizon does not reverse a long one
5. **AC-020** **Given** a scenario, **When** it is kept, **Then** it has dated signs to watch and an answer prepared beforehand, and a sign that appears opens a question

---

### User Story 5 - Prove the group is worth it (Priority: P2)

The combination must beat the best single rival at full cost.

**Why this priority**: many models cost many times one.

**Independent Test**: compare over a sealed period.

**Acceptance Scenarios**:

1. **AC-015** **Given** a sealed comparison over the review period, **When** the combination is not better, **Then** the best single rival is used and the record says so
2. **AC-016** **Given** the cost of a round, **When** it is above the value of the decision, **Then** fewer rivals are asked, and never none that is independent for decisions that need a challenge
3. **AC-021** **Given** a specialist made for one event, **When** the event fades, **Then** it is retired, its lessons and scores stay, and it is not counted as a lasting brain

---

### User Story 6 - Keep the working rules of earlier designs (Priority: P2)

Small rules that older designs had worked out are built here and tested one by one.

**Why this priority**: each prevents a loss that somebody already thought of.

**Independent Test**: one made-up case for each rule.

**Acceptance Scenarios**:

1. **AC-022** **Given** the rules `RR-L06`, `RR-L07`, `RR-L08`, `RR-L09`, `RR-L10`, `RR-L11`, `RR-L12`, `RR-L13`, `RR-L26`, `RR-L27`, `RR-L28` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
2. **AC-023** **Given** the rules `RR-L29`, `RR-L35`, `RR-L36`, `RR-L37`, `RR-L38`, `RR-W30`, `RR-L48`, `RR-L49`, `RR-L57`, `RR-L69`, `RR-L70` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
3. **AC-024** **Given** a number in one of these rules, **When** it changes, **Then** the change has a date and its evidence, a looser one waits for the owner, and of two differing rules the stricter one holds

### Edge Cases

- Only one rival answers: the result is marked as a single opinion.
- All rivals come from one vendor: the number of effective opinions shows it.
- A rival learns to copy last round's winner: its errors become alike and its weight falls.
- Questions are easy on purpose: scores are compared with the base rate, not with zero.

## Requirements *(mandatory)*

### Functional Requirements

Rounds

- **FR-001**: A question MUST have a settlement rule before answers, and answers MUST be sealed before any is shown. (AC-001 to AC-003)
- **FR-002**: One revision MUST be allowed after objections, with both versions kept. (AC-004)

Scores

- **FR-003**: All sealed answers MUST be scored by one proper rule after settlement, and open questions MUST stay open. (AC-005, AC-006)
- **FR-004**: Corrected outcomes MUST give new scores beside the old. (AC-007)

Weights

- **FR-005**: Weights MUST follow marginal contribution and independence. (`CTL-94`; AC-008, AC-009)
- **FR-006**: New rivals MUST earn weight, and retirement MUST be decided by a person. (AC-010, AC-011)

Use

- **FR-007**: The spread and the strongest objection MUST travel with the answer, and wider spread MUST NOT enlarge a decision. (AC-012)
- **FR-008**: Disputes MUST be settled by evidence or calculation, not by votes. (AC-013, AC-014)
- **FR-009**: The combination MUST be compared with the best single rival at full cost. (AC-015, AC-016)
- **FR-010**: World models MUST be scored separately, and the market price MUST be a rival whose view is the starting point. (AC-017, AC-018)
- **FR-011**: Neighboring horizons MUST agree, or the conflict MUST become a question. (AC-019)
- **FR-012**: Scenarios MUST have dated signs, and specialists for one event MUST end. (§64.3, §64.8; AC-020, AC-021)
- **FR-013**: The working rules of chapter 66 assigned to this feature MUST each be enforced and named in the answer. (§66; AC-022, AC-023, AC-024)

### Key Entities

- **Round**: question, settlement rule, deadline, rivals, state.
- **Answer**: rival, distribution, sealed at, digest, revision.
- **Score**: answer, outcome, rule, value, computed at.
- **Weight**: rival, kind of question, share, effective opinions, reason.

## Success Criteria *(mandatory)*

### Measurable Outcomes

Targets come from the blueprint's design values. None has been measured.

- **SC-001**: Five planted copies get the weight of one.
- **SC-002**: A planted early reader is found from the order of sealing.
- **SC-003**: Any past decision can be replayed with the weights it used.
- **SC-004**: The review says in one line whether the group beat its best member.

## Assumptions

- The existing model tournament, forecast market and world-model population are kept and extended.
- Questions come from forecasts the platform already makes.
- Money inside the forecast market is a counter, not money.

## Dependencies

| Needs | From |
|---|---|
| Claims, resolution and calibration | `ALG-BELIEF` |
| Questions and their value | `ALG-INQUIRY` |
| Register of brains | `ALG-REGION` |
| Consumed by | `ALG-REFLEX`, `ALG-QUANTUM`, `ALG-LEARN`, `ALG-SHELL` |

## Open owner decisions

- **OD-MODELS**: which outside models may join as rivals. Until answered, rivals are local models, rules and base rates. Affects FR-006.
