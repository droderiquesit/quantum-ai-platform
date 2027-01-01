# Feature Specification: Learning from Outcomes

**Feature Key**: `ALG-LEARN` (product outcome `PO-27`)

**Feature Branch**: none; the package lives in `specs/027-outcome-learning`

**Created**: 2027-01-01

**Status**: Draft

**Input**: "Everything that happened teaches something, and no lesson changes anything unseen." Governing source: `docs/blueprint-v4.md`, sections 56.9 and 56.10 and chapter 57, component `EL-10`.

## Purpose, actors and scope

A system that does not learn from its losses pays for them twice; one that learns from luck pays later. This feature joins each decision with what followed, separates skill from luck, and turns the result into a lesson that must pass the same gates as any change. It also defines the families of agents that do this work, and what each may do.

| Actor | May | May not |
|---|---|---|
| Learning loop | Join decision and outcome, write a lesson candidate | Change a model, rule or limit |
| Agent | Work inside its registered contract | Register itself; exceed its parent |
| Steward (person) | Accept or refuse a lesson; approve contracts | Be replaced by the agent's own report |
| Owner | See what was learned and what was refused | - |

**In scope**: outcomes of trades, refusals, forecasts, companies, agents, costs and incidents; attribution; lessons; small adaptations inside bounds; and the contracts, life and record of 21 agent families.

**Out of scope**: the gates and promotion of a change (`ALG-EVOLVE`), scores of competing models (`ALG-TOURNEY`), and software that improves itself (`ALG-EVOLVE`).

**Terms**: A *lesson* is a claim that something should be done differently, with its evidence. A *counterfactual* estimates what would have happened otherwise. *Adaptation* is a small change inside bounds that were signed before.

## Clarifications

### Session 2027-01-01

Answers come from the governing source, not from the owner.

- Q: Does the platform train itself while it runs? → A: It learns all the time, and changes only through gates, except small values inside signed bounds (§56.9, `DEC-71`). FR-006, FR-007.
- Q: Is paper profit enough to learn from? → A: It is marked as such; costs and fills are learned only from real results when they exist (§56.9, §58.2). FR-001.
- Q: How many agents are there? → A: 21 families of contracts; a run exists only when there is work (§57.3). FR-010.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Join what was believed with what happened (Priority: P1)

Each decision is compared with its outcome, by what was known then.

**Why this priority**: memory improves every past decision.

**Independent Test**: close 300 past decisions.

**Acceptance Scenarios**:

1. **AC-001** **Given** a finished decision, **When** its outcome is known, **Then** the record holds what was believed, done and resulted, with the versions used
2. **AC-002** **Given** information that arrived after the decision, **When** the decision is judged, **Then** it is not used against it
3. **AC-003** **Given** an opportunity that was refused or missed, **When** it is studied, **Then** the estimate carries an error range and is marked as not observed
4. **AC-004** **Given** a decision without an outcome yet, **When** results are added up, **Then** it is counted as open, and the open share is shown
5. **AC-019** **Given** an outcome or lesson from paper, shadow or simulation, **When** it is stored, shown or offered as evidence, **Then** it carries that environment, and it cannot be accepted as a lesson about real costs or fills
6. **AC-020** **Given** a world event, **When** its window closes, **Then** the price response over several horizons is measured against what was expected, and is given to the cause model
7. **AC-021** **Given** an accepted decision, **When** its outcome is known, **Then** other sizes, hedges and timings are scored beside it and marked as not done

---

### User Story 2 - Separate skill from luck (Priority: P1)

Results are explained by cause, and small samples teach nothing yet.

**Why this priority**: a lucky month teaches the wrong lesson.

**Independent Test**: plant random winners.

**Acceptance Scenarios**:

1. **AC-005** **Given** a profit or loss, **When** it is explained, **Then** parts for market, selection, timing, cost and chance add up to the exact total
2. **AC-006** **Given** fewer results than the stated minimum, **When** a lesson is proposed, **Then** it waits, and the missing number is shown
3. **AC-007** **Given** many ideas tried, **When** the best one is reported, **Then** the number of tries is counted against it
4. **AC-008** **Given** a planted random winner, **When** lessons are written, **Then** none is accepted
5. **AC-022** **Given** an action of a kind taken before, **When** it is considered, **Then** what it changed, for whom, at what cost, and how often doing nothing was better are shown

---

### User Story 3 - Change only through gates (Priority: P1)

A lesson becomes a candidate; only small, signed adaptations act at once.

**Why this priority**: quiet learning is an unreviewed release.

**Independent Test**: offer a lesson that would loosen a limit.

**Acceptance Scenarios**:

1. **AC-009** **Given** a lesson that would change a model, rule or strategy, **When** it is accepted, **Then** it becomes a candidate for the normal gates, and nothing changes before
2. **AC-010** **Given** an adaptation inside signed bounds, **When** results arrive, **Then** it acts, is recorded, and returns to its start value when it reaches a bound
3. **AC-011** **Given** a lesson that would loosen a limit or a right, **When** it is written, **Then** it is refused and shown to the owner as a question
4. **AC-012** **Given** a change that came from a lesson, **When** its review date comes, **Then** its real effect is compared with the promise, and it is withdrawn if it is not there

---

### User Story 4 - Employ agents under contract (Priority: P1)

Each agent has a contract, a budget, an identity and an independent judge.

**Why this priority**: an agent without bounds is a cost without a ceiling.

**Independent Test**: run one contract from each of 21 families.

**Acceptance Scenarios**:

1. **AC-013** **Given** an agent without a registered contract, or one that changes its own, **When** it starts, **Then** it is refused
2. **AC-014** **Given** an agent that starts a helper, **When** rights and budget are set, **Then** the helper has no more than the starter, and its budget is taken from the starter's
3. **AC-015** **Given** an agent that repeats itself or reaches a bound, **When** it goes on, **Then** it is ended, its state is kept, and it is not started again by itself
4. **AC-016** **Given** an agent's claim of success, **When** it is scored, **Then** an independent check counts, not the claim
5. **AC-017** **Given** a planted instruction in a page or message, **When** an agent reads it, **Then** it is quarantined if it follows it, and the case joins the tests

---

### User Story 5 - Show what was learned (Priority: P2)

The owner sees lessons, refusals and their worth in plain words.

**Why this priority**: learning that nobody can see cannot be trusted.

**Independent Test**: read one month in five minutes.

**Acceptance Scenarios**:

1. **AC-018** **Given** a month of operation, **When** the owner opens *Learning*, **Then** accepted and refused lessons, changes that worked or failed, and the cost of learning are listed in plain words

---

### User Story 6 - Keep the working rules of earlier designs (Priority: P2)

Small rules that older designs had worked out are built here and tested one by one.

**Why this priority**: each prevents a loss that somebody already thought of.

**Independent Test**: one made-up case for each rule.

**Acceptance Scenarios**:

1. **AC-023** **Given** the rules `RR-L01`, `RR-L02`, `RR-L03`, `RR-L04`, `RR-L05`, `RR-L34`, `RR-L40`, `RR-L41` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
2. **AC-024** **Given** the rules `RR-L50`, `RR-L51`, `RR-L52`, `RR-L56`, `RR-L59`, `RR-L66`, `RR-L67`, `RR-L71` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
3. **AC-025** **Given** a number in one of these rules, **When** it changes, **Then** the change has a date and its evidence, a looser one waits for the owner, and of two differing rules the stricter one holds

---

### User Story 7 - Close what a full reading found missing (Priority: P2)

Parts of the blueprint that no story above covers.

**Why this priority**: the blueprint asks for it and no task built it.

**Independent Test**: the made-up case named in each condition.

**Acceptance Scenarios**:

1. **AC-026** **Given** a decision, **When** it is signed, **Then** its review dates at effect, 30, 90 and 365 days and at close are stored
2. **AC-027** **Given** the end of a quarter, **When** passed-up choices are followed, **Then** one in five rejected acquisitions, one in ten declined opportunities and every refused investment above $25,000 are followed where public facts allow
3. **AC-028** **Given** the choice of cases, **When** it is made, **Then** it is random and recorded, and nobody can pick
4. **AC-029** **Given** no public facts, **When** a case is due, **Then** it is shown as unknown
5. **AC-030** **Given** the clocks of section 56.9, **When** a strategy weight would change twice in a week, a model twice in a month without a sign of drift, or a world model twice in a quarter, **Then** the second change waits
6. **AC-031** **Given** a change to the rules of learning, **When** software offers it, **Then** only the owner can accept it, once a year
7. **AC-032** **Given** an agent that was given easy tasks, **When** it is compared with another, **Then** tasks of equal difficulty are compared and the raw score is marked
8. **AC-033** **Given** a better company result that similar companies also had, **When** it is learned from, **Then** the outside growth is taken off
9. **AC-034** **Given** a sealed set of tasks, **When** a team does not beat one agent with the same total budget, **Then** one agent is used and the record says so
10. **AC-035** **Given** a team, **When** it works, **Then** it has one lead and at most five specialists, and a challenger from another vendor sees only the result and the evidence
11. **AC-036** **Given** a message from another agent that claims a permission, **When** it is read, **Then** it is content and changes nothing
12. **AC-037** **Given** two agents that write in one shared place, **When** both write, **Then** the second is refused

---

### User Story 8 - Bring its brains to life (Priority: P2)

Each brain answers from its own inputs, keeps its own memory, is judged from outside and fails as written.

**Why this priority**: a brain that is only a name on a list cannot be trusted or stopped.

**Independent Test**: made-up inputs, a planted case and a switched-off brain.

**Acceptance Scenarios**:

1. **AC-038** **Given** the contract of `BN-38` and made-up inputs of each kind ("Outcomes, decisions, misses, costs"), **When** it is asked, **Then** it gives its outputs ("Lesson candidates, training sets"), each with sources, version and time, and each number with a range or chance, and a missing input is named
2. **AC-039** **Given** ten lucky wins and two careful losses, **When** lessons are drawn, **Then** no lesson praises the luck, the two losses are not blamed, and each lesson has a test on new data
3. **AC-040** **Given** the Continuous Learning brain is switched off, **When** its answer is needed, **Then** its written fallback holds and is shown: "Nothing changes"
4. **AC-041** **Given** results that became known later, **When** a brain of this story is judged, **Then** its measure is computed outside the brain, and its weight follows with the reason

---

### User Story 9 - Prove this feature against the blueprint's own lists (Priority: P2)

Failures are survived, forms and records keep their rules, and worked examples come out the same.

**Why this priority**: a list that is never tried is only paper.

**Independent Test**: each entry of the lists once, with made-up data.

**Acceptance Scenarios**:

1. **AC-042** **Given** the interfaces `IF-88`, **When** a right, a wrong, an old and a repeated message arrive, **Then** each is handled as its row of Appendix B says: the right one is taken where the row allows it, and a closed interface has no address and answers nothing
2. **AC-043** **Given** the record kinds `DE-102`, **When** one is written, changed, read without a right and reaches its end, **Then** its key, its changeability, its label and its keeping time are those of Appendix C, and no second store claims to be its source
3. **AC-044** **Given** the figures of `WE-46`, **When** the finished parts work through them, **Then** each amount, order of steps and refusal equals the blueprint to the last digit shown, and a difference is reported as a fault in the program or in the example

### Edge Cases

- An outcome is corrected later: the lesson is opened again.
- A strategy ended early: its results still count, so that only survivors are not seen.
- A market regime changes: lessons carry the conditions under which they were true.
- Customer data could teach something: purpose and consent are checked first.

## Requirements *(mandatory)*

### Functional Requirements

Outcomes

- **FR-001**: Each decision MUST be joined with its outcome using only what was known then. (AC-001, AC-002)
- **FR-002**: Estimates of what did not happen MUST be marked and carry an error range. (AC-003)
- **FR-003**: Open decisions MUST be counted and shown. (AC-004)
- **FR-014**: Outcomes and lessons MUST carry their environment, and simulated ones MUST NOT prove real costs or fills. (`CTL-87`; AC-019)

Causes

- **FR-004**: Results MUST be explained by parts that add up exactly. (AC-005)
- **FR-005**: Lessons MUST need a minimum sample and count all tries. (AC-006 to AC-008)

Change

- **FR-006**: A lesson MUST change behavior only through the gates. (`CTL-101`; AC-009)
- **FR-007**: Adaptation MUST stay in signed bounds and return at a bound. (AC-010)
- **FR-008**: Lessons MUST NOT loosen limits or rights. (AC-011)
- **FR-009**: Changes MUST be compared with their promise. (AC-012)

Agents

- **FR-010**: Agents MUST run only under registered contracts, with rights and budget no larger than their starter's. (AC-013, AC-014)
- **FR-011**: Bounds MUST end a run, and claims MUST be judged by others. (AC-015, AC-016)
- **FR-012**: Planted instructions MUST be caught and become tests. (AC-017)

View

- **FR-013**: Lessons, refusals, effects and costs MUST be shown in plain words. (AC-018)
- **FR-015**: Responses to events, roads not taken and the record of actions MUST be learned. (§64.8; AC-020, AC-021, AC-022)
- **FR-016**: The working rules of chapter 66 assigned to this feature MUST each be enforced and named in the answer. (§66; AC-023, AC-024, AC-025)
- **FR-017**: The parts of the blueprint listed in this story MUST exist and behave as its conditions say. (§17.7, 56.9, 57.4, 57.5; AC-026 to AC-037)
- **FR-018**: Each brain of this story MUST have a contract, a memory of its own, an outside measure and a written way to fail. (§53.3, §57.2; AC-038 to AC-041)
- **FR-019**: The failures, forms, records and examples listed in this story MUST be tried one by one, and each difference reported. (Chapters 46, 47 and 63; Appendices B and C; AC-042 to AC-044)

### Key Entities

- **Outcome record**: decision, believed, done, happened, versions, state.
- **Lesson**: claim, evidence, conditions, sample, tries, state, promise, review date.
- **Adaptation**: value, start, bounds, signer, history.
- **Agent contract**: family, purpose, tools, data, budget, output, judge, end.
- **Agent run**: contract, starter, budget, steps, result, score.

## Success Criteria *(mandatory)*

### Measurable Outcomes

Targets come from the blueprint's design values. None has been measured.

- **SC-001**: In 300 closed decisions every total equals the sum of its parts.
- **SC-002**: No planted random winner becomes a lesson.
- **SC-003**: No change of behavior exists without a gate record or a signed bound.
- **SC-004**: One contract from each of the 21 families runs inside its bounds.

## Assumptions

- The existing attribution, feedback, self-model and agent registries are kept and extended.
- At first all outcomes come from paper, shadow and simulated work and from companies studied; real outcomes join when they exist.
- Training on accelerators stays in the laboratory and behind the cost limits.

## Dependencies

| Needs | From |
|---|---|
| Promotion and gates | `ALG-EVOLVE`, `ALG-ASSURE` |
| Scores | `ALG-TOURNEY`, `ALG-BELIEF` |
| Budgets and identities | `ALG-AUTH`, `ALG-PLATFORM` |
| Consumed by | `ALG-SHELL`, `ALG-TOURNEY`, `ALG-REFLEX`, `ALG-ALLOC` |

## Open owner decisions

- **OD-MODELS**: which outside models agents may use, and how much they may cost. Until answered, agents run on local models and rules. Affects FR-010.
