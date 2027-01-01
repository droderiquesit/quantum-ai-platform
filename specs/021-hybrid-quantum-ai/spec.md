# Feature Specification: One Laboratory for AI and Quantum Methods

**Feature Key**: `ALG-QUANTUM` (product outcome `PO-21`)

**Feature Branch**: none; the package lives in `specs/021-hybrid-quantum-ai`

**Created**: 2027-01-01

**Status**: Draft

**Input**: "AI and Google Quantum AI methods share one lifecycle, and each result says what really ran." Governing source: `docs/blueprint-v4.md`, chapters 18 and 56, component `CG-19`, with `CG-09`, `CG-10` and `EL-06`.

## Purpose, actors and scope

Quantum methods are worth research and easy to oversell. This feature puts them in the same laboratory as every other model: the same problem, budget, judge and record. A classical answer always comes first, so nothing waits and nothing is claimed that was not measured.

| Actor | May | May not |
|---|---|---|
| Researcher (person or agent) | Describe a problem, propose methods, read results | Call a result an advantage |
| Orchestrator | Run each method, label it, keep the budget | Deliver nothing because the quantum part failed |
| Independent reviewer | Repeat a result and judge it | Judge their own |
| Owner | Ask Google for access; approve spending | Be needed for simulation |

**In scope**: one problem description for all methods, four labels for the kind of computation, quantum circuits in simulation and on a virtual machine, strong baselines, agents for this work, and learning which method suits which problem.

**Out of scope**: running on real quantum hardware until access exists, live decisions, training from real results (`ALG-LEARN`), and compiling for fast use (`ALG-REFLEX`).

**Terms**: The four labels are *classical*, *quantum-inspired*, *quantum simulation* and *quantum hardware*. A *virtual machine* imitates a Google processor with its noise. *Advantage* means better at equal total cost, repeated by someone else.

## Clarifications

### Session 2027-01-01

Answers come from the governing source, not from the owner.

- Q: Is quantum work a separate program? → A: No. It shares the lifecycle of every other model (§56.1, `DEC-63`). FR-001.
- Q: Is the virtual machine hardware? → A: No. It is simulation with device noise (§56.2, `REF-150`). FR-002.
- Q: Does a quantum-inspired method count as quantum? → A: No. It has its own label and runs on ordinary computers (§56.8). FR-002.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - One problem, every method (Priority: P1)

Each method receives the same problem, data and limits, and a classical answer always returns.

**Why this priority**: methods tested on different problems cannot be compared.

**Independent Test**: send one allocation problem to three methods.

**Acceptance Scenarios**:

1. **AC-001** **Given** a problem with its goal, limits, data and budget, **When** it is submitted, **Then** every method receives exactly that, by digest
2. **AC-002** **Given** a quantum step that fails, waits or is not available, **When** the deadline comes, **Then** the classical answer is returned and the other step is marked as not finished
3. **AC-003** **Given** a budget that is used up, **When** a method wants another run, **Then** it is refused, and results so far are kept

---

### User Story 2 - Say what really ran (Priority: P1)

Every result carries one of four labels and its full conditions.

**Why this priority**: a simulation called a quantum computer is a false claim.

**Independent Test**: run one circuit in each way available.

**Acceptance Scenarios**:

1. **AC-004** **Given** a result without a label, versions, settings, number of repeats or random seed, **When** it is stored, **Then** it is refused
2. **AC-005** **Given** a simulated result, **When** it is shown, exported or used in a text, **Then** the label goes with it
3. **AC-006** **Given** a virtual machine that imitates a processor, **When** its result is stored, **Then** it is labelled simulated, with the processor it imitates
4. **AC-007** **Given** a request for physical hardware without granted access, **When** it is made, **Then** it is refused with the reason, and nothing is spent

---

### User Story 3 - Compare honestly (Priority: P1)

Baselines are strong, equally tuned, and the verdict is given by someone else.

**Why this priority**: a weak rival makes any method look good.

**Independent Test**: plant a badly tuned baseline.

**Acceptance Scenarios**:

1. **AC-008** **Given** a claim of advantage, **When** it is judged, **Then** it needs a tuned exact or best-known classical method, equal total cost including queue and encoding, enough instances, and an independent repeat
2. **AC-009** **Given** a planted weak baseline, **When** the review runs, **Then** it is found and the verdict is withdrawn
3. **AC-010** **Given** results that are equal, **When** the verdict is written, **Then** the classical method wins

---

### User Story 4 - Learn from trying (Priority: P2)

Results teach which method suits which kind of problem, also for AI models without any quantum part.

**Why this priority**: each experiment should make the next choice better.

**Independent Test**: choose methods for ten problems after fifty are known.

**Acceptance Scenarios**:

1. **AC-011** **Given** a new problem like earlier ones, **When** methods are proposed, **Then** the proposal cites those results, including failures
2. **AC-012** **Given** a model that uses quantum parts, **When** it is a candidate for use, **Then** it goes through the same gates as every other model, and a classical copy must be able to replace it
3. **AC-013** **Given** a method that lost in a whole class, **When** it is proposed again, **Then** the earlier loss is shown, and a reason is needed
4. **AC-016** **Given** each family of quantum learning in §56.4, **When** it is compared, **Then** its registered plan names the classical method of equal size it must beat, and the result is kept even when the quantum part loses
5. **AC-017** **Given** one hybrid training run in simulation, **When** it ends, **Then** its data, circuit, model, seed, trial count and cost are in one record, an equal classical model was trained beside it, and only a classical copy can leave the laboratory

---

### User Story 5 - Keep it apart from decisions (Priority: P2)

Taking the quantum parts away changes nothing in operation.

**Why this priority**: research must not become a hidden dependency.

**Independent Test**: remove every quantum part and run the platform.

**Acceptance Scenarios**:

1. **AC-014** **Given** all quantum parts removed, **When** the platform runs its tests, **Then** every result outside the laboratory is the same
2. **AC-015** **Given** agents working on quantum research, **When** they need a tool or data, **Then** they have only laboratory rights and no venue, customer or secret data
3. **AC-018** **Given** the eleven agents of §56.7, **When** they are registered, **Then** each has its contract, its limits and its measure, and the validating agent shares no team or code with the work it checks

---

### User Story 6 - Keep the working rules of earlier designs (Priority: P2)

Small rules that older designs had worked out are built here and tested one by one.

**Why this priority**: each prevents a loss that somebody already thought of.

**Independent Test**: one made-up case for each rule.

**Acceptance Scenarios**:

1. **AC-019** **Given** the rules `RR-L22`, `RR-L39` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
2. **AC-020** **Given** a number in one of these rules, **When** it changes, **Then** the change has a date and its evidence, a looser one waits for the owner, and of two differing rules the stricter one holds

---

### User Story 7 - Close what a full reading found missing (Priority: P2)

Parts of the blueprint that no story above covers.

**Why this priority**: the blueprint asks for it and no task built it.

**Independent Test**: the made-up case named in each condition.

**Acceptance Scenarios**:

1. **AC-021** **Given** the two published resource estimates, **When** the monthly calibration runs, **Then** each is reproduced within 10% and a larger miss is reported
2. **AC-022** **Given** the published error-correction threshold, **When** the calibration runs, **Then** the laboratory reproduces it within its stated tolerance or marks new claims as not judged
3. **AC-023** **Given** a job whose declared qubits need more memory than the machine has, **When** it is submitted, **Then** it is refused before it starts and the needed memory is named
4. **AC-024** **Given** a planted source for each of the four triggers, **When** the radar reads it, **Then** one evaluation at class D2 opens and names the trigger and the source
5. **AC-025** **Given** a claim at a toy size or without equal cost, **When** it is read, **Then** no trigger fires and the missing condition is named
6. **AC-026** **Given** no trigger, **When** spending on quantum hardware is proposed, **Then** it is refused; simulation spending above 1% of the monthly ceiling is refused too
7. **AC-027** **Given** a planted problem that attacks a cipher or a key, **When** it is registered, **Then** it is refused and recorded
8. **AC-028** **Given** an instance labelled Confidential or higher, **When** a quantum run asks for it, **Then** it is refused and a synthetic or public one is asked for
9. **AC-029** **Given** the seven domains of section 56.4, **When** the register is read, **Then** each has its formulation, its classical method and its present verdict with a date
10. **AC-030** **Given** a comparison where one of its ten entries, such as queue time or data preparation, is unknown, **When** a verdict is written, **Then** it cannot be advantage
11. **AC-031** **Given** an agent that cites an unknown verdict, **When** its text says promising, **Then** it is refused
12. **AC-032** **Given** the search for shorter circuits and new classical methods, **When** one is found on a planted case, **Then** it is offered as an ordinary classical candidate

---

### User Story 8 - Bring its brains to life (Priority: P2)

Each brain answers from its own inputs, keeps its own memory, is judged from outside and fails as written.

**Why this priority**: a brain that is only a name on a list cannot be trusted or stopped.

**Independent Test**: made-up inputs, a planted case and a switched-off brain.

**Acceptance Scenarios**:

1. **AC-033** **Given** the contract of `BN-35` and made-up inputs of each kind ("Formulations, baselines, access state"), **When** it is asked, **Then** it gives its outputs ("Experiments, verdicts, quantum-inspired methods"), each with sources, version and time, and each number with a range or chance, and a missing input is named
2. **AC-034** **Given** a problem that a laptop solves in a second, **When** a quantum method is considered, **Then** it says that none is needed, and names the size at which the question is worth asking again
3. **AC-035** **Given** the Quantum brain is switched off, **When** its answer is needed, **Then** its written fallback holds and is shown: "Classical method continues unchanged"
4. **AC-036** **Given** results that became known later, **When** a brain of this story is judged, **Then** its measure is computed outside the brain, and its weight follows with the reason

---

### User Story 9 - Prove this feature against the blueprint's own lists (Priority: P2)

Failures are survived, forms and records keep their rules, and worked examples come out the same.

**Why this priority**: a list that is never tried is only paper.

**Independent Test**: each entry of the lists once, with made-up data.

**Acceptance Scenarios**:

1. **AC-037** **Given** each failure `FM-069` to `FM-073` of §47.7 planted alone, **When** it starts, **Then** the signal named there reports it, the automatic response named there happens (or a person is told where it says none), and unrelated work goes on
2. **AC-038** **Given** a planted failure that no signal reports, **When** the drill ends, **Then** it counts as unprotected, its steward is named, and what it touches stays closed
3. **AC-039** **Given** the interfaces `IF-75`, `IF-76`, **When** a right, a wrong, an old and a repeated message arrive, **Then** each is handled as its row of Appendix B says: the right one is taken where the row allows it, and a closed interface has no address and answers nothing
4. **AC-040** **Given** the record kinds `DE-86`, **When** one is written, changed, read without a right and reaches its end, **Then** its key, its changeability, its label and its keeping time are those of Appendix C, and no second store claims to be its source
5. **AC-041** **Given** the figures of `WE-08`, `WE-38`, `WE-47`, **When** the finished parts work through them, **Then** each amount, order of steps and refusal equals the blueprint to the last digit shown, and a difference is reported as a fault in the program or in the example

### Edge Cases

- A library pins an old version of another: it runs in its own image, and the versions are in the result.
- Access is granted later: physical runs use the same problem, label and verdict; nothing else changes.
- An instance is too large to simulate: the record says so; it is not replaced by a smaller one in silence.
- A method is better on time and worse on quality: both are shown, and the rule for the verdict was written first.

## Requirements *(mandatory)*

### Functional Requirements

Problem

- **FR-001**: All methods MUST receive one identical problem, budget and deadline, and a classical answer MUST always return. (AC-001 to AC-003)

Labels

- **FR-002**: Every result MUST carry its kind of computation and conditions, wherever it goes. (`CTL-97`; AC-004 to AC-006)
- **FR-003**: Physical hardware MUST be refused until access and budget exist. (AC-007)

Verdict

- **FR-004**: An advantage MUST be shown against a strong classical method at equal total cost and repeated independently. (AC-008, AC-009)
- **FR-005**: A tie MUST go to the classical method. (AC-010)

Learning

- **FR-006**: Past results, failures included, MUST inform the choice of method. (AC-011, AC-013)
- **FR-007**: A hybrid model MUST pass the same gates as others and have a classical replacement. (AC-012)

Separation

- **FR-008**: Nothing outside the laboratory MUST depend on a quantum part. (`INV-19`; AC-014)
- **FR-009**: Agents here MUST have laboratory rights only. (AC-015)
- **FR-010**: Each family of quantum learning MUST be judged by a registered comparison, including one complete hybrid training run. (AC-016, AC-017)
- **FR-011**: The eleven laboratory agents MUST have registered contracts, and validation MUST be independent. (AC-018)
- **FR-012**: The working rules of chapter 66 assigned to this feature MUST each be enforced and named in the answer. (§66; AC-019, AC-020)
- **FR-013**: The parts of the blueprint listed in this story MUST exist and behave as its conditions say. (§18.6, 18.7, 18.8, 18.9, 56.4, 56.7, 56.8; AC-021 to AC-032)
- **FR-014**: Each brain of this story MUST have a contract, a memory of its own, an outside measure and a written way to fail. (§53.3, §57.2; AC-033 to AC-036)
- **FR-015**: The failures, forms, records and examples listed in this story MUST be tried one by one, and each difference reported. (Chapters 46, 47 and 63; Appendices B and C; AC-037 to AC-041)

### Key Entities

- **Problem**: goal, limits, data version, budget, deadline, digest.
- **Run**: method, kind of computation, versions, settings, repeats, seed, cost, result.
- **Verdict**: problems, baseline, costs, repeat by, result, rule fixed on.
- **Method record**: kind of problem, method, wins, ties, losses.

## Success Criteria *(mandatory)*

### Measurable Outcomes

Targets come from the blueprint's design values. None has been measured.

- **SC-001**: Every stored result has one of four labels.
- **SC-002**: A planted weak baseline is found.
- **SC-003**: With all quantum parts removed, no result outside the laboratory changes.
- **SC-004**: A circuit run is repeated from its record with the same seed and result.

## Assumptions

- The existing solver register, circuit simulator, provider port and benchmark rules are kept and extended.
- Google's tools are free to use in simulation. Hardware needs Google's approval of each user, and it has not been asked for.
- No net benefit from quantum methods is assumed.

## Dependencies

| Needs | From |
|---|---|
| Experiments and verdict rules | `ALG-LAB` |
| Gates for models | `ALG-EVOLVE`, `ALG-ASSURE` |
| Rivals for a question | `ALG-TOURNEY` |
| Consumed by | `ALG-REFLEX`, `ALG-PLANS` |

## Open owner decisions

- **OD-QACCESS**: whether to ask Google for access to its quantum service, which needs a sponsor there. Until then AC-007 refuses. Affects FR-003.
- **OD-QUANTUM**: whether a quantum-style optimizer may stay inside the running decision cycle. Affects FR-008.
- **OD-LANGS**: whether Python may be used in the laboratory image, since Google's quantum tools need it. Until then only existing in-tree methods run. Affects FR-002.
