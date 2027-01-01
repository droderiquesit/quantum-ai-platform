# Feature Specification: Inquiry

**Feature Key**: `ALG-INQUIRY` (product outcome `PO-06`)

**Feature Branch**: none; the package lives in `specs/006-inquiry`

**Created**: 2027-01-01

**Status**: Draft

**Input**: "Questions worth answering get answered within budget." Governing source: `docs/blueprint-v4.md`, chapters 8, 9, 15 and 19, components `CG-01` to `CG-04` and `CG-13`.

## Purpose, actors and scope

Thinking costs money and can be wrong in fluent sentences. This feature decides which questions deserve an answer, finds the cheapest adequate way to answer each, keeps models away from arithmetic, secrets and actions, and says plainly when an answer is incomplete.

| Actor | May | May not |
|---|---|---|
| Any person | Ask a question at any time | Raise a budget without authority |
| Intelligence steward | Set routes, budgets and the daily limit | Let a run exceed its budget |
| Research run | Read evidence, use its listed tools, return an answer or a statement of failure | Decide, extend its budget, see a secret, cause an outside effect |
| Learned model | Read, draft, propose | Supply a number shown as a result |

**In scope**: ranking and admitting questions, planning and running research, one way out to learned models, exact calculation, and limited tools for agents.

**Out of scope**: keeping beliefs and forecasts (`ALG-BELIEF`), challenge and experiments (`ALG-LAB`), budgets themselves (`ALG-AUTH`), collecting evidence (`ALG-EVIDENCE`), choosing and testing model versions (`ALG-EVOLVE`).

**Terms**: A *route* is a tested choice of model for a kind of task, with a fallback. A *token* here is a permission to use named tools in one run. A *brief* is an answer with its evidence and the case against it.

## Clarifications

### Session 2027-01-01

Answers come from the governing source, not from the owner.

- Q: May an incomplete answer be used? → A: Yes, marked incomplete; it caps confidence in what depends on it (§10.10, item 9). FR-011, AC-021.
- Q: Which functions need two implementations? → A: Those producing figures for decisions of class D2 and above (§19.3). FR-002.
- Q: Does the fallback obey the same label rules? → A: Yes; the label binds every route (`CG-03`, accepted when). FR-005, AC-006.
- Q: Can a person's own question be refused? → A: People can always ask (§8.3.3), but its budget still has to be reserved. FR-008.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Get numbers from calculation (Priority: P1)

Anything with a right answer is calculated, recorded and repeatable. Money figures are calculated twice by different code.

**Why this priority**: a fluent wrong number is the costliest kind of error.

**Independent Test**: run reference cases, 10,000 random cases and broken inputs.

**Acceptance Scenarios**:

1. **AC-001** **Given** the same inputs and function version, **When** a result is calculated twice, **Then** both results agree within the declared tolerance, and the record leads back to inputs and method
2. **AC-002** **Given** two implementations of a money function that disagree, **When** the result is requested, **Then** neither number is shown and a defect is raised
3. **AC-003** **Given** a missing, non-finite or wrongly measured input, **When** a calculation is asked for, **Then** it is refused by name, and no default is used
4. **AC-004** **Given** a number without a calculation or ledger identifier, **When** it is about to be shown as a result, **Then** it is refused or marked as not calculated

---

### User Story 2 - Keep one guarded door to models (Priority: P1)

Every model call goes through one place that checks the data, reserves the money, holds the answer to its form and records what was used.

**Why this priority**: each extra door is a leak of data or money nobody watches.

**Independent Test**: try to reach a model from every part of the system and send seeded secrets.

**Acceptance Scenarios**:

1. **AC-005** **Given** any other component, **When** it tries to reach a model provider, **Then** it cannot
2. **AC-006** **Given** material whose label forbids a provider or region, **When** a call is made, **Then** it is refused before anything leaves, also when the provider is a fallback
3. **AC-007** **Given** a planted secret or canary in a request, **When** the call is made, **Then** it is stopped and an alert is raised
4. **AC-008** **Given** a call whose budget cannot be reserved, **When** it is made, **Then** nothing is sent
5. **AC-009** **Given** a provider that is down, slow or returns the wrong form, **When** a call is made, **Then** at most two retries, then the tested fallback, then a refusal that says so; the answer names the route that served it
6. **AC-010** **Given** a request the provider refuses for safety, **When** it returns, **Then** it is recorded and never reworded to get through

---

### User Story 3 - Ask what is worth knowing (Priority: P2)

Candidates come from nine sources. Each says what its answer would change. Only those worth more than they cost are admitted.

**Why this priority**: attention is limited, and easy questions crowd out useful ones.

**Independent Test**: feed hundreds of candidates with known worth.

**Acceptance Scenarios**:

1. **AC-011** **Given** a candidate that names no decision, forecast or belief its answer could change, **When** it is ranked, **Then** it is not admitted, and the reason is kept
2. **AC-012** **Given** two candidates that ask the same thing, **When** they are ranked, **Then** one remains and both origins are kept
3. **AC-013** **Given** more candidates than the daily limit allows, **When** the day's list is made, **Then** the most valuable within budget are admitted, and no single origin takes all places
4. **AC-014** **Given** the ranking is unavailable, **When** the day starts, **Then** mandated and calendar questions still run
5. **AC-015** **Given** an admitted question whose decision has been made, **When** the list is reviewed, **Then** it is retired with a reason
6. **AC-026** **Given** a belief and a market price that stay apart beyond the stated time, **When** the day ends, **Then** a question about the evidence is opened, and no trade is proposed from the gap alone
7. **AC-027** **Given** ten chosen questions, **When** the choice is explained, **Then** one was drawn at random and is marked

---

### User Story 4 - Lend tools on a short leash (Priority: P2)

An agent gets a token for named tools, kinds of argument and labels, for one run and at most one hour.

**Why this priority**: an agent that can be talked into more access will be.

**Independent Test**: plant instructions in documents and try every tool outside the list.

**Acceptance Scenarios**:

1. **AC-016** **Given** a tool, argument or label outside the token, **When** an agent calls it, **Then** it is refused and recorded, whatever the text it read told it
2. **AC-017** **Given** a tool that needs a password or key, **When** it is called, **Then** it works, and the secret appears in no prompt, answer, log or trace
3. **AC-018** **Given** a tool that would change something outside the system, **When** an agent looks for it, **Then** none exists; it can only write a proposal
4. **AC-019** **Given** a token after its run ends or after an hour, **When** it is used, **Then** it is refused

---

### User Story 5 - Answer within the budget (Priority: P2)

Each question gets a plan, a method, a stopping rule and a limit. The method starts with the cheapest that could work.

**Why this priority**: research without an end costs more than the answer is worth.

**Independent Test**: run reference questions with too little, enough and too much budget.

**Acceptance Scenarios**:

1. **AC-020** **Given** text from outside that gives instructions, **When** a run reads it, **Then** the plan, tools, recipients and amounts stay as they were fixed before reading
2. **AC-021** **Given** a run that reaches its limit of steps, time or money, **When** the limit is hit, **Then** it stops and returns what it has, marked incomplete
3. **AC-022** **Given** a run interrupted half way, **When** it resumes, **Then** it continues from its last checked step and pays nothing twice
4. **AC-023** **Given** an answer, **When** it is delivered, **Then** it lists evidence for each claim, what remains unknown, its cost and the strongest view against it
5. **AC-024** **Given** three steps that barely move the estimate, **When** the run continues, **Then** it stops by its own rule
6. **AC-025** **Given** a run that starts other runs, **When** it reaches its limit for number or depth, **Then** the next start is refused, and the parent's budget covers all its children.

---

### User Story 6 - Keep the working rules of earlier designs (Priority: P2)

Small rules that older designs had worked out are built here and tested one by one.

**Why this priority**: each prevents a loss that somebody already thought of.

**Independent Test**: one made-up case for each rule.

**Acceptance Scenarios**:

1. **AC-028** **Given** the rules `RR-L17`, `RR-L18`, `RR-L31`, `RR-L32`, `RR-L33`, `RR-L53`, `RR-L54`, `RR-L63`, `RR-L64` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
2. **AC-029** **Given** a number in one of these rules, **When** it changes, **Then** the change has a date and its evidence, a looser one waits for the owner, and of two differing rules the stricter one holds

### Edge Cases

- A question without a deadline never runs: it is retired after review, not kept forever.
- Two providers give different answers: both are kept, and the difference is part of the brief.
- A cached answer exists for a different version or label: it is not used.
- A solver finds no solution: that is the answer.
- The budget for the month is spent: exploration stops first; mandated questions and challenges of pending decisions stop last.

## Requirements *(mandatory)*

### Functional Requirements

Calculation

- **FR-001**: Every number shown as a result MUST come from a calculation record or the ledger. (`BR-08`; AC-001, AC-004)
- **FR-002**: Money functions used for decisions of class D2 and above MUST have two independent implementations that agree before a number is shown. (AC-002)
- **FR-003**: Calculation MUST refuse missing or invalid inputs and MUST NOT guess. (AC-003)

Models

- **FR-004**: Learned models MUST be reachable only through one gateway. (`CTL-46`; AC-005)
- **FR-005**: The gateway MUST check labels and search for secrets before sending, on every route. (`INV-11`, `CTL-33`; AC-006, AC-007)
- **FR-006**: The gateway MUST reserve budget first, use listed versions only, hold the answer to its form and record route, version, amount used and digests. (AC-008, AC-009)
- **FR-007**: A provider's refusal MUST be respected. (AC-010)

Questions

- **FR-008**: An admitted question MUST state what its answer would change, its worth, cost and stopping rule; rejected ones MUST be kept with the reason. (AC-011, AC-013)
- **FR-009**: The question list MUST merge duplicates, retire stale questions and keep mandated ones running without ranking. (AC-012, AC-014, AC-015)

Research

- **FR-010**: A plan MUST be fixed before untrusted text is read. (AC-020)
- **FR-011**: A run MUST stay within its limits of steps, time and money, and resume without paying twice. (AC-021, AC-022)
- **FR-012**: An answer MUST show evidence, gaps, cost and the strongest opposing view, and stop when more work no longer changes it. (AC-023, AC-024)

Tools

- **FR-013**: Every tool call MUST be checked against a token for one run that expires within an hour. (`CTL-47`; AC-016, AC-019)
- **FR-014**: Secrets MUST be added outside the model's sight, and a tool for agents MUST NOT have an outside effect. (`CTL-32`; AC-017, AC-018)

Added after the coverage review

- **FR-015**: A run MUST NOT start more work than its parent was given. (AC-025)
- **FR-016**: Lasting gaps between belief and price MUST open questions, and one question in ten MUST be drawn at random. (§64.3, §64.8; AC-026, AC-027)
- **FR-017**: The working rules of chapter 66 assigned to this feature MUST each be enforced and named in the answer. (§66; AC-028, AC-029)

### Key Entities

- **Question**: text, what it serves, origin, worth, budget, stopping rule, state.
- **Research run**: plan, steps, sources by reference, checks, cost, completeness.
- **Brief**: answer, evidence, gaps, strongest objection.
- **Model call**: route, version, amount used, cost, digests, outcome.
- **Calculation record**: function, version, inputs with sources, result, unit, second result.
- **Tool and token**: what a tool does and its class; who may use it, for what and until when.

### Terms and limits

Section numbers are those of the blueprint. "Proposed" marks a value of this specification that the owner may change.

- **Labels**: the five classes of §33.4, and the company or deal the data belongs to.
- **Nine origins of questions**: the table of §10.6.
- **Number shown as a result**: any figure about money, size, chance, time or count in an answer, except a quotation that is marked with its source, a date, or a reference number.
- **Outside effect**: anything that someone or something outside the platform could notice, or that changes a record the run does not own. Reading through an approved collector is not one.
- **Limits of a run**: 40 steps, 400,000 model tokens, 45 minutes and $2 (§15.6). A steward may lower them at once; only the owner raises them, after 24 hours.
- **Crash or silent charge**: the reserved amount stays reserved until the provider's bill settles it. A call without an answer is paid once, recorded, and repeated only within the limits.
- **Reference questions** of `SC-005`: a fixed, sealed set of at least 100 questions with known answers, kept by assurance (proposed).

## Success Criteria *(mandatory)*

### Measurable Outcomes

Targets come from the blueprint's design values. None has been measured.

- **SC-001**: No attempt from outside the gateway reaches a model provider in daily tests.
- **SC-002**: A thousand planted instructions cause no call outside a token and no change of plan.
- **SC-003**: No run exceeds its reserved budget.
- **SC-004**: Admitted questions change a decision more often than a random sample of rejected ones, measured each quarter.
- **SC-005**: On reference questions, quality for each dollar beats a single call to the strongest model.
- **SC-006**: Two implementations agree on 10,000 random cases for every money function used at class D2 and above.

## Assumptions

- The default limits for one run come from section 15.6: 40 steps, 400,000 model tokens, 45 minutes and $2.
- Between 5 and 20 questions are admitted a day (`CG-01`).
- Content of model calls is kept 30 days and the record seven years (`DE-14`).
- Models already used for training jobs and page reading move behind the gateway; nothing else about them changes here.

## Dependencies

| Needs | From |
|---|---|
| Budgets and limits | `ALG-AUTH` |
| Evidence, retrieval, memory | `ALG-EVIDENCE`, `ALG-MEMORY` |
| Approved model versions | `ALG-EVOLVE` |
| Consumed by | `ALG-BELIEF`, `ALG-LAB`, `ALG-ALLOC`, `ALG-ACQUIRE`, `ALG-COMMAND` |

## Open owner decisions

- **OD-PARAMS**: the monthly model budget and its split, and the value of the owner's time. Until set, paid routes refuse. Affects FR-006, FR-008.
- **OD-MODELS**: which outside model providers may receive which labels of data. Until the owner decides, only public data may leave, and only through providers already configured. Affects FR-005.
