# Feature Specification: Research Laboratory

**Feature Key**: `ALG-LAB` (product outcome `PO-08`)

**Feature Branch**: none; the package lives in `specs/008-research-laboratory`

**Created**: 2027-01-01

**Status**: Draft

**Input**: "Hypotheses survive an honest attempt to kill them." Governing source: `docs/blueprint-v4.md`, chapters 18, 20 and 21 and section 9.5, components `CG-06`, `CG-07` and `CG-09` to `CG-11`.

## Purpose, actors and scope

Ideas are cheap and most are wrong. This feature makes it hard to believe one too early: the test is fixed before the data is seen, failures are kept, a different mind argues against, and simulations and quantum circuits may not claim more than they showed.

| Actor | May | May not |
|---|---|---|
| Researcher (person or software) | Register and run an experiment | Change the analysis after seeing data |
| Challenger | Argue against a brief, blind to the author's confidence | Vote or settle on a compromise |
| Intelligence steward | Assign datasets, budgets and replications | Remove a negative result |
| Decision maker | Read results with their validity label | Use a simulation above its label |

**In scope**: the register of experiments, challenge, simulation, comparison of quantum with classical methods, and proposals for missing capabilities.

**Out of scope**: experiments on customers or companies, which need a proposal (`ALG-ACQUIRE`, `ALG-OPERATE`, `ALG-VENTURE`); scoring of claims (`ALG-BELIEF`); sealed evaluation sets (`ALG-ASSURE`); strategy tests (`ALG-INVEST`); the choice of a method for one problem, labels for kinds of computation and Google's quantum tools (`ALG-QUANTUM`); comparison of rival models on live questions (`ALG-TOURNEY`).

**Terms**: To *register* is to lock a hypothesis, a design and an analysis before the outcome data is released. A *validity label*, V0 to V3, says what a model has shown. *Planted* means put there on purpose by assurance.

## Clarifications

### Session 2027-01-01

Answers come from the governing source, not from the owner.

- Q: Does a fatal objection reject the idea? → A: No. The challenger never votes (`CG-07`); the decision maker answers it. FR-006, AC-010.
- Q: What may a simulation with label V0 support? → A: Questions and explanations only (§21.4). FR-008, AC-014.
- Q: May a wrong registration be corrected? → A: Before data is released, by a new lock; afterwards only by a new registration (`BR-14`). FR-001, AC-002.
- Q: What counts as equal cost? → A: The price of reaching the same quality, all steps included (§18.4, items 4 and 6). FR-009, AC-018.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Fix the test before seeing the data (Priority: P1)

The register releases data only after the plan is locked. Everything that ran is kept, also what failed.

**Why this priority**: choices made after seeing data turn noise into findings.

**Independent Test**: register, unlock, then try to change every field.

**Acceptance Scenarios**:

1. **AC-001** **Given** an experiment without a named refuting observation, a stopping rule or enough power for the smallest effect that matters, **When** it is registered as confirmatory, **Then** it is refused, and may be registered as exploratory
2. **AC-002** **Given** a locked registration, **When** its analysis is changed, **Then** it is refused; a new registration is possible and names the old
3. **AC-003** **Given** outcome data, **When** it is asked for before the lock, **Then** it is not released
4. **AC-004** **Given** a negative, aborted or void result, **When** it is recorded, **Then** it stays as findable as a positive one, and cannot be deleted
5. **AC-005** **Given** any registered experiment, **When** it is rerun from its record, **Then** it gives the same result within the declared tolerance
6. **AC-006** **Given** code in an experiment, **When** it tries to reach the network or a secret, **Then** it cannot
7. **AC-007** **Given** one in five confirmatory results, **When** the quarter ends, **Then** it was repeated by code written independently, and a failed repeat lowers the original

---

### User Story 2 - Argue against ourselves (Priority: P1)

A decision of class D2 or above is challenged by a model from another provider, or by a person.

**Why this priority**: reviewers who share the author's mind share its errors.

**Independent Test**: plant flaws in briefs and count what is found.

**Acceptance Scenarios**:

1. **AC-008** **Given** a brief, **When** the challenge starts, **Then** the challenger sees neither the conclusion nor the author's confidence until it has written its first view
2. **AC-009** **Given** no second provider is available, **When** a challenge is due, **Then** the decision waits or a person challenges it
3. **AC-010** **Given** a challenge with objections, **When** it ends, **Then** each has a severity and the observation that would prove it right; there is no vote
4. **AC-011** **Given** the strongest objection that survives, **When** the decision is shown, **Then** it stands beside the recommendation in the objector's words
5. **AC-012** **Given** an observation that proves an old objection right, **When** it is recorded, **Then** the person who approved is told

---

### User Story 3 - Try it before doing it (Priority: P2)

A simulation records its model, inputs and seed, and carries a label that limits its use.

**Why this priority**: a simulated result looks like evidence and is not.

**Independent Test**: compare with known formulas and one past episode for each model.

**Acceptance Scenarios**:

1. **AC-013** **Given** the same model, inputs and seed, **When** it runs twice, **Then** the results are the same
2. **AC-014** **Given** a simulation, **When** it is offered as evidence about the world, **Then** it is refused; it may support a decision only up to its label
3. **AC-015** **Given** a model given an extreme input with a known answer, **When** it answers wrongly, **Then** it is withdrawn and its dependents are flagged
4. **AC-016** **Given** a finished simulation, **When** it is read, **Then** it shows a range, the chance of each threshold that matters, and the inputs ranked by influence
5. **AC-017** **Given** a run larger than its budget, **When** it starts, **Then** it is stopped by the reservation

---

### User Story 4 - Ask honestly whether quantum helps (Priority: P3)

Every quantum study is compared with the best classical method at equal cost, on the same problem.

**Why this priority**: the cheapest useful answer today is often no.

**Independent Test**: solve the published example of 792 choices with every method.

**Acceptance Scenarios**:

1. **AC-018** **Given** a study without the best classical result at equal cost, **When** it is submitted, **Then** it is refused
2. **AC-019** **Given** a simulated circuit, **When** its result is reported, **Then** the verdict cannot be "advantage"
3. **AC-020** **Given** a study, **When** it is reported, **Then** it covers at least 20 instances of each size, total time and cost, and the effect of noise
4. **AC-021** **Given** a running decision process, **When** it needs an optimizer, **Then** the classical answer is used; quantum results stay in the laboratory

---

### User Story 5 - Find what we cannot yet understand (Priority: P3)

Each month the system compares decisions with capabilities and proposes at most a few trials.

**Why this priority**: the gaps nobody lists are the ones nobody fills.

**Independent Test**: replay a year of abandoned questions.

**Acceptance Scenarios**:

1. **AC-022** **Given** a gap that existing mechanisms can cover, **When** it is reviewed, **Then** the proposal is a configuration and a validation, not a new component
2. **AC-023** **Given** a capability adopted by trial, **When** two quarters pass without a measured contribution to a decision, **Then** it is proposed for removal

---

### User Story 6 - Keep the working rules of earlier designs (Priority: P2)

Small rules that older designs had worked out are built here and tested one by one.

**Why this priority**: each prevents a loss that somebody already thought of.

**Independent Test**: one made-up case for each rule.

**Acceptance Scenarios**:

1. **AC-024** **Given** the rules `RR-L19`, `RR-L20`, `RR-L21`, `RR-L47` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
2. **AC-025** **Given** a number in one of these rules, **When** it changes, **Then** the change has a date and its evidence, a looser one waits for the owner, and of two differing rules the stricter one holds

---

### User Story 7 - Close what a full reading found missing (Priority: P2)

Parts of the blueprint that no story above covers.

**Why this priority**: the blueprint asks for it and no task built it.

**Independent Test**: the made-up case named in each condition.

**Acceptance Scenarios**:

1. **AC-026** **Given** the end of a quarter, **When** the search runs, **Then** each of the eleven questions has an answer with evidence or none found
2. **AC-027** **Given** a proposed new ability, **When** it is judged, **Then** it was tried on past decisions and its change in results is shown
3. **AC-028** **Given** a planted kind of error that nobody covers, **When** the search runs, **Then** it is named
4. **AC-029** **Given** objections with known endings, **When** they are scored, **Then** one who was right more often gains weight and one who objects to everything loses it
5. **AC-030** **Given** several agreeing opinions from one origin, **When** agreement is shown, **Then** the effective number of opinions is shown, not the raw count
6. **AC-031** **Given** a week, **When** the random look runs, **Then** it reports questions that fit no known type, or none
7. **AC-032** **Given** a planted study with many tries and one reported, **When** it is reviewed, **Then** it is caught and marked exploratory
8. **AC-033** **Given** several hypotheses in one study, **When** significance is computed, **Then** a correction for their number is applied and named
9. **AC-034** **Given** a review, **When** it is closed, **Then** all nine questions have an answer and a reviewer from another provider
10. **AC-035** **Given** a field experiment, **When** it is registered, **Then** its random unit, possible interference and full business cycle are stated
11. **AC-036** **Given** a quarter of experiments, **When** the report runs, **Then** it shows decisions changed, capabilities created, cost per validated finding and the null share, all from records
12. **AC-037** **Given** planted records, **When** the report is recomputed, **Then** the numbers are the same and each opens its experiments
13. **AC-038** **Given** a validated finding, **When** the screen runs, **Then** five answers are recorded and each yes opens its route: method change, opportunity, secret, publication question or rights request
14. **AC-039** **Given** a finding that others may own or that may be patented, **When** it is screened, **Then** nothing is published or filed, and counsel and the contribution of each person are named
15. **AC-040** **Given** a finding that is not validated, **When** it is offered, **Then** it is refused
16. **AC-041** **Given** ten typed relations, **When** a record uses an unknown one, **Then** it is refused
17. **AC-042** **Given** a belief based on a single study that nobody replicated, **When** the question is asked, **Then** it is listed with that study
18. **AC-043** **Given** a failed replication, **When** it is recorded, **Then** every result derived from the original is listed
19. **AC-044** **Given** an outside paper, **When** it enters, **Then** its claims are at grade G1 until reproduced
20. **AC-045** **Given** methods and open problems, **When** the monthly search runs, **Then** promising cells become questions inside the question budget, without doubles
21. **AC-046** **Given** each of the ten listed combinations, **When** it is registered, **Then** it holds its first test, data need and passing mark
22. **AC-047** **Given** a combination that passes, **When** it ends, **Then** it becomes a capability candidate with an owner; one that fails stays as a negative result
23. **AC-048** **Given** base, slowdown, inflation shock, rate shock and credit squeeze, **When** the set is loaded, **Then** each has a path for 12 variables and its source, or is marked as a departure
24. **AC-049** **Given** a set older than one quarter, **When** a model asks for it, **Then** it is marked overdue
25. **AC-050** **Given** one changed path, **When** models rerun, **Then** each result names the version it used
26. **AC-051** **Given** a synthetic company with customers, prices, churn, staff and margins, **When** the model runs over its past, **Then** it reproduces it within a stated error or stays at label V1
27. **AC-052** **Given** a new report pack, **When** the month closes, **Then** the model is brought in step and its error is published
28. **AC-053** **Given** two months outside the tolerance, **When** the second closes, **Then** the label falls to V1 until it is fitted again
29. **AC-054** **Given** four new customers a month, **When** churn is 3% or 5%, **Then** the level is about 133 or 80
30. **AC-055** **Given** a forecast above that level without a reason for a changed flow, **When** it is offered, **Then** it is refused and the level is shown
31. **AC-056** **Given** the sign of churn reversed, **When** the extreme tests run, **Then** the model is withdrawn
32. **AC-057** **Given** 12 tickets an hour and 20 minutes each, **When** 5, 6 and 7 technicians are tried, **Then** the chances of waiting over 15 minutes are 26, 6.4 and 1.4%
33. **AC-058** **Given** bursts and shifts, **When** the event model runs, **Then** its difference from the formula is shown
34. **AC-059** **Given** a saving that cuts staff, **When** it breaks the promised response, **Then** the plan names the breach
35. **AC-060** **Given** daily bills and telemetry, **When** the month ends, **Then** the cost forecast is within 10% or the miss is explained
36. **AC-061** **Given** a proposed route change, **When** it is tried on recorded calls, **Then** predicted cost, delay and pass rate are shown before use and compared with the real values later
37. **AC-062** **Given** two periods outside tolerance, **When** the second ends, **Then** the model is downgraded to V1
38. **AC-063** **Given** a chance near 16.8% and a margin of 0.5 points, **When** the number of paths is computed, **Then** it is 21,479
39. **AC-064** **Given** fewer paths than that, **When** the result supports a decision of class D2 or higher, **Then** it is refused and the needed number is named
40. **AC-065** **Given** several inputs without a stated dependence, **When** the run is registered, **Then** it is refused

---

### User Story 8 - Bring its brains to life (Priority: P2)

Each brain answers from its own inputs, keeps its own memory, is judged from outside and fails as written.

**Why this priority**: a brain that is only a name on a list cannot be trusted or stopped.

**Independent Test**: made-up inputs, a planted case and a switched-off brain.

**Acceptance Scenarios**:

1. **AC-066** **Given** the contract of `BN-32` and made-up inputs of each kind ("Literature, data sets, instruments of partners"), **When** it is asked, **Then** it gives its outputs ("Findings, null results, inventions"), each with sources, version and time, and each number with a range or chance, and a missing input is named
2. **AC-067** **Given** a made-up data set with no effect in it, **When** a question is studied, **Then** it ends with "no effect found", which is kept as a result and can be found later
3. **AC-068** **Given** the Scientific Research brain is switched off, **When** its answer is needed, **Then** its written fallback holds and is shown: "Experiments pause at checkpoints"
4. **AC-069** **Given** results that became known later, **When** a brain of this story is judged, **Then** its measure is computed outside the brain, and its weight follows with the reason
5. **AC-070** **Given** the contract of `BN-36` and made-up inputs of each kind ("Distributions, agents, rules"), **When** it is asked, **Then** it gives its outputs ("Simulated outcomes with uncertainty"), each with sources, version and time, and each number with a range or chance, and a missing input is named
6. **AC-071** **Given** a simulated world that misses one in five real results, **When** a decision asks it for advice, **Then** the answer says that it is not valid for this question, and the decision waits
7. **AC-072** **Given** the Simulation brain is switched off, **When** its answer is needed, **Then** its written fallback holds and is shown: "Decisions that need it wait"

---

### User Story 9 - Prove this feature against the blueprint's own lists (Priority: P2)

Failures are survived, forms and records keep their rules, and worked examples come out the same.

**Why this priority**: a list that is never tried is only paper.

**Independent Test**: each entry of the lists once, with made-up data.

**Acceptance Scenarios**:

1. **AC-073** **Given** each failure `FM-029` to `FM-040` of §47.4 planted alone, **When** it starts, **Then** the signal named there reports it, the automatic response named there happens (or a person is told where it says none), and unrelated work goes on
2. **AC-074** **Given** a planted failure that no signal reports, **When** the drill ends, **Then** it counts as unprotected, its steward is named, and what it touches stays closed
3. **AC-075** **Given** the interfaces `IF-20`, `IF-21`, `IF-23`, `IF-24`, **When** a right, a wrong, an old and a repeated message arrive, **Then** each is handled as its row of Appendix B says: the right one is taken where the row allows it, and a closed interface has no address and answers nothing
4. **AC-076** **Given** the record kinds `DE-17`, `DE-18`, `DE-21`, `DE-22`, `DE-23`, **When** one is written, changed, read without a right and reaches its end, **Then** its key, its changeability, its label and its keeping time are those of Appendix C, and no second store claims to be its source
5. **AC-077** **Given** the figures of `WE-09`, **When** the finished parts work through them, **Then** each amount, order of steps and refusal equals the blueprint to the last digit shown, and a difference is reported as a fault in the program or in the example

### Edge Cases

- An experiment harms a customer: the stopping rule ends it, an incident opens and the results are kept.
- Data is found to be wrong after the run: the experiment is void with a reason; it is not quietly rerun.
- Every experiment succeeds: the yearly review treats that as a sign of safe questions.
- The challenger objects to everything: its weight falls, as for any poor forecaster.

## Requirements *(mandatory)*

### Functional Requirements

Experiments

- **FR-001**: The register MUST lock hypothesis, design, analysis and stopping rule before outcome data is released. (`BR-14`; AC-001 to AC-003)
- **FR-002**: Every experiment MUST be kept, whatever its result. (`INV-14`, `CTL-57`; AC-004)
- **FR-003**: Experiments MUST be repeatable from their record and run without network or secrets. (AC-005, AC-006)
- **FR-004**: At least one in five confirmatory results MUST be replicated independently. (AC-007)

Challenge

- **FR-005**: Decisions of class D2 and above MUST be challenged by another provider or a person, blind first. (`CTL-50`; AC-008, AC-009)
- **FR-006**: Objections MUST be recorded with severity and vindicating observation, shown, and followed up, never voted on. (AC-010 to AC-012)

Simulation

- **FR-007**: A simulation MUST be repeatable and show a range, thresholds and ranked inputs within its budget. (AC-013, AC-016, AC-017)
- **FR-008**: A simulation MUST carry a validity label that limits its use, and MUST NOT become evidence about the world. (AC-014, AC-015)

Quantum and discovery

- **FR-009**: A quantum report MUST include the best classical result at equal cost and MUST NOT claim advantage from simulation. (AC-018 to AC-020)
- **FR-010**: Quantum methods MUST NOT serve a running decision process. (AC-021)
- **FR-011**: Discovery MUST end in proposals, and adopted capabilities MUST earn their place. (AC-022, AC-023)
- **FR-012**: The working rules of chapter 66 assigned to this feature MUST each be enforced and named in the answer. (§66; AC-024, AC-025)
- **FR-013**: The parts of the blueprint listed in this story MUST exist and behave as its conditions say. (§9.5, 10.9, 10.11, 19.4, 20.3, 20.6, 20.7, 20.8, 20.9, 20.10, 20.11, 20.12, 21.2, 21.3, 21.4, 21.5, 21.6, 21.7; AC-026 to AC-065)
- **FR-014**: Each brain of this story MUST have a contract, a memory of its own, an outside measure and a written way to fail. (§53.3, §57.2; AC-066 to AC-072)
- **FR-015**: The failures, forms, records and examples listed in this story MUST be tried one by one, and each difference reported. (Chapters 46, 47 and 63; Appendices B and C; AC-073 to AC-077)

### Key Entities

- **Experiment**: hypothesis, design, lock digest, data versions, code version, result, replications.
- **Challenge**: target, first blind view, objections, severity, vindicating observation, disposition.
- **Simulation run**: model version, inputs, seed, results, label.
- **Quantum study**: problem, circuit, noise, classical result, cost, verdict.
- **Capability proposal**: unmet decision, mechanisms, cost, trial result.

### Terms and limits

Section numbers are those of the blueprint. "Proposed" marks a value of this specification that the owner may change.

- **Locked fields**: hypothesis, refuting observation, population, measures, design, sample size, stopping rule, analysis, smallest effect that matters, and the seeds.
- **Confirmatory**: registered with all locked fields before any outcome is released. Everything else is exploratory, and stays so; a new confirmatory test needs new data.
- **Who challenges**: class D2 and above always (§36.3). When no second provider is available, a person who did not take part.
- **One in five**: chosen by a random seed. Assurance publishes only its digest before the quarter starts, and the seed itself after the last lock of the quarter. Findings that drive money are always included (proposed).
- **Independently written**: by another component or provider, from the registered text alone (proposed), on new data, a later period or another population; for class D3, by a person or an outside reviewer (§20.5).
- **Planted flaws**: a sealed set kept by assurance, of at least 50, with a quarter replaced each quarter (proposed).

## Success Criteria *(mandatory)*

### Measurable Outcomes

Targets come from the blueprint's design values. None has been measured.

- **SC-001**: At least 70% of planted flaws are found by challenge.
- **SC-002**: Challenge changes something material in at least one in ten large decisions, or its method is revised.
- **SC-003**: No outcome data is released before a lock, in every audit.
- **SC-004**: Every quantum report ever accepted names its classical comparison and cost.

## Assumptions

- Statistical standards come from section 20.3: 5% two-sided, 80% power, correction for several tests, and a *t* of at least 3 for market factors.
- Validity labels and what each may support come from section 21.4.
- No quantum hardware is used and none is requested. Simulated circuits suffice.
- The quantum code that runs inside today's cycle keeps running until the classical path is confirmed to give the decision; see the plan.

## Dependencies

| Needs | From |
|---|---|
| Model access, calculation | `ALG-INQUIRY` |
| Scores and claims | `ALG-BELIEF` |
| Isolated place to run | `ALG-PLATFORM` |
| Planted flaws and retracted sources | `ALG-ASSURE` |
| Consumed by | `ALG-INVEST`, `ALG-ALLOC`, `ALG-ACQUIRE`, `ALG-EVOLVE` |

## Open owner decisions

- **OD-QUANTUM**: today a quantum-style optimizer runs inside the decision cycle with a classical baseline beside it. The blueprint allows it only in the laboratory. The owner decides whether to move it; the stricter reading is specified. Affects FR-010.
- **OD-MODELS**: a second model provider for challenge. Until chosen, challenges wait for a person. Affects FR-005.
