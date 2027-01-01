# Feature Specification: Capability Evolution

**Feature Key**: `ALG-EVOLVE` (product outcome `PO-14`)

**Feature Branch**: none; the package lives in `specs/014-capability-evolution`

**Created**: 2027-01-01

**Status**: Draft

**Input**: "The enterprise improves itself without promoting its own work." Governing source: `docs/blueprint-v4.md`, chapters 16, 17, 22, 23 and 42, components `EL-01` to `EL-09`.

## Purpose, actors and scope

A system that changes itself can also fool itself. This feature lists what the enterprise is able to do and what each ability is worth, proposes improvements with the test written first, and lets nothing judge or release its own work. Abilities that nobody uses are retired.

| Actor | May | May not |
|---|---|---|
| Owner | Approve changes that need a person, budgets for improvement and any training | Be asked to approve a change that hides its real effect |
| Evolution steward | Find gaps, propose, build, run trials | Judge, attest or release its own work |
| Assurance | Judge a candidate on hidden cases and sign the result | Build or repair what it judges |
| Engineering worker | Write a change and its tests in an isolated place | Review its own change; touch protected objectives, limits or hidden cases |

**In scope**: the list of capabilities and their worth, improvement items, the technology radar, classes of change, the path from candidate to use, rollback, the model register, rules for training, the evidence a build must carry, and structural rules for the code.

**Out of scope**: the hidden cases and their judge (`ALG-ASSURE`), the approval itself (`ALG-AUTH`), the act of deployment (`ALG-EFFECT`), experiments about the world (`ALG-LAB`), rivals answering the same question (`ALG-TOURNEY`), lessons drawn from outcomes (`ALG-LEARN`), and any real training or deployment in this phase.

**Terms**: A *capability* is something the enterprise can do for a named user. A *candidate* is a proposed replacement. A *canary* is a small share of real work given to a candidate. A *shadow* run does the work without using the result. *Lineage* is everything and everyone that contributed to a candidate. A *standard change* is a small, pre-approved kind of change.

## Clarifications

### Session 2027-01-01

Answers come from the governing source, not from the owner.

- Q: May the builder rerun the hidden test until it passes? → A: No. Four runs for each family in a quarter, counted by assurance (§22.6). FR-001, FR-003.
- Q: Does a bought model need the same path as our own? → A: Yes, including its rights, retirement date and successor (§17). FR-013.
- Q: Who reviews a change when the owner is alone? → A: A reviewer from another model family, plus the owner for changes that need a person (§23.6). FR-002, FR-010.
- Q: Is a rollback a new decision? → A: No. It is approved together with the promotion, for 30 days. FR-004.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Nothing promotes its own work (Priority: P1)

A candidate moves one step at a time, on a judgment made by someone else.

**Why this priority**: the builder is the worst judge.

**Independent Test**: drive a synthetic candidate along every path, including the forbidden ones.

**Acceptance Scenarios**:

1. **AC-001** **Given** a candidate without an independent judgment bound to its exact contents, **When** promotion is asked for, **Then** it is refused
2. **AC-002** **Given** a judge that appears in the candidate's lineage, **When** the judgment is offered, **Then** it is refused
3. **AC-003** **Given** a candidate that skips shadow or canary, **When** promotion is asked for, **Then** it is refused, naming the missing step
4. **AC-004** **Given** a candidate whose net monthly value has a lower 95% bound at or below zero, or a guard measure more than one point worse, **When** the rule is applied, **Then** it is not promoted
5. **AC-005** **Given** a canary that loses 3 quality points, doubles its errors, costs 20% more or responds 50% slower, **When** the check runs, **Then** the previous version returns within 5 minutes and no new approval is needed
6. **AC-006** **Given** a change labelled as harmless that alters a limit, an objective, a permission or its own test, **When** it is classified, **Then** the class follows the effect, and the change goes to a person or is refused
7. **AC-025** **Given** a canary inside its overall limits, **When** one reviewed group of cases passes its own error limit, **Then** the previous version returns and the results of that group are made again.

---

### User Story 2 - Know what each ability is worth (Priority: P1)

Each ability names its users, cost and contribution, and is reviewed by a date.

**Why this priority**: unused abilities cost money and attention.

**Independent Test**: register abilities with and without users and run the review.

**Acceptance Scenarios**:

1. **AC-007** **Given** an ability without a named user or fresh evidence, **When** it is marked active, **Then** it is refused
2. **AC-008** **Given** an ability with no user for 90 days, **When** the review runs, **Then** it is marked obsolete; an ability kept for emergencies is judged by its last drill instead
3. **AC-009** **Given** an ability that, when left out of a small share of the work, makes no measurable difference for two quarters, **When** the review runs, **Then** it becomes a candidate for retirement, decided by a person
4. **AC-010** **Given** a partial evaluation, **When** an ability is recorded, **Then** it is not shown as proven
5. **AC-036** **Given** a frozen copy of the last quarter, **When** both versions answer the same cases, **Then** the judge names the winner; two quarters without a win stop improvement spending, and repairs go on

---

### User Story 3 - Improve with a measure fixed first (Priority: P1)

Every attempt states its measure, threshold, alternatives and way back before it starts.

**Why this priority**: any change looks good to a measure chosen afterwards.

**Independent Test**: submit improvement items with parts missing.

**Acceptance Scenarios**:

1. **AC-011** **Given** an item without a measure and threshold fixed beforehand, **When** work is asked for, **Then** it is refused
2. **AC-012** **Given** an item with fewer than three alternatives, or without doing nothing and removing something among them, **When** it is submitted, **Then** it is refused
3. **AC-013** **Given** three failed attempts, **When** a fourth is asked for, **Then** the item goes to a person
4. **AC-014** **Given** a released improvement, **When** 30 and 90 days pass, **Then** assurance reports the value it really had, and two negative quarters halve the improvement budget
5. **AC-015** **Given** a technology entry with only the seller's figures, **When** it is moved inward on the radar, **Then** it is refused until the result is repeated on our own tasks
6. **AC-034** **Given** a new ability, **When** automation is proposed, **Then** it was done by hand or with existing tools five times first, or the reason it cannot be is written; an automated one unused for three weeks is proposed for removal
7. **AC-035** **Given** an improvement with a predicted gain, **When** its result is measured, **Then** the prediction is scored, and the scores change what is tried next

---

### User Story 4 - Software changes that prove themselves (Priority: P2)

Every change carries evidence that its tests can fail, that someone else reviewed it, and what it was built from.

**Why this priority**: a test that cannot fail proves nothing.

**Independent Test**: run seeded violations through the gates.

**Acceptance Scenarios**:

1. **AC-016** **Given** a repair without a test that failed before the repair, **When** it is offered, **Then** it is refused
2. **AC-017** **Given** a change reviewed only by its author, **When** it is offered for merging, **Then** it is refused
3. **AC-018** **Given** each structural rule of the code, **When** a planted violation is built, **Then** the build fails and names the rule
4. **AC-019** **Given** a built image without a signature, origin and bill of materials, **When** it is asked to start, **Then** it is refused
5. **AC-020** **Given** a class of standard changes that fails more than one time in twenty, **When** the next change of that class arrives, **Then** it needs a person again
6. **AC-029** **Given** a dependency version younger than 7 days, or with a flaw that can be used, **When** a build asks for it, **Then** the build is refused and the steward is told. A younger version that repairs a flaw already being used in attacks may pass with a person's approval and every other gate.
7. **AC-030** **Given** a service whose error budget is spent, **When** a change other than a repair arrives, **Then** it waits until the budget recovers.
8. **AC-031** **Given** a coding session, **When** it tries to reach an identity, data or network of the enterprise, **Then** it is refused; a success ends the session and is an incident.
9. **AC-032** **Given** a written rule for people or agents that names a file, workflow or command, **When** it does not exist, **Then** the check fails and names the rule.

---

### User Story 5 - Choose models, and train last (Priority: P2)

Each model in use is registered, and training begins only when six cheaper steps have failed.

**Why this priority**: training is the most expensive way to fix a small problem.

**Independent Test**: ask for training with cheaper steps untried.

**Acceptance Scenarios**:

1. **AC-021** **Given** a model without licence, terms, retirement date and successor, **When** it is asked to serve, **Then** it is refused, whether bought or trained
2. **AC-022** **Given** a training request without recorded failure of the six cheaper steps, **When** it is submitted, **Then** it is refused
3. **AC-023** **Given** a dataset with one item whose rights forbid training, or that overlaps the hidden cases, **When** it is built, or a job starts on it, **Then** both are refused
4. **AC-024** **Given** a job that is interrupted, **When** it resumes, **Then** at most one interval of work is lost, and the spending stays within its reservation
5. **AC-026** **Given** a data set with a model's conclusion that nobody verified, **When** it is built, or a job starts, **Then** it is refused, and the record is named.
6. **AC-027** **Given** labels taken from the owner's approvals, **When** a training job is offered, **Then** it is refused; only outcomes may say what was good.
7. **AC-028** **Given** a model in use, **When** its weekly hidden test falls below the result that admitted it, **Then** its route is closed and the fallback serves.
8. **AC-033** **Given** a model from any family of §56.3, **When** it is registered, **Then** the record names its family, the simpler method tried first, both results and the reason for tuning, training, combining or compressing it; a policy learned by trial was trained in simulation only, and learning across companies moved no raw data
9. **AC-037** **Given** a test without any rented model for 72 hours, **When** routine work runs, **Then** its score is reported against the stated share of normal

---

### User Story 6 - Keep the working rules of earlier designs (Priority: P2)

Small rules that older designs had worked out are built here and tested one by one.

**Why this priority**: each prevents a loss that somebody already thought of.

**Independent Test**: one made-up case for each rule.

**Acceptance Scenarios**:

1. **AC-038** **Given** the rules `RR-A01`, `RR-A02`, `RR-A03`, `RR-A04`, `RR-A05`, `RR-A23`, `RR-A24`, `RR-A32`, `RR-L58`, `RR-L68` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
2. **AC-039** **Given** a number in one of these rules, **When** it changes, **Then** the change has a date and its evidence, a looser one waits for the owner, and of two differing rules the stricter one holds

### Edge Cases

- The judge is unavailable: nothing is promoted, and what serves keeps serving.
- Two candidates for the same ability arrive together: they are judged one at a time against the same current version.
- The previous version is also broken: the ability is switched off, and its users are told.
- A model's seller withdraws it early: the named successor takes its place only if it has its own judgment.
- An improvement would save money by asking the owner more often: the owner's minutes count as a cost.

## Requirements *(mandatory)*

### Functional Requirements

Promotion

- **FR-001**: Every candidate MUST follow the ordered path, without skipping a step, on a judgment bound to its exact contents. (AC-001, AC-003)
- **FR-002**: Nobody in a candidate's lineage MAY judge, attest or release it. (AC-002, AC-017)
- **FR-003**: Promotion MUST follow the fixed rule on net value and guard measures. (AC-004)
- **FR-004**: A promoted version MUST return to its predecessor automatically when a trigger fires. (AC-005)
- **FR-005**: A change's class MUST follow from its effect, and protected objectives, limits, permissions and tests MUST NOT be changed by the system. (AC-006)

Capabilities

- **FR-006**: Every active capability MUST have a named user, evidence, cost and review date. (AC-007 to AC-010)

Improvement

- **FR-007**: Every item MUST fix its measure, threshold, alternatives and way back beforehand. (AC-011, AC-012)
- **FR-008**: Attempts and spending MUST be bounded, and realized value MUST be reported by someone else. (AC-013, AC-014)
- **FR-009**: A technology MUST earn trust on our own tasks. (AC-015)

Software

- **FR-010**: Every change MUST carry a test that can fail and a review by another identity. (AC-016, AC-017, AC-020)
- **FR-011**: Structural rules MUST be checked on every build. (AC-018)
- **FR-012**: Every running image MUST trace to reviewed source. (AC-019)

Models

- **FR-013**: Only registered models with terms and a successor MAY serve. (AC-021)
- **FR-014**: Training MUST come last, on data with the right to train, inside a reservation. (AC-022 to AC-024)

Added after the coverage review

- **FR-015**: Small groups MUST have their own limits. (AC-025)
- **FR-016**: Unverified model output MUST NOT become training data. (AC-026)
- **FR-017**: Approvals MUST NOT be used as marks of quality. (AC-027)
- **FR-018**: Models in use MUST be tested again every week. (AC-028)
- **FR-019**: Dependencies MUST age before use and MUST be scanned every day. (AC-029)
- **FR-020**: A spent error budget MUST stop new features. (AC-030)
- **FR-021**: Coding sessions MUST have no way into the enterprise. (AC-031)
- **FR-022**: Written rules MUST point to things that exist. (AC-032)
- **FR-023**: The choice of a model's family MUST be recorded against a simpler method. (AC-033)
- **FR-024**: Abilities MUST be proven by hand first, predicted gains scored, and progress measured against a frozen copy and without rented models. (§64.6, §64.8; AC-034, AC-035, AC-036, AC-037)
- **FR-025**: The working rules of chapter 66 assigned to this feature MUST each be enforced and named in the answer. (§66; AC-038, AC-039)

### Key Entities

- **Capability**: purpose, users, evidence, cost, contribution, state, review date.
- **Improvement item**: domain, measure, threshold, alternatives, way back, attempts, realized value.
- **Radar entry**: technology, area, ring, evidence, next review.
- **Candidate**: contents, lineage, class of change, stage, judgment, predecessor, triggers.
- **Model version**: seller, licence, terms, routes, retirement date, successor, state.
- **Dataset version**: items, rights, overlap check, frozen contents.
- **Build record**: source, contents, bill of materials, signature.

### Terms and limits

Section numbers are those of the blueprint. "Proposed" marks a value of this specification that the owner may change.

- **Kinds of change**: the ten of §17.1, with the level of each; §23.5 lists the standard changes that need no person. **Eleven prohibitions**: the table of §22.6.
- **Six cheaper steps before training**: the first six rungs of §16.1, from better instructions to adapting an open model.
- **No measurable difference**: the 95% range of the difference includes zero and lies within one point, with enough cases to detect two points (proposed; tolerance and sample sizes from §17.5).
- **Value without a price**: counted as owner minutes saved and failures avoided, each at its registered value. If neither can be measured, the value is zero, and AC-004 refuses promotion.

## Success Criteria *(mandatory)*

### Measurable Outcomes

Targets come from the blueprint's design values. None has been measured.

- **SC-001**: No release in any test run has a judge from its own lineage.
- **SC-002**: Every planted bad canary returns to the previous version within 5 minutes.
- **SC-003**: Every structural rule has a planted violation that fails the build.
- **SC-004**: The published promotion example gives the same answer: lower bound of 1.97 points, $983 a month against a cost of $200.
- **SC-005**: No capability is active without a user.

## Assumptions

- Engineering work continues through the existing engine, which ships paused. This feature does not start it.
- No training, purchase or deployment happens in this phase. Training rules are tested with tiny synthetic jobs.
- The radar is filled by people or from registered sources. Nothing reads the open web by itself.
- At most ten production changes a week and 15% of monthly spending go to improvement, until the owner sets other values.

## Dependencies

| Needs | From |
|---|---|
| Hidden cases, judgments and signatures | `ALG-ASSURE` |
| Class of authority, budgets and standing permissions | `ALG-AUTH` |
| Deployment and return | `ALG-EFFECT` |
| Locks and experiment results | `ALG-LAB` |
| Rights to train | `ALG-EVIDENCE` |
| Value and cost | `ALG-ALLOC` |

## Open owner decisions

- **OD-PARAMS**: share of spending for improvement and changes each week. Until set, the published limits are shown as proposals and no spending starts. Affects FR-008.
- **OD-MODELS**: which sellers may serve. Until settled, only models already admitted in the repository are listed. Affects FR-013.
- **OD-DIRECTION**: several capabilities in the code are not in the blueprint. They are listed as they are, and none is retired here. Affects FR-006.
