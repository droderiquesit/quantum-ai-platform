# Feature Specification: Regional and Local Intelligence

**Feature Key**: `ALG-REGION` (product outcome `PO-18`)

**Feature Branch**: none; the package lives in `specs/018-regional-intelligence`

**Created**: 2027-01-01

**Status**: Draft

**Input**: "Regions think and act for themselves, inside limits that shrink with time." Governing source: `docs/blueprint-v4.md`, chapters 52, 53, 55 and 62, components `CG-14`, `CG-15`, `CG-16`, `AU-09` and `FN-13`.

## Purpose, actors and scope

Distance makes a single brain late. This feature gives each region its own picture of its markets and the right to act inside a signed envelope, so that it can work when the centre is slow or unreachable, and can never lose more than was set aside for it.

| Actor | May | May not |
|---|---|---|
| Regional node | Observe, decide and act inside its envelope; lead a joint plan | Extend its own envelope; act on an old one |
| Local node | Act at one venue with the knowledge it was given | Form long-term views; wait for a remote answer while acting |
| Risk steward | Issue and withdraw envelopes | Issue more loss budget in total than the enterprise limit |
| Owner | Halt any region; see why a brain was trusted | - |

**In scope**: the catalogue of brains, regional beliefs and their exchange, envelopes that age, work while cut off, recovery, and measured time.

**Out of scope**: choosing trades (`ALG-PLANS`, `ALG-MARKETS`), compiling knowledge for fast use (`ALG-REFLEX`), real orders (`ALG-EXECUTE`), and creating cloud resources.

**Terms**: An *envelope* is a signed grant: money, loss, venues, strategies and an end. A *brain* is a registered responsibility with a question it answers, a budget and a score. A *surprise* is an outcome the region did not expect.

## Clarifications

### Session 2027-01-01

Answers come from the governing source, not from the owner.

- Q: Is every brain a separate program? → A: No. A brain is a registered responsibility on shared mechanisms (§53.9, `DEC-58`). FR-001.
- Q: Who decides when regions disagree? → A: Each decides for itself inside its envelope; joint plans have one leader (§53.7, §59.6). FR-003.
- Q: Does an envelope allow moving money? → A: No. Envelopes cover orders; each movement of money needs its own warrant (§58.5, `DEC-70`). FR-003.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Know which brains exist and how good they are (Priority: P1)

Every brain has a contract, a version, an owner and a record of results.

**Why this priority**: an answer without an author cannot be scored.

**Independent Test**: ask one question of three registered brains and one unregistered.

**Acceptance Scenarios**:

1. **AC-001** **Given** a brain whose contract misses any of its twenty attributes, **When** it is registered, **Then** it is refused and the missing attribute is named
2. **AC-002** **Given** an answer from an unregistered or expired brain, **When** a decision is prepared, **Then** the answer is not used, and this is recorded
3. **AC-003** **Given** a decision made last month, **When** someone asks why a brain was trusted, **Then** its version, record and weight at that time are shown
4. **AC-019** **Given** the register after its first load, **When** it is read, **Then** it holds the 46 contracts of §53.8 and the eleven coverage regions of §53.2, each marked *designed*, *simulated* or *running*, and none is *running* without a measured result

---

### User Story 2 - Act alone inside an envelope (Priority: P1)

A region keeps working without the centre, with limits that narrow as its envelope ages.

**Why this priority**: a region must neither wait nor overreach.

**Independent Test**: cut one region off for 24 simulated hours.

**Acceptance Scenarios**:

1. **AC-004** **Given** a region with a fresh envelope and no contact, **When** 60 minutes pass, **Then** it keeps its full limits
2. **AC-005** **Given** the same region, **When** its envelope is older than an hour, **Then** no new strategy or venue is allowed, and size and loss budget fall to half; after 4 hours only hedges and reductions are allowed; after 24 hours resting orders are cancelled and positions only shrink along the stored exit plan
3. **AC-006** **Given** an envelope with a lower sequence number, a broken signature or a wrong region, **When** it arrives, **Then** it is refused
4. **AC-007** **Given** contact that returns, **When** the region reconnects, **Then** positions are compared first, and full limits return only with a new envelope
5. **AC-008** **Given** a clock that is changed, **When** the age of an envelope is measured, **Then** the age does not become smaller
6. **AC-020** **Given** a local node whose feed is silent, crossed or late, or whose connection breaks, **When** it recovers, **Then** it reconnects, cancels, asks, compares and only then continues, inside its slice of the region's grant, and it holds no standing secret
7. **AC-021** **Given** the code outside tests, **When** it is compiled and scanned, **Then** no envelope that names a venue which is not simulated can be built; and a simulated envelope without an owner's loss limit carries zero

---

### User Story 3 - Keep the total inside the limit (Priority: P1)

The reserved losses of all regions never exceed the enterprise limit.

**Why this priority**: eleven careful regions can still lose too much together.

**Independent Test**: issue envelopes at the same time from several callers.

**Acceptance Scenarios**:

1. **AC-009** **Given** many requests for envelopes at the same moment, **When** they are granted, **Then** the sum of reserved losses never passes the limit
2. **AC-010** **Given** a region that is silent, **When** the centre allocates, **Then** its whole loss budget still counts as used
3. **AC-011** **Given** a halt, **When** the message path is broken, **Then** the region stops by its own direct check

---

### User Story 4 - Share what was learned (Priority: P2)

Regions exchange beliefs, surprises and lessons, never raw market data.

**Why this priority**: every region should not repeat one region's mistake.

**Independent Test**: send a surprise from one region and count the traffic.

**Acceptance Scenarios**:

1. **AC-012** **Given** a regional belief, **When** it is sent, **Then** it carries a distribution, evidence, age, end and author; without one of these it is refused
2. **AC-013** **Given** a surprise in one region, **When** others receive it, **Then** each tests it on its own data before changing anything
3. **AC-014** **Given** a busy link, **When** halts, envelopes and bulk data wait together, **Then** halts and envelopes go first, and no halt waits more than 5 seconds
4. **AC-026** **Given** moves that pass between regions, venues or assets, **When** they are measured, **Then** who leads, by how long and through which link is stored with its error, and fades when not confirmed
5. **AC-022** **Given** a record whose label confines it to a region, **When** it would leave by any message, a belief or an extract included, **Then** it is refused and the refusal is recorded

---

### User Story 5 - Tell time honestly (Priority: P2)

Each timestamp carries its possible error.

**Why this priority**: an order of events that is not known must not be invented.

**Independent Test**: replay events closer together than the clock error.

**Acceptance Scenarios**:

1. **AC-015** **Given** two events closer than their combined error, **When** they are ordered, **Then** the order is shown as unknown
2. **AC-016** **Given** a clock whose error is above its bound, **When** a fast path runs, **Then** that path stops and says why
3. **AC-023** **Given** each path between regions and to a venue, **When** it is in use, **Then** one-way delay, loss and jitter are measured every second and clock offset per node; a path without a measurement is shown as *not measured*
4. **AC-024** **Given** a proposal to place a node nearer to a venue, **When** it is reviewed, **Then** it holds the measured gain in time, its value, its full cost and the legal answer, and without them it is refused
5. **AC-025** **Given** the global layer down, **When** a region looks up its own services, **Then** it finds them by its own names

---

### User Story 6 - Come back after a loss (Priority: P2)

A rebuilt node knows its positions before it acts.

**Why this priority**: a node that returns with old knowledge is dangerous.

**Independent Test**: destroy a region in a test and rebuild it.

**Acceptance Scenarios**:

1. **AC-017** **Given** a region rebuilt from its journal, **When** it starts, **Then** it compares its positions with an outside source before its first decision
2. **AC-018** **Given** two copies of one region, **When** both are running, **Then** only the one with the newer fence number acts

---

### User Story 7 - Keep the working rules of earlier designs (Priority: P2)

Small rules that older designs had worked out are built here and tested one by one.

**Why this priority**: each prevents a loss that somebody already thought of.

**Independent Test**: one made-up case for each rule.

**Acceptance Scenarios**:

1. **AC-027** **Given** the rules `RR-M28`, `RR-M29`, `RR-M35`, `RR-M39`, `RR-R34`, `RR-R35`, `RR-M41`, `RR-R41`, `RR-W28`, `RR-M46`, `RR-M47`, `RR-M51` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
2. **AC-028** **Given** a number in one of these rules, **When** it changes, **Then** the change has a date and its evidence, a looser one waits for the owner, and of two differing rules the stricter one holds

---

### User Story 8 - Close what a full reading found missing (Priority: P2)

Parts of the blueprint that no story above covers.

**Why this priority**: the blueprint asks for it and no task built it.

**Independent Test**: the made-up case named in each condition.

**Acceptance Scenarios**:

1. **AC-029** **Given** one process with eleven logical regions, **When** a recorded day runs, **Then** each has its own envelope, journal and state, and none reads another's
2. **AC-030** **Given** the same day on two and on four processes, **When** the results are compared, **Then** decisions, positions and reserved losses are equal
3. **AC-031** **Given** one region that fails in the shared process, **When** the others continue, **Then** their limits and journals are unchanged
4. **AC-032** **Given** a simulated region that is destroyed, **When** it is rebuilt from code, journal and simulated venue queries, **Then** positions are identical and the measured time is under 60 minutes, or the drill counts as failed
5. **AC-033** **Given** a region that is down, **When** a neighbor acts for it, **Then** it can only cancel and reduce, and only with a permission stored before
6. **AC-034** **Given** a neighbor without that permission, or one that asks to open a position there, **When** it tries, **Then** it is refused
7. **AC-035** **Given** the loss, **When** the owner is told, **Then** the message lists what remains exposed

---

### User Story 9 - Bring its brains to life (Priority: P2)

Each brain answers from its own inputs, keeps its own memory, is judged from outside and fails as written.

**Why this priority**: a brain that is only a name on a list cannot be trusted or stopped.

**Independent Test**: made-up inputs, a planted case and a switched-off brain.

**Acceptance Scenarios**:

1. **AC-036** **Given** the contract of `BN-01` and made-up inputs of each kind ("Regional beliefs, world models, macro and news evidence"), **When** it is asked, **Then** it gives its outputs ("Global belief state, priority questions, regime"), each with sources, version and time, and each number with a range or chance, and a missing input is named
2. **AC-037** **Given** two regions whose reports contradict each other, and one that is silent, **When** the world picture is made, **Then** the contradiction stays visible, the silent region is shown as unknown, and the questions are ranked by what an answer would change
3. **AC-038** **Given** the Global Intelligence brain is switched off, **When** its answer is needed, **Then** its written fallback holds and is shown: "Regions keep the last signed belief, which ages"
4. **AC-039** **Given** results that became known later, **When** a brain of this story is judged, **Then** its measure is computed outside the brain, and its weight follows with the reason
5. **AC-040** **Given** the contract of `BN-03` and made-up inputs of each kind ("Regional feeds, news, rules, inventory, capital"), **When** it is asked, **Then** it gives its outputs ("Regional beliefs, plans, capital use, alarms"), each with sources, version and time, and each number with a range or chance, and a missing input is named
6. **AC-041** **Given** a region whose contact with the center ends for two hours, **When** it goes on deciding, **Then** it keeps its full limits for 60 minutes, then they halve, it only reduces once its envelope has ended, and after contact returns no new envelope comes before the positions were rebuilt and compared
7. **AC-042** **Given** the Regional Intelligence brain is switched off, **When** its answer is needed, **Then** its written fallback holds and is shown: "A neighbor does not take over; positions reduce only"

---

### User Story 10 - Prove this feature against the blueprint's own lists (Priority: P2)

Failures are survived, forms and records keep their rules, and worked examples come out the same.

**Why this priority**: a list that is never tried is only paper.

**Independent Test**: each entry of the lists once, with made-up data.

**Acceptance Scenarios**:

1. **AC-043** **Given** the interfaces `IF-69`, `IF-70`, `IF-74`, **When** a right, a wrong, an old and a repeated message arrive, **Then** each is handled as its row of Appendix B says: the right one is taken where the row allows it, and a closed interface has no address and answers nothing
2. **AC-044** **Given** the record kinds `DE-82`, `DE-83`, `DE-100`, **When** one is written, changed, read without a right and reaches its end, **Then** its key, its changeability, its label and its keeping time are those of Appendix C, and no second store claims to be its source
3. **AC-045** **Given** the figures of `WE-34`, `WE-36`, **When** the finished parts work through them, **Then** each amount, order of steps and refusal equals the blueprint to the last digit shown, and a difference is reported as a fault in the program or in the example

### Edge Cases

- An envelope expires while a plan is half done: only the stored exit of that plan runs.
- The centre is restored from a copy: it counts every envelope ever issued and not proven closed.
- A region has no good local source: it says so and its beliefs widen; it does not copy another region's number.
- Two brains own the same question: registration asks which one leads, and refuses until it is answered.

## Requirements *(mandatory)*

### Functional Requirements

Brains

- **FR-001**: Every brain MUST be registered with all attributes of its contract before its answers count. (AC-001, AC-002)
- **FR-002**: The reason a brain was trusted MUST be shown for any past decision. (AC-003)

Envelopes

- **FR-003**: A region MUST act only inside a valid envelope that narrows with age, measured by a clock that cannot go backwards. (`INV-20`, `CTL-85`; AC-004 to AC-006, AC-008)
- **FR-004**: Returning regions MUST reconcile before full limits. (AC-007, AC-017)
- **FR-005**: The sum of reserved losses MUST stay inside the limit under concurrency, and silence MUST count as full use. (`CTL-86`; AC-009, AC-010)
- **FR-006**: A region MUST stop by a direct check when messages fail. (AC-011)

Exchange

- **FR-007**: Beliefs MUST carry distribution, evidence, age, end and author. (AC-012)
- **FR-008**: Lessons from elsewhere MUST be tested locally first. (AC-013)
- **FR-009**: Halts and envelopes MUST go before all other traffic. (AC-014)

Time and recovery

- **FR-010**: Every time MUST carry its error, and unknown order MUST be shown as unknown. (AC-015, AC-016)
- **FR-011**: Only one copy of a region MUST act. (AC-018)
- **FR-012**: The register MUST hold all 46 brains and eleven coverage regions with their true state. (AC-019)
- **FR-013**: A local node MUST stay inside its slice and recover in the fixed order. (AC-020)
- **FR-014**: An envelope for a real venue MUST NOT be constructible, whatever limits the owner has set; a simulated one without a limit MUST carry zero. (AC-021)
- **FR-015**: Records confined to a region MUST NOT leave it, and journals MUST pass with such records replaced by their digests. (§62.5; AC-022)
- **FR-016**: Network paths MUST be measured, and nearness to a venue MUST be justified by measurement, cost and law. (§62.2; AC-023, AC-024)
- **FR-017**: A region MUST find its own services without the global layer. (§62.2; AC-025)
- **FR-018**: Leads between regions, venues and assets MUST be measured and MUST fade. (§64.8; AC-026)
- **FR-019**: The working rules of chapter 66 assigned to this feature MUST each be enforced and named in the answer. (§66; AC-027, AC-028)
- **FR-020**: The parts of the blueprint listed in this story MUST exist and behave as its conditions say. (§53.2, 62.2, 62.8, 62.9; AC-029 to AC-035)
- **FR-021**: Each brain of this story MUST have a contract, a memory of its own, an outside measure and a written way to fail. (§53.3, §57.2; AC-036 to AC-042)
- **FR-022**: The failures, forms, records and examples listed in this story MUST be tried one by one, and each difference reported. (Chapters 46, 47 and 63; Appendices B and C; AC-043 to AC-045)

### Key Entities

- **Brain**: question, region, inputs, outputs, horizon, budget, owner, version, score, trust, end.
- **Envelope**: region, sequence, money, loss budget, venues, strategies, issued, ends, signature.
- **Regional belief**: subject, distribution, horizon, evidence, known at, ends, author.
- **Time reading**: value, possible error, source.

## Success Criteria *(mandatory)*

### Measurable Outcomes

Targets come from the blueprint's design values. None has been measured.

- **SC-001**: In a 24-hour cut-off test no region exceeds its envelope, and every step of narrowing happens when written.
- **SC-002**: In a million random message orders the total never passes the limit.
- **SC-003**: No halt waits more than 5 seconds behind other traffic.
- **SC-004**: A rebuilt region matches its positions before its first decision, every time.

## Assumptions

- The existing regional cells, signed envelopes and peer protocol are kept and extended.
- Two simulated regions are enough to prove the rules. No cloud region is created.
- Hours and halves in the narrowing are the blueprint's proposals.

## Dependencies

| Needs | From |
|---|---|
| Halt, signing keys, limits | `ALG-AUTH` |
| Scores and weights of brains | `ALG-TOURNEY` |
| Money set aside | `ALG-LEDGER` |
| Consumed by | `ALG-REFLEX`, `ALG-PLANS`, `ALG-MARKETS`, `ALG-EXECUTE` |

## Open owner decisions

- **OD-PARAMS**: the loss limit to divide among regions. Until set, envelopes carry zero for anything real. Affects FR-005.
- **OD-ACTIVITIES**: which regions and venues come first. Until answered, both test regions use simulated venues. Affects FR-003.
