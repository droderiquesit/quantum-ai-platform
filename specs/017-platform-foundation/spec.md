# Feature Specification: Platform Foundation

**Feature Key**: `ALG-PLATFORM` (product outcome `PO-17`)

**Feature Branch**: none; the package lives in `specs/017-platform-foundation`

**Created**: 2027-01-01

**Status**: Draft

**Input**: "Everything runs privately, observably and recoverably." Governing source: `docs/blueprint-v4.md`, chapters 4, 5, 6, 33, 34, 37, 38 and 43, components `FN-01` to `FN-11`.

## Purpose, actors and scope

Every other feature stands on this one. Work that takes months must survive a restart. Accounts must not expire unnoticed. Data must leave only through a listed door. A failure must be visible, and a lost database must be replaceable. This phase describes and tests these on paper and on a local machine. It applies nothing to the cloud.

| Actor | May | May not |
|---|---|---|
| Platform steward | Propose settings as reviewed changes; run drills | Change a live setting by hand; hold standing rights to control areas |
| Component | Use its own identity for its own work | Use another's identity; reach the internet without a listed door |
| Agent | Use tools named for one run | Hold a secret, a standing identity or a way out |
| Owner | Open accounts, accept terms, approve applying a change | Be imitated by software |

**In scope**: long-running work, the register of accounts, secrets, messages between parts, telemetry and alarms, backups, the layout of accounts and networks, doors in and out, identities, the daily comparison of settings with their reviewed form, forecasts of limited resources, and a short list of safe repairs.

**Out of scope**: applying any change, buying any service, proving a restore (`ALG-ASSURE`), the halt (`ALG-AUTH`), deployments (`ALG-EFFECT`), and building images (`ALG-EVOLVE`).

**Terms**: A *workflow* is a named sequence of steps that may last from minutes to a year. An *idempotency key* marks a step so that repeating it changes nothing. A *canary secret* is a worthless planted secret whose appearance proves a leak. *Drift* is a difference between a live setting and its reviewed form. A *dead letter* is a message that could not be handled.

## Clarifications

### Session 2027-01-01

Answers come from the governing source, not from the owner.

- Q: Does this phase change the cloud? → A: No. Changes are written and checked; applying them is a separate approval. FR-012.
- Q: Is a late scheduled run repeated? → A: It runs late, once, because each step has a key (§37.5). FR-001.
- Q: Which workflows are built here? → A: The means to run them. The 40 definitions belong to the features they serve. FR-002.
- Q: May an agent ever read a secret? → A: No, not even for a tool it uses (§33.4). FR-008.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Work that survives a restart (Priority: P1)

Each long task is a stored sequence with an owner, and continues where it stopped.

**Why this priority**: a nine-month purchase cannot live in memory.

**Independent Test**: kill a workflow at every step.

**Acceptance Scenarios**:

1. **AC-001** **Given** a workflow killed at any step, **When** it restarts, **Then** the records equal those of an uninterrupted run
2. **AC-002** **Given** a definition without trigger, owner, prerequisites, budget, key, time limit, retries, escalation or stop condition, **When** it is registered, **Then** it is refused, naming what is missing
3. **AC-003** **Given** a wait of a year, or for a person, **When** time passes and the software is replaced, **Then** the wait ends correctly under the version it started with
4. **AC-004** **Given** a step that fails for good, **When** its retries end, **Then** its declared compensation runs once, and the escalation reaches its level
5. **AC-005** **Given** workflows that protect money, **When** the scheduler is down, **Then** the events themselves still start them

---

### User Story 2 - Messages that are not lost (Priority: P1)

State and its message are written together, and a message nobody can handle has an owner.

**Why this priority**: two parts that disagree are worse than one that stopped.

**Independent Test**: crash between the record and the message.

**Acceptance Scenarios**:

1. **AC-006** **Given** a crash between a state change and its message, **When** the part restarts, **Then** both exist or neither does
2. **AC-007** **Given** the same message delivered twice, or out of order, **When** it is handled, **Then** the result is the same
3. **AC-008** **Given** a message of an unknown or incompatible form, **When** it arrives, **Then** it is refused and kept as a dead letter
4. **AC-009** **Given** a dead letter older than its limit, **When** the check runs, **Then** its named owner is told, and it can be replayed
5. **AC-033** **Given** a new version of a message type, **When** a program would send it, **Then** it has a registered shape, an order key and a proof that old readers still work, or it is refused.

---

### User Story 3 - Accounts and secrets under control (Priority: P1)

Every outside account is registered, and every secret has one user.

**Why this priority**: the forgotten account is the open door.

**Independent Test**: compare the register with a synthetic bill.

**Acceptance Scenarios**:

1. **AC-010** **Given** an account, **When** it is registered, **Then** holder, administrators, way to recover, renewal date and scope are required, and no secret is ever stored
2. **AC-011** **Given** a charge, secret or identity without a registered account, **When** the monthly census runs, **Then** it is reported, and settled within five business days
3. **AC-012** **Given** an important account that recovers only through itself, or a renewal coming near, **When** the daily check runs, **Then** it is reported in time
4. **AC-013** **Given** a canary secret that appears in a prompt, log, trace, record or repository, **When** the scan runs, **Then** it is an incident of the highest severity
5. **AC-014** **Given** a secret that is replaced, **When** both versions overlap, **Then** no request fails
6. **AC-026** **Given** sealed emergency access, **When** it is opened, **Then** two separate ways tell the owner, it ends within 60 minutes, and each action is listed for review.
7. **AC-027** **Given** a person with raised rights, or a right nobody reviewed for a quarter, **When** 60 minutes or the quarter end, **Then** the right ends.
8. **AC-028** **Given** a signing or encryption key, **When** its period ends, **Then** a new one takes over without an interruption, and the yearly list of methods and keys is current.
9. **AC-029** **Given** a provider the enterprise depends on, **When** the yearly review is due, **Then** a written way to leave it exists, with the time and cost, or its absence is shown.

---

### User Story 4 - See everything, leak nothing (Priority: P1)

One identifier follows a request from the phone to the receipt, and secrets never enter a log.

**Why this priority**: a control that nobody can see is unproven.

**Independent Test**: follow one request, then silence the telemetry.

**Acceptance Scenarios**:

1. **AC-015** **Given** a request with an effect, **When** its identifier is looked up, **Then** every step from request to receipt and ledger appears in order
2. **AC-016** **Given** a secret or a restricted value on its way into a log, trace or label, **When** it is written, **Then** it is removed at the source
3. **AC-017** **Given** telemetry that stops arriving, **When** 15 minutes pass, **Then** new exposure stops and the steward is told
4. **AC-018** **Given** each service objective, **When** it is measured, **Then** the figure comes from outside the part it describes, and its alarm has an owner and a runbook
5. **AC-032** **Given** telemetry that has stopped arriving, **When** the loss is found, **Then** model calls stop, while books, limits and duties go on.
6. **AC-034** **Given** one of the five grave signals, which are a false signature, an effect without a permit, a broken record, a silent halt and lost telemetry, **When** it happens while the platform itself is down, **Then** the cloud provider's own alarm reaches the owner.

---

### User Story 5 - Doors and walls that are checked (Priority: P2)

The layout of accounts, networks and rights is written down, and each rule refuses a planted mistake.

**Why this priority**: a path that does not exist cannot be left open.

**Independent Test**: test the written layout with planted mistakes.

**Acceptance Scenarios**:

1. **AC-019** **Given** a planted public entrance, route out, standing right or downloaded key, **When** the written layout is checked, **Then** it is refused, and the correct layout is accepted
2. **AC-020** **Given** a request to leave through the door, **When** it is made, **Then** only a registered destination passes, matched exactly and within its size limit
3. **AC-021** **Given** each pair of areas that must never connect, **When** the layout is checked, **Then** no written path joins them
4. **AC-022** **Given** a live setting that differs from its reviewed form, **When** the daily comparison runs, **Then** it is reported with an owner, and nothing is changed automatically
5. **AC-030** **Given** a protected setting loosened outside the reviewed path, **When** it is found, **Then** a halt of effects (`H2`) is asked for and the signed value is ready for one approval.

---

### User Story 6 - Copies that nobody can erase (Priority: P2)

Copies live elsewhere, and the identity that makes them cannot delete them.

**Why this priority**: an attacker deletes the backup first.

**Independent Test**: try to delete a copy with every identity.

**Acceptance Scenarios**:

1. **AC-023** **Given** any identity that can change the original, **When** it tries to delete or shorten a copy, **Then** it is refused
2. **AC-024** **Given** a copy that is late, missing or unreadable, **When** the daily check runs, **Then** it is reported the same day
3. **AC-025** **Given** a full rebuild from the repository, copies and offline keys, **When** it is rehearsed locally, **Then** it succeeds from the written steps
4. **AC-031** **Given** a flaw found in a dependency, **When** the platform must be rebuilt, **Then** an image built before the flaw and kept for 90 days is used.
5. **AC-035** **Given** the code repository, **When** each night, **Then** a complete copy is stored outside its host.

---

### User Story 7 - Technology that looks after itself (Priority: P3)

The platform forecasts what will run out, opens work before something fails, and repairs only what is on a rehearsed list.

**Why this priority**: one person cannot watch every quota, certificate and version.

**Independent Test**: give it a synthetic history in which a quota fills, a certificate ends and a part fails.

**Acceptance Scenarios**:

1. **AC-036** **Given** the recorded use of each limited resource, **When** the weekly forecast runs, **Then** it states the expected use at 7, 30 and 90 days with its error, and a limit that would be passed opens work with an owner
2. **AC-037** **Given** a certificate, quota, disk, queue, version or contract with an end, **When** its lead time begins, **Then** work is opened before the end, and an unknown end is listed as unknown
3. **AC-038** **Given** a fault with a listed repair, **When** it is found, **Then** the repair runs inside its standing permission, is checked and can be undone, and after three attempts a person is asked. In this phase it runs against stand-ins only
4. **AC-039** **Given** a fault without a listed repair, **When** it is found, **Then** nothing is changed, and the report names recent changes and dependencies and marks each cause *proved* or *suspected*
5. **AC-040** **Given** a debt or a repeated fault, **When** it is reviewed, **Then** it becomes an item with its yearly cost in hours, incidents and risk, and no code is changed by this feature

---

### User Story 8 - Keep the working rules of earlier designs (Priority: P2)

Small rules that older designs had worked out are built here and tested one by one.

**Why this priority**: each prevents a loss that somebody already thought of.

**Independent Test**: one made-up case for each rule.

**Acceptance Scenarios**:

1. **AC-041** **Given** the rules `RR-A06`, `RR-A07`, `RR-A08`, `RR-A09`, `RR-A10`, `RR-A11`, `RR-A12`, `RR-A20` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
2. **AC-042** **Given** the rules `RR-A25`, `RR-A29`, `RR-A30`, `RR-A33`, `RR-A34`, `RR-A36`, `RR-A37` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
3. **AC-043** **Given** a number in one of these rules, **When** it changes, **Then** the change has a date and its evidence, a looser one waits for the owner, and of two differing rules the stricter one holds

---

### User Story 9 - Close what a full reading found missing (Priority: P2)

Parts of the blueprint that no story above covers.

**Why this priority**: the blueprint asks for it and no task built it.

**Independent Test**: the made-up case named in each condition.

**Acceptance Scenarios**:

1. **AC-044** **Given** the written layout and the traffic matrix, **When** they are compared, **Then** every allowed flow has a rule and every rule has a flow in the matrix
2. **AC-045** **Given** a forbidden path, **When** any single layer that blocks it is removed in a test copy, **Then** another layer still blocks it
3. **AC-046** **Given** a planted rule that no matrix line asks for, **When** the check runs, **Then** it fails and names the rule
4. **AC-047** **Given** a program in a closed zone, **When** it asks for a name that is not on its list, **Then** the lookup is refused, recorded and reported
5. **AC-048** **Given** the written layout, **When** it is checked, **Then** signed name records, the limit on who may issue certificates and a minimum of TLS 1.2 are present
6. **AC-049** **Given** a database address with a wrong certificate, **When** a program connects, **Then** it refuses
7. **AC-050** **Given** the written layout, **When** one of the organization rules of section 4.3 is missing or relaxed, **Then** the check fails and names it
8. **AC-051** **Given** a changed perimeter, **When** it is proposed, **Then** the record shows a trial run and its refused calls before enforcement
9. **AC-052** **Given** the correct layout, **When** it is checked, **Then** it is accepted
10. **AC-053** **Given** recorded flow samples, **When** a closed zone tries a refused exit, **Then** an alert with an owner is raised
11. **AC-054** **Given** 30 days of samples, **When** bytes sent out pass three times their maximum, **Then** it is reported
12. **AC-055** **Given** a public entrance that nobody declared, **When** the samples are read, **Then** it is reported
13. **AC-056** **Given** the formula and profiles of section 4.5, **When** the plan is computed, **Then** each zone and region gets its range and no two overlap
14. **AC-057** **Given** a planted overlap or a range that is too small, **When** the check runs, **Then** it fails and names both ranges
15. **AC-058** **Given** the written Terraform layout, **When** it is compared, **Then** its ranges equal the plan or the difference is listed
16. **AC-059** **Given** a running test system, **When** each service outside authority is stopped in turn, **Then** the books balance, limits answer, duties show and the brake works
17. **AC-060** **Given** a planted dependency of the authority core on a helper, **When** the test runs, **Then** it fails and names it
18. **AC-061** **Given** the service list grows, **When** a service has no such test, **Then** the check fails
19. **AC-062** **Given** the triggers of sections 5.5, 5.6, 6.14 and 12.12, **When** the monthly report runs, **Then** each shows its present value, its limit and its source
20. **AC-063** **Given** a passed trigger, **When** the report is made, **Then** a proposal is opened and nothing moves by itself
21. **AC-064** **Given** a missing reading, **When** the report is made, **Then** it says unknown and not fine
22. **AC-065** **Given** a call on behalf of a person, **When** the program is allowed and the person is not, **Then** it is refused
23. **AC-066** **Given** the reverse case, **When** it is checked, **Then** it is refused too
24. **AC-067** **Given** a call without a person, **When** the action needs one, **Then** it is refused
25. **AC-068** **Given** an allowed call, **When** the record is read, **Then** both identities stand in it
26. **AC-069** **Given** two writers who read the same version, **When** both write, **Then** one succeeds and the other is refused with the newer version named
27. **AC-070** **Given** the same record, version and step sent twice, **When** both arrive, **Then** the result exists once
28. **AC-071** **Given** 1,000 random orders of writers, **When** they end, **Then** no accepted change is lost
29. **AC-072** **Given** one record of each class, **When** it is stored, **Then** its key and access record are as the table of 33.4 says
30. **AC-073** **Given** a Restricted record, **When** it leaves its own company or deal, **Then** it is refused
31. **AC-074** **Given** data without a class, **When** it arrives, **Then** it is treated as Restricted
32. **AC-075** **Given** a result made from two classes, **When** it is stored, **Then** it takes the stricter one
33. **AC-076** **Given** the built system, **When** the list is made, **Then** each signature, key exchange and stored secret shows method, key size, lifetime and owner
34. **AC-077** **Given** a use that the list does not hold, **When** the check runs, **Then** it fails and names the place
35. **AC-078** **Given** a use that must stay safe longer than its method, **When** the yearly review runs, **Then** an improvement item is opened
36. **AC-079** **Given** each step, **When** its evidence or approval is missing, **Then** the next step is refused
37. **AC-080** **Given** an identity check, signature, acceptance of terms or human challenge, **When** software tries it, **Then** it is refused and a prepared checklist is given to the person
38. **AC-081** **Given** a new credential, **When** it is made, **Then** it has the narrowest scope, one consumer and a provider cap at 110% of its envelope
39. **AC-082** **Given** the last step, **When** it ends, **Then** export, billing, entrance and closure are confirmed
40. **AC-083** **Given** the recovery graph, **When** the daily check runs, **Then** each account of tier A that the successor cannot recover is named
41. **AC-084** **Given** a domain without a registrar lock or with less than a year left, **When** it is checked, **Then** it is raised
42. **AC-085** **Given** a planted mail sender, secret and charge, **When** the census runs, **Then** each is found
43. **AC-086** **Given** 180 days without use, **When** nobody keeps the account with a reason, **Then** its retirement is proposed
44. **AC-087** **Given** requests that touch authority, effects, the ledger or end in an error, **When** they run, **Then** every one of their traces is kept, and the others are sampled at 10%
45. **AC-088** **Given** a planted loss above 0.1% of telemetry, **When** the check runs, **Then** it is reported with the part that lost it
46. **AC-089** **Given** any running part, **When** its page is read, **Then** it shows rate, errors, times at 50, 95 and 99%, queue depth, budget used, refusals and version
47. **AC-090** **Given** telemetry cost above 8% of the monthly ceiling, **When** the month is counted, **Then** it is reported with the largest lines
48. **AC-091** **Given** 2% of a month's error budget spent in one hour, **When** the signal arrives on a test clock, **Then** E3 is raised within ten minutes, and 5% in six hours raises E2
49. **AC-092** **Given** more than half the budget spent before the middle of the window, **When** an L4 change to that service is offered, **Then** it needs a reliability review first
50. **AC-093** **Given** an alarm that fired more than twice in a month without an action, **When** the month ends, **Then** its repair or removal is proposed
51. **AC-094** **Given** each path in the load table of 38.6, **When** its stated load runs locally, **Then** the result is shown with its conditions beside the target, or as not measured
52. **AC-095** **Given** a load that is raised step by step, **When** something fails, **Then** the first limit reached is named with its value
53. **AC-096** **Given** a streaming benchmark for each processor core, **When** it ends, **Then** the assumed cost range for streaming is replaced by the measured one
54. **AC-097** **Given** the reduced setup of 40.5 started locally, **When** all tests of the invariants run, **Then** they pass as in the normal setup
55. **AC-098** **Given** its list of parts, **When** the cost is computed, **Then** the total equals the published one
56. **AC-099** **Given** a D2 or higher decision without a challenge from a second model vendor, **When** it is prepared, **Then** it waits for the owner's own analysis
57. **AC-100** **Given** weaker separation than in the normal setup, **When** it is configured, **Then** it needs the owner's signed decision
58. **AC-101** **Given** the Solo, Portfolio and Distributed settings, **When** they are compared, **Then** only placement and scale differ, and any other difference is refused
59. **AC-102** **Given** each profile started on stand-ins, **When** the invariant, authority and paper-trading tests run, **Then** the results are the same in all three
60. **AC-103** **Given** a made-up enterprise that moves from Solo to Portfolio and back, **When** the move ends, **Then** records, balances and chain are equal
61. **AC-104** **Given** a proposed move, **When** no trigger evidence and no decision are recorded, **Then** it is refused
62. **AC-105** **Given** each interface that can refuse, **When** it refuses, **Then** the answer has a code, a reason and a next step
63. **AC-106** **Given** a planted refusal without a next step, **When** the build runs, **Then** it fails and names the interface
64. **AC-107** **Given** an input that is not available, **When** an answer is asked for, **Then** it says that nothing was done and never guesses

---

### User Story 10 - Bring its brains to life (Priority: P2)

Each brain answers from its own inputs, keeps its own memory, is judged from outside and fails as written.

**Why this priority**: a brain that is only a name on a list cannot be trusted or stopped.

**Independent Test**: made-up inputs, a planted case and a switched-off brain.

**Acceptance Scenarios**:

1. **AC-108** **Given** the contract of `BN-31` and made-up inputs of each kind ("Telemetry, costs, releases, radar"), **When** it is asked, **Then** it gives its outputs ("Diagnoses, capacity, build or buy advice"), each with sources, version and time, and each number with a range or chance, and a missing input is named
2. **AC-109** **Given** a slow store that makes three other parts late, **When** the lateness is looked into, **Then** the store is named as the cause and not the three, and the day it will be full is forecast
3. **AC-110** **Given** the Technology brain is switched off, **When** its answer is needed, **Then** its written fallback holds and is shown: "Alerts go straight to people"
4. **AC-111** **Given** results that became known later, **When** a brain of this story is judged, **Then** its measure is computed outside the brain, and its weight follows with the reason

---

### User Story 11 - Put every routine on the calendar (Priority: P1)

The forty routines of chapter 37 run by themselves, once, and say when they did not.

**Why this priority**: work that nobody starts is not done.

**Independent Test**: a test clock that runs a whole quarter.

**Acceptance Scenarios**:

1. **AC-112** **Given** the routines `WF-01`, `WF-02`, `WF-09` on a test clock, **When** their start comes, comes twice, or finds the work missing, **Then** each runs once for its key, tries again as chapter 37 says, tells the level named there and stops by its own rule
2. **AC-113** **Given** an item seen twice, a source later than twice its interval, a claim changed while it is read, **When** the routine runs, **Then** the result is the one chapter 37 writes for it, and no work is lost or done twice
3. **AC-114** **Given** a routine that misses its time, **When** the next check runs, **Then** the miss is shown with its last good run, and a skipped run never counts as done
4. **AC-115** **Given** the routines `WF-03`, `WF-15`, `WF-36` on a test clock, **When** their start comes, comes twice, or finds the work missing, **Then** each runs once for its key, tries again as chapter 37 says, tells the level named there and stops by its own rule
5. **AC-116** **Given** a check that fails half-way, a limit without an answer, a loan one quarter from a breach, **When** the routine runs, **Then** the result is the one chapter 37 writes for it, and no work is lost or done twice
6. **AC-117** **Given** the routines `WF-04`, `WF-13`, `WF-14`, `WF-16`, `WF-25`, `WF-32` on a test clock, **When** their start comes, comes twice, or finds the work missing, **Then** each runs once for its key, tries again as chapter 37 says, tells the level named there and stops by its own rule
7. **AC-118** **Given** a bank feed one day late, a receipt without a partner, a duty seven days away without money, a month that cannot close, **When** the routine runs, **Then** the result is the one chapter 37 writes for it, and no work is lost or done twice
8. **AC-119** **Given** the routines `WF-05`, `WF-06`, `WF-12`, `WF-20` on a test clock, **When** their start comes, comes twice, or finds the work missing, **Then** each runs once for its key, tries again as chapter 37 says, tells the level named there and stops by its own rule
9. **AC-120** **Given** a part that does not confirm a halt, a changed setting, a broken chain, a signal found twice, **When** the routine runs, **Then** the result is the one chapter 37 writes for it, and no work is lost or done twice
10. **AC-121** **Given** the routines `WF-22`, `WF-23`, `WF-33`, `WF-37`, `WF-39`, `WF-40` on a test clock, **When** their start comes, comes twice, or finds the work missing, **Then** each runs once for its key, tries again as chapter 37 says, tells the level named there and stops by its own rule
11. **AC-122** **Given** a missed copy, a restore that fails, an unknown account, a right that should have ended, **When** the routine runs, **Then** the result is the one chapter 37 writes for it, and no work is lost or done twice
12. **AC-123** **Given** the routines `WF-07`, `WF-17`, `WF-18`, `WF-26` on a test clock, **When** their start comes, comes twice, or finds the work missing, **Then** each runs once for its key, tries again as chapter 37 says, tells the level named there and stops by its own rule
13. **AC-124** **Given** the same listing three times, a budget that ends half-way, a mandate that is missing, **When** the routine runs, **Then** the result is the one chapter 37 writes for it, and no work is lost or done twice
14. **AC-125** **Given** the routines `WF-24`, `WF-31`, `WF-35` on a test clock, **When** their start comes, comes twice, or finds the work missing, **Then** each runs once for its key, tries again as chapter 37 says, tells the level named there and stops by its own rule
15. **AC-126** **Given** a digest nobody opened for three days, a company that withdrew its consent, a missing owner setting, **When** the routine runs, **Then** the result is the one chapter 37 writes for it, and no work is lost or done twice
16. **AC-127** **Given** the routines `WF-10`, `WF-21`, `WF-34` on a test clock, **When** their start comes, comes twice, or finds the work missing, **Then** each runs once for its key, tries again as chapter 37 says, tells the level named there and stops by its own rule
17. **AC-128** **Given** a job at twice its estimate, a cost line without an owner, a month above its ceiling, **When** the routine runs, **Then** the result is the one chapter 37 writes for it, and no work is lost or done twice
18. **AC-129** **Given** the routines `WF-11`, `WF-19`, `WF-27`, `WF-30` on a test clock, **When** their start comes, comes twice, or finds the work missing, **Then** each runs once for its key, tries again as chapter 37 says, tells the level named there and stops by its own rule
19. **AC-130** **Given** a route that fails over, a question without a result, an experiment changed after its start, a model that got worse, **When** the routine runs, **Then** the result is the one chapter 37 writes for it, and no work is lost or done twice
20. **AC-131** **Given** the routines `WF-08`, `WF-28`, `WF-29`, `WF-38` on a test clock, **When** their start comes, comes twice, or finds the work missing, **Then** each runs once for its key, tries again as chapter 37 says, tells the level named there and stops by its own rule
21. **AC-132** **Given** ten alarms with one cause, a tool we use that will end, more than 15% of changes failing, **When** the routine runs, **Then** the result is the one chapter 37 writes for it, and no work is lost or done twice

---

### User Story 12 - Prove every allowed connection (Priority: P1)

Each connection of chapters 4 and 62 works as written and in no other way.

**Why this priority**: an open path that nobody tested is a way in.

**Independent Test**: the written layout and a local stand-in.

**Acceptance Scenarios**:

1. **AC-133** **Given** the connections `NF-01`, `NF-02`, `NF-03`, `NF-04`, `NF-05`, `NF-06`, `NF-60`, `NF-61` in the written layout, **When** each is tried with its own identity and with a wrong one, **Then** the first works, the second is refused, and the failure behavior of its row is seen
2. **AC-134** **Given** a wrong address, an old signature, a body too large, a person without the right device, **When** it is tried, **Then** it is refused and recorded, and nothing else stops
3. **AC-135** **Given** the connections `NF-07`, `NF-08`, `NF-09`, `NF-10`, `NF-11`, `NF-12` in the written layout, **When** each is tried with its own identity and with a wrong one, **Then** the first works, the second is refused, and the failure behavior of its row is seen
4. **AC-136** **Given** a host that is not on the list, a fetcher that tries to read, a message refused seven times, **When** it is tried, **Then** it is refused and recorded, and nothing else stops
5. **AC-137** **Given** the connections `NF-13`, `NF-14`, `NF-15`, `NF-16`, `NF-17`, `NF-18`, `NF-19`, `NF-20` in the written layout, **When** each is tried with its own identity and with a wrong one, **Then** the first works, the second is refused, and the failure behavior of its row is seen
6. **AC-138** **Given** a model call without a budget, a tool call without a token, the closed outside provider, the quantum way that must not exist, **When** it is tried, **Then** it is refused and recorded, and nothing else stops
7. **AC-139** **Given** the connections `NF-21`, `NF-22`, `NF-23`, `NF-24`, `NF-25`, `NF-26`, `NF-27`, `NF-28`, `NF-29`, `NF-30`, `NF-31`, `NF-32`, `NF-47`, `NF-48` in the written layout, **When** each is tried with its own identity and with a wrong one, **Then** the first works, the second is refused, and the failure behavior of its row is seen
8. **AC-140** **Given** an effect without a check, a signing key that is away, a halt that is not confirmed, **When** it is tried, **Then** it is refused and recorded, and nothing else stops
9. **AC-141** **Given** the connections `NF-33`, `NF-34`, `NF-35`, `NF-36`, `NF-37`, `NF-38`, `NF-39`, `NF-40`, `NF-41`, `NF-42`, `NF-49`, `NF-50`, `NF-51`, `NF-52` in the written layout, **When** each is tried with its own identity and with a wrong one, **Then** the first works, the second is refused, and the failure behavior of its row is seen
10. **AC-142** **Given** a builder that reads the hidden cases, a copy deleted by its maker, a build from another branch, **When** it is tried, **Then** it is refused and recorded, and nothing else stops
11. **AC-143** **Given** the connections `NF-43`, `NF-44`, `NF-45`, `NF-46`, `NF-53`, `NF-54`, `NF-55`, `NF-56`, `NF-57`, `NF-58`, `NF-59`, `NF-62` in the written layout, **When** each is tried with its own identity and with a wrong one, **Then** the first works, the second is refused, and the failure behavior of its row is seen
12. **AC-144** **Given** one company that calls another, a region that uses a neighbor's limits, a simulated venue reached without its gateway, **When** it is tried, **Then** it is refused and recorded, and nothing else stops

---

### User Story 13 - Measure every promise from outside (Priority: P2)

Each of the 27 service objectives is measured from signals outside the part it judges.

**Why this priority**: a service that grades itself always passes.

**Independent Test**: planted misses, one for each promise.

**Acceptance Scenarios**:

1. **AC-145** **Given** the objectives `SLO-01`, `SLO-02`, `SLO-13`, `SLO-25`, `SLO-26`, `SLO-27`, **When** signals from outside the service are read, **Then** each shows its value, its window, its target and how much may still go wrong, and an unmeasured one says *not measured*
2. **AC-146** **Given** slow reads, a notice after 16 seconds, a figure without a source, **When** the value is computed, **Then** the miss is counted and its owner is told
3. **AC-147** **Given** the objectives `SLO-03`, `SLO-04`, `SLO-05`, `SLO-09`, `SLO-19`, `SLO-24`, **When** signals from outside the service are read, **Then** each shows its value, its window, its target and how much may still go wrong, and an unmeasured one says *not measured*
4. **AC-148** **Given** a halt confirmed after 61 seconds, a permit after two seconds, a region cut off, **When** the value is computed, **Then** the miss is counted and its owner is told
5. **AC-149** **Given** the objectives `SLO-06`, `SLO-07`, `SLO-08`, `SLO-10`, `SLO-11`, `SLO-12`, `SLO-16`, `SLO-22`, **When** signals from outside the service are read, **Then** each shows its value, its window, its target and how much may still go wrong, and an unmeasured one says *not measured*
6. **AC-150** **Given** a cash break older than three business days, a source that is late, a run past its budget, **When** the value is computed, **Then** the miss is counted and its owner is told
7. **AC-151** **Given** the objectives `SLO-14`, `SLO-15`, `SLO-17`, `SLO-18`, `SLO-20`, `SLO-21`, `SLO-23`, **When** signals from outside the service are read, **Then** each shows its value, its window, its target and how much may still go wrong, and an unmeasured one says *not measured*
8. **AC-152** **Given** a copy that was never checked, a result that cannot be repeated, a speed claimed without its conditions, **When** the value is computed, **Then** the miss is counted and its owner is told

---

### User Story 14 - Prove this feature against the blueprint's own lists (Priority: P2)

Failures are survived, forms and records keep their rules, and worked examples come out the same.

**Why this priority**: a list that is never tried is only paper.

**Independent Test**: each entry of the lists once, with made-up data.

**Acceptance Scenarios**:

1. **AC-153** **Given** each failure `FM-088` to `FM-094` of §47.9 planted alone, **When** it starts, **Then** the signal named there reports it, the automatic response named there happens (or a person is told where it says none), and unrelated work goes on
2. **AC-154** **Given** a planted failure that no signal reports, **When** the drill ends, **Then** it counts as unprotected, its steward is named, and what it touches stays closed
3. **AC-155** **Given** each failure `FM-095` to `FM-101` of §47.9 planted alone, **When** it starts, **Then** the signal named there reports it, the automatic response named there happens (or a person is told where it says none), and unrelated work goes on
4. **AC-156** **Given** the interfaces `IF-57`, `IF-58`, `IF-59`, `IF-60`, `IF-61`, **When** a right, a wrong, an old and a repeated message arrive, **Then** each is handled as its row of Appendix B says: the right one is taken where the row allows it, and a closed interface has no address and answers nothing
5. **AC-157** **Given** the record kinds `DE-71`, `DE-72`, `DE-73`, `DE-74`, `DE-75`, `DE-76`, **When** one is written, changed, read without a right and reaches its end, **Then** its key, its changeability, its label and its keeping time are those of Appendix C, and no second store claims to be its source
6. **AC-158** **Given** the figures of `WE-32`, `WE-33`, `WE-48`, **When** the finished parts work through them, **Then** each amount, order of steps and refusal equals the blueprint to the last digit shown, and a difference is reported as a fault in the program or in the example

### Edge Cases

- The register of accounts is down: the printed calendar still shows renewals and recovery.
- Two workers take the same step: one wins, and the other does nothing.
- The clock moves back or the zone changes: waits use recorded instants, never local time.
- The secret detector is down: calls to models stop, since nothing could be screened.
- A provider changes its terms: the account waits for a person.

## Requirements *(mandatory)*

### Functional Requirements

Long work

- **FR-001**: Every workflow step MUST be stored, keyed and resumable. (AC-001, AC-005)
- **FR-002**: Every definition MUST declare its required parts and keep its version for running work. (AC-002, AC-003)
- **FR-003**: A failed step MUST compensate once and escalate. (AC-004)

Messages

- **FR-004**: State and message MUST be written together, and handling MUST be repeatable. (AC-006, AC-007)
- **FR-005**: Unknown forms MUST be refused, and dead letters MUST have an owner and an age limit. (AC-008, AC-009)

Accounts and secrets

- **FR-006**: Every account MUST be registered without its secret and compared monthly. (AC-010, AC-011)
- **FR-007**: Recovery and renewal MUST be checked daily. (AC-012)
- **FR-008**: Secrets MUST never leave their store, and a planted one MUST reveal a leak. (AC-013, AC-014)

Visibility

- **FR-009**: One identifier MUST follow a request end to end, without sensitive values. (AC-015, AC-016)
- **FR-010**: Silence MUST be treated as a failure. (AC-017)
- **FR-011**: Objectives MUST be measured from outside, with an owner and a runbook. (AC-018)

Walls

- **FR-012**: The written layout MUST refuse each planted mistake and accept the correct form. (AC-019, AC-021)
- **FR-013**: Traffic out MUST pass one door with an exact list from the source register. (AC-020)
- **FR-014**: Drift MUST be reported daily. (AC-022)

Copies

- **FR-015**: Copies MUST be out of reach of the identities that change the originals. (AC-023, AC-024)
- **FR-016**: The platform MUST be rebuildable from what is written down. (AC-025)

Added after the coverage review

- **FR-017**: Emergency access MUST be sealed, short and loud, and rehearsed. (AC-026)
- **FR-018**: Raised rights MUST end by themselves, and all rights MUST be reviewed each quarter. (AC-027)
- **FR-019**: Keys MUST be replaced on schedule and listed each year. (AC-028)
- **FR-020**: Every important provider MUST have a way out. (AC-029)
- **FR-021**: A loosened setting MUST stop new exposure until it is put back. (AC-030)
- **FR-022**: Clean images MUST be kept for 90 days. (AC-031)
- **FR-023**: Model calls MUST stop when nobody can see them. (AC-032)

Added after the coverage review

- **FR-024**: Every message type MUST be registered before use. (AC-033)
- **FR-025**: Grave alarms MUST also travel without the platform. (AC-034)
- **FR-026**: The code MUST have a copy outside its host. (AC-035)

Added with Part X of the blueprint

- **FR-027**: Limited resources MUST be forecast, and work MUST open before a limit or an end is reached. (§62.7; AC-036, AC-037)
- **FR-028**: A repair MUST be listed, reversible, rehearsed and permitted, and MUST stop after three attempts. (§62.7; AC-038)
- **FR-029**: A fault without a listed repair MUST go to a person, with causes marked as proved or suspected. (§62.7; AC-039, AC-040)
- **FR-030**: The working rules of chapter 66 assigned to this feature MUST each be enforced and named in the answer. (§66; AC-041, AC-042, AC-043)
- **FR-031**: The parts of the blueprint listed in this story MUST exist and behave as its conditions say. (§3.3, 3.11, 4.3, 4.5, 4.6, 4.7, 4.8, 4.9, 4.11, 4.12, 4.14, 5.5, 5.6, 5.9, 6.4, 6.8, 6.12, 6.14, 12.12, 18.8, 22.7, 33.4, 34.2, 34.3, 34.4, 34.5, 34.6, 38.2, 38.3, 38.5, 38.6, 38.7, 38.8, 40.5, 40.8, 43.2, 43.7, 45.1, 45.2, 45.7, 48.4; AC-044 to AC-107)
- **FR-032**: Each brain of this story MUST have a contract, a memory of its own, an outside measure and a written way to fail. (§53.3, §57.2; AC-108 to AC-111)
- **FR-033**: Each routine of chapter 37 MUST start, repeat, escalate and stop as written. (§37.2, §37.3; AC-112 to AC-132)
- **FR-034**: Each allowed connection MUST work with its own identity, and in no other way. (§4.8, §62.2; AC-133 to AC-144)
- **FR-035**: Each service objective MUST be measured outside the part it judges. (§38.4; AC-145 to AC-152)
- **FR-036**: The failures, forms, records and examples listed in this story MUST be tried one by one, and each difference reported. (Chapters 46, 47 and 63; Appendices B and C; AC-153 to AC-158)

### Key Entities

- **Workflow definition**: version, trigger, owner, steps, limits, escalation, stop condition.
- **Workflow run**: definition version, current step, timers, outcomes.
- **Message**: identifier, form and version, subject, cause, digest.
- **Dead letter**: message, reason, owner, age.
- **Account**: provider, holder, administrators, recovery way, renewal, scope, tier.
- **Secret reference**: name, account, one user, age, overlap.
- **Objective**: indicator, target, owner, runbook.
- **Copy**: store, time, place, checked at.
- **Drift finding**: setting, reviewed value, live value, owner.
- **Resource forecast**: resource, limit, expected use at three dates, error, owner.
- **Listed repair**: fault, action, undo, check, permission, attempts.

### Terms and limits

Section numbers are those of the blueprint. "Proposed" marks a value of this specification that the owner may change.

- **Nine properties**: trigger, owner, prerequisites, budget, key against repetition, time limit, retries, escalation, stop condition.
- **Accounts**: the fourteen classes of §34.2, each with its tier. An account in no class counts as tier A until a person decides.
- **Restricted value**: anything of the classes confidential, restricted or secret in §33.4.
- **Limit of a dead letter**: older than 2 days is reported; money topics, 4 hours (§12.9); authority and effect messages, 1 hour (proposed).
- **What is live today is not known** from this repository. `ALG-PLATFORM-ACCOUNTS-01` and `ALG-PLATFORM-DRIFT-01` find out, with a person who can read the cloud.

## Success Criteria *(mandatory)*

### Measurable Outcomes

Targets come from the blueprint's design values. None has been measured.

- **SC-001**: Killing a workflow at every step gives the same records each time.
- **SC-002**: No accepted message is lost across 1,000 injected crashes.
- **SC-003**: Every planted mistake in the layout is refused, and the correct layout passes.
- **SC-004**: No canary secret is found in any store.
- **SC-005**: Silent telemetry is noticed within 15 minutes.
- **SC-006**: Every recurring charge maps to a registered account.

## Assumptions

- The smallest of the three published profiles, for one person, is the target. Larger ones need a new decision.
- Nothing is applied, bought or opened. What is live today is unknown and is checked by a person later.
- The present layout of areas in the repository differs from the blueprint's. The difference is listed, not silently changed.

## Dependencies

| Needs | From |
|---|---|
| Record and seals | `ALG-ASSURE` |
| Halt levels | `ALG-AUTH` |
| Source register | `ALG-EVIDENCE` |
| Duties and bills | `ALG-LEDGER` |

## Open owner decisions

- **OD-STORE**: where live state is kept. Workflows, messages and accounts use the store interface until then. Affects FR-001, FR-004.
- **OD-ADR**: messages between parts use an in-house broker today, while the blueprint chooses a managed service. A decision record is needed before either is removed. Affects FR-004.
- **OD-PARAMS**: monthly ceiling, availability hours, successor. Until set, nothing that costs money is proposed for applying. Affects FR-011.
