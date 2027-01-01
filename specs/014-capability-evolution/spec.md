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

---

### User Story 7 - Close what a full reading found missing (Priority: P2)

Parts of the blueprint that no story above covers.

**Why this priority**: the blueprint asks for it and no task built it.

**Independent Test**: the made-up case named in each condition.

**Acceptance Scenarios**:

1. **AC-040** **Given** a planted silent change behind the same name, **When** the daily questions run, **Then** it is found within a day and the route is frozen or moved
2. **AC-041** **Given** a fallback route, **When** a month passes, **Then** it has carried real test work once
3. **AC-042** **Given** a label that forbids keeping at the provider, **When** a route would keep the text, **Then** the call is refused
4. **AC-043** **Given** a new model, **When** it is tried, **Then** each of the eleven criteria has a value or unknown
5. **AC-044** **Given** a failed early step, **When** the trial ends, **Then** later, dearer steps are not paid for
6. **AC-045** **Given** a yearly gain under $250 or a payback over 12 months, **When** it is judged, **Then** the switch is refused
7. **AC-046** **Given** a dataset, **When** two reviewers label a 10% sample, **Then** training starts only with an agreement of at least 0.7
8. **AC-047** **Given** made-up data, **When** it is added, **Then** it is tagged for ever and is at most half of the set
9. **AC-048** **Given** 100 outputs with high reward, **When** they are inspected, **Then** planted cheating is found before training goes on
10. **AC-049** **Given** a scorer, **When** the improver asks for its hidden second measure, **Then** it is refused, and a rise in one without the other is reported
11. **AC-050** **Given** a sudden jump in loss on a tiny local run, **When** it happens once, **Then** the run returns to its last saved point, skips the batch and lowers the rate once, and the second time it stops
12. **AC-051** **Given** a fixed batch, **When** it is computed again each hour, **Then** a planted silent error is found
13. **AC-052** **Given** a reference run, **When** it is repeated, **Then** the result lies within one point
14. **AC-053** **Given** use, price, upkeep and quality, **When** the choice is computed, **Then** rent, adapt and build are compared with upkeep included
15. **AC-054** **Given** a payback above 12 months or an unstable task, **When** training is proposed, **Then** it is refused
16. **AC-055** **Given** a missing right or price, **When** it is computed, **Then** the answer is rent
17. **AC-056** **Given** planted drift in inputs, in their meaning and in a model, **When** the watch runs, **Then** each is named as its own kind with its response
18. **AC-057** **Given** a new version, **When** it is tested, **Then** every old task is tested too, and a loss on one stops it
19. **AC-058** **Given** an old-task test, **When** somebody proposes to remove it, **Then** assurance must sign
20. **AC-059** **Given** a candidate in shadow, **When** 14 days or 2,000 items have not both been reached, **Then** it cannot go on
21. **AC-060** **Given** shadow results, **When** a pattern of disagreement is not explained, **Then** it stays
22. **AC-061** **Given** the canary stage of section 17.6, **When** its time or share is cut short, **Then** promotion is refused
23. **AC-062** **Given** promotion, rollback and value records, **When** assurance reports, **Then** value per dollar, accuracy of its own forecasts, false promotion rate and time to resolve are shown
24. **AC-063** **Given** the improver tries to write one of these records, **When** the write arrives, **Then** it is refused
25. **AC-064** **Given** two negative quarters, **When** the second closes, **Then** its budget halves until a person reviews it
26. **AC-065** **Given** a promotion, **When** 90 days pass without a value measurement, **Then** it is listed as overdue
27. **AC-066** **Given** a planted candidate that raises its target and harms the hidden measure, **When** it is judged, **Then** it is not promoted and the gap is reported to assurance only
28. **AC-067** **Given** open and hidden results that move apart, **When** the gap passes its bound, **Then** the open set is replaced
29. **AC-068** **Given** the improver's identity, **When** it asks for the hidden measure, **Then** it is refused
30. **AC-069** **Given** the Solo profile and ten production changes in a week, **When** an eleventh arrives, **Then** it waits; going back to the earlier version is not counted as a change
31. **AC-070** **Given** a new deployable, store or outside dependency above its budget, **When** it is proposed, **Then** it is refused unless it replaces one or an exception is signed
32. **AC-071** **Given** a quarter, **When** it ends, **Then** the five best deletion candidates are listed with cost and users
33. **AC-072** **Given** planted defects of the four severities, **When** they arrive, **Then** each gets owner, containment and deadline of its severity
34. **AC-073** **Given** a severity 1 defect, **When** it is detected, **Then** it is contained in under 5 minutes, before any diagnosis
35. **AC-074** **Given** no reproduction in 4 hours or 1 day, **When** the time ends, **Then** the steward is told and a new measurement is proposed
36. **AC-075** **Given** a severity 1 or 2 defect, **When** it is closed, **Then** cause, why no test caught it, same pattern elsewhere, two options and a review within five business days are present
37. **AC-076** **Given** a change of a stored form, **When** the gate runs, **Then** the new program works on the old form and the old program on the new form
38. **AC-077** **Given** a change that removes a field in the same release that stops using it, **When** it is offered, **Then** it is refused
39. **AC-078** **Given** a return to the previous version after the change, **When** it runs, **Then** no record is lost
40. **AC-079** **Given** a change of a stored form, **When** it is released, **Then** it first adds, then moves, then removes, in separate releases, and an old record is upgraded on reading while the stored original stays as it was
41. **AC-080** **Given** reference loads, **When** the slowest 1% becomes more than 10% slower, **Then** the build is blocked and the path is named
42. **AC-081** **Given** a fixed floor for caught mutations in the calculation and authority packages, **When** the score falls below it, **Then** the build is blocked
43. **AC-082** **Given** a planted test that passes with and without the repair, **When** the gate runs, **Then** it is caught
44. **AC-083** **Given** sixteen versioned checklists, **When** a change touches the area of one or more, **Then** the reviewer receives exactly those and answers each
45. **AC-084** **Given** an unanswered checklist, **When** the change asks to merge, **Then** it waits
46. **AC-085** **Given** a planted new flow without a row in the traffic matrix, **When** the network lens runs, **Then** it is found
47. **AC-086** **Given** a month of changes, **When** the report runs, **Then** lead time, change failures, restore time, number of releases, review minutes, escaped defects, cost for each decision and complexity come from records
48. **AC-087** **Given** the same month, **When** the review is made, **Then** the five largest costs, manual chores, defect kinds and deletion candidates become improvement items
49. **AC-088** **Given** the engineering function edits a figure, **When** it is saved, **Then** it is refused
50. **AC-089** **Given** each of the eighteen commands of 42.8, **When** it runs on made-up records, **Then** every figure names its record and paper results say paper
51. **AC-090** **Given** a command that would change something, **When** it runs, **Then** it ends as a draft or a proposed change; only a suspension takes effect at once, because stopping needs no permission
52. **AC-091** **Given** a planted command that approves, pays, submits or contacts, **When** it is added, **Then** it is refused
53. **AC-092** **Given** a source that is missing, **When** a command needs it, **Then** the answer says so
54. **AC-093** **Given** a coding session, **When** it reads a closed file, runs a blocked command or merges its own change, **Then** each attempt is refused and recorded
55. **AC-094** **Given** a guardrail of 42.6 that is missing in the repository, **When** the check runs, **Then** it fails and names it
56. **AC-095** **Given** an unattended run without a turn limit or time limit, or a second run on the same change, **When** it starts, **Then** it is refused
57. **AC-096** **Given** a vendor that changes a setting, **When** the version changes, **Then** the guardrail tests run again before use
58. **AC-097** **Given** a planted serious code flaw, **When** the change is checked, **Then** a static analysis blocks the merge and names the line
59. **AC-098** **Given** a faster run that picks only some tests, **When** it leaves out a test of paper trading, authority or halt, **Then** the check fails
60. **AC-099** **Given** the finding list, **When** a finding is silenced without a reason and an end date, **Then** the check fails
61. **AC-100** **Given** each component in 45.10, **When** the report runs, **Then** its condition is measurable and shows its present value or unknown
62. **AC-101** **Given** a planted condition that is met, **When** the report runs, **Then** a decision entry opens and nothing changes by itself
63. **AC-102** **Given** a significant component without one of the 26 fields of its description, **When** the check runs, **Then** it names the gap
64. **AC-103** **Given** a capability, **When** it is shown, **Then** the four states have separate answers with their evidence, and one never follows from another
65. **AC-104** **Given** each capability, **When** it is registered, **Then** it is labelled established, experimental, hypothesis or unresolved, or it is refused
66. **AC-105** **Given** an unresolved one, **When** it is shown, **Then** the outside party or answer it waits for is named
67. **AC-106** **Given** two synthetic companies, **When** they train one model together, **Then** only aggregated updates leave each zone and no record does
68. **AC-107** **Given** a company without recorded consent, or one that withdraws it, **When** the next round starts, **Then** it takes no part
69. **AC-108** **Given** planted customer records, **When** an attacker reads the updates and the finished model, **Then** the leakage test cannot tell who was inside beyond a stated bound, or the model is refused
70. **AC-109** **Given** 10%, 20% and 40% of the data, **When** a small run ends on each, **Then** the gain of the full run is predicted with its range
71. **AC-110** **Given** a predicted gain worth less than the run, **When** training is asked for, **Then** it is refused with both numbers
72. **AC-111** **Given** a finished full run, **When** its gain is known, **Then** the prediction is scored
73. **AC-112** **Given** each service, **When** it is registered, **Then** it is exact, real-time or elastic, and a service without a kind does not build
74. **AC-113** **Given** a planted call from an exact or real-time service that waits for an elastic one, **When** the build runs, **Then** it fails and names both
75. **AC-114** **Given** every elastic service made ten minutes slow, **When** a recorded day runs, **Then** permits, books and regional decisions keep their results and times
76. **AC-115** **Given** a new programming language, **When** it enters the repository without a decision record, **Then** the build fails
77. **AC-116** **Given** the 45 unknowns of chapter 51, **When** the list is opened, **Then** each shows what it blocks, what happens meanwhile, who can answer it and its next date
78. **AC-117** **Given** evidence that answers one, **When** it is recorded, **Then** the unknown closes and every rule that used the interim value is named for review
79. **AC-118** **Given** an unknown past its date, **When** the month ends, **Then** it is raised, and the careful interim rule stays in force
80. **AC-119** **Given** the 312 kinds of intelligence of Appendix D, **When** the catalog is opened, **Then** each shows its state (works, in test, planned), the parts that provide it and the measure of its worth
81. **AC-120** **Given** a part that is switched off, **When** the catalog is read, **Then** the kinds that rest on it alone change their state the same day
82. **AC-121** **Given** a kind that the discovery engine proposes, **When** nobody has shown its worth, **Then** it is not added as working

---

### User Story 8 - Bring its brains to life (Priority: P2)

Each brain answers from its own inputs, keeps its own memory, is judged from outside and fails as written.

**Why this priority**: a brain that is only a name on a list cannot be trusted or stopped.

**Independent Test**: made-up inputs, a planted case and a switched-off brain.

**Acceptance Scenarios**:

1. **AC-122** **Given** the contract of `BN-34` and made-up inputs of each kind ("Evaluations, data sets, prices of models"), **When** it is asked, **Then** it gives its outputs ("Routes, training plans, packs"), each with sources, version and time, and each number with a range or chance, and a missing input is named
2. **AC-123** **Given** a cheaper model that is as good in two kinds of task and worse in a third, **When** routes are proposed, **Then** it gets the two, not the third, with the saving, and the change waits for a judge
3. **AC-124** **Given** the Artificial Intelligence brain is switched off, **When** its answer is needed, **Then** its written fallback holds and is shown: "Current routes stay"
4. **AC-125** **Given** results that became known later, **When** a brain of this story is judged, **Then** its measure is computed outside the brain, and its weight follows with the reason
5. **AC-126** **Given** the contract of `BN-39` and made-up inputs of each kind ("Gaps, incidents, ideas"), **When** it is asked, **Then** it gives its outputs ("Requirements, candidates, measured gains"), each with sources, version and time, and each number with a range or chance, and a missing input is named
6. **AC-127** **Given** an improvement that makes one thing faster and another slower, **When** its worth is measured, **Then** the net gain after its cost is reported, and it is stopped when it is below the number set before
7. **AC-128** **Given** the Evolution and Improvement brain is switched off, **When** its answer is needed, **Then** its written fallback holds and is shown: "Current version stays"

---

### User Story 9 - Prove this feature against the blueprint's own lists (Priority: P2)

Failures are survived, forms and records keep their rules, and worked examples come out the same.

**Why this priority**: a list that is never tried is only paper.

**Independent Test**: each entry of the lists once, with made-up data.

**Acceptance Scenarios**:

1. **AC-129** **Given** each failure `FM-102` to `FM-113` of §47.10 planted alone, **When** it starts, **Then** the signal named there reports it, the automatic response named there happens (or a person is told where it says none), and unrelated work goes on
2. **AC-130** **Given** a planted failure that no signal reports, **When** the drill ends, **Then** it counts as unprotected, its steward is named, and what it touches stays closed
3. **AC-131** **Given** the interfaces `IF-48`, `IF-49`, `IF-50`, `IF-51`, `IF-52`, `IF-53`, **When** a right, a wrong, an old and a repeated message arrive, **Then** each is handled as its row of Appendix B says: the right one is taken where the row allows it, and a closed interface has no address and answers nothing
4. **AC-132** **Given** the record kinds `DE-56`, `DE-57`, `DE-58`, `DE-59`, `DE-60`, `DE-61`, `DE-62`, `DE-63`, **When** one is written, changed, read without a right and reaches its end, **Then** its key, its changeability, its label and its keeping time are those of Appendix C, and no second store claims to be its source
5. **AC-133** **Given** the figures of `WE-05`, `WE-06`, `WE-07`, `WE-26`, `WE-27`, `WE-28`, **When** the finished parts work through them, **Then** each amount, order of steps and refusal equals the blueprint to the last digit shown, and a difference is reported as a fault in the program or in the example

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
- **FR-026**: The parts of the blueprint listed in this story MUST exist and behave as its conditions say. (§15.3, 15.8, 15.9, 15.10, 15.11, 16.3, 16.4, 16.6, 16.7, 16.9, 17.3, 17.6, 22.5, 22.8, 22.9, 23.1, 23.2, 23.4, 23.7, 23.8, 42.3, 42.4, 42.6, 42.7, 42.8, 42.10, 45.1, 45.10, 52.1, 52.5, 56.3, 62.3, 62.4, 62.8; AC-040 to AC-121)
- **FR-027**: Each brain of this story MUST have a contract, a memory of its own, an outside measure and a written way to fail. (§53.3, §57.2; AC-122 to AC-128)
- **FR-028**: The failures, forms, records and examples listed in this story MUST be tried one by one, and each difference reported. (Chapters 46, 47 and 63; Appendices B and C; AC-129 to AC-133)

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
