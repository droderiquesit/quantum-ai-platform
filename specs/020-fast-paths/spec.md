# Feature Specification: Fast Paths and Compiled Knowledge

**Feature Key**: `ALG-REFLEX` (product outcome `PO-20`)

**Feature Branch**: none; the package lives in `specs/020-fast-paths`

**Created**: 2027-01-01

**Status**: Draft

**Input**: "Slow thought is turned into small, tested, signed rules that act quickly and alone." Governing source: `docs/blueprint-v4.md`, chapter 55 and sections 60.3 and 62.5, components `CG-18`, `EC-22`, `EV-15` and `EV-16`.

## Purpose, actors and scope

A price moves while a large model is still thinking. This feature lets slow intelligence prepare small artifacts in advance, proves their limits and their speed, and runs them beside exact market data. Nothing fast ever asks something slow.

| Actor | May | May not |
|---|---|---|
| Strategy author (person or software) | Propose an artifact | Sign or activate it |
| Compiler | Distill, bound, measure and package | Sign its own result |
| Fast path | Run signed artifacts on local data | Call a remote service; run past an end date |
| Intelligence steward | Approve the package list | Accept one without a measured time |

**In scope**: exact market data, instrument definitions by date, compiling, bounds, time budgets, running strategies and market-making quotes in test environments, and measured speed.

**Out of scope**: choosing what to learn (`ALG-TOURNEY`, `ALG-LEARN`), plans with several legs (`ALG-PLANS`), and real orders (`ALG-EXECUTE`).

**Terms**: A *pack* is a small signed artifact with the range of inputs it was tested on, its longest time and an end date. *p99* is the time that 99 of 100 runs stay under.

## Clarifications

### Session 2027-01-01

Answers come from the governing source, not from the owner.

- Q: Is this high-frequency trading? → A: The paths are designed for microseconds to seconds; speed races are entered only after a measured need (§55.4). FR-005.
- Q: May a language model write a pack? → A: It may propose one; compiling, bounds, tests and signature are the same for all (§55.5). FR-004.
- Q: Does market making send real quotes? → A: No. Here it runs in test environments only. Real quotes need the five keys of `ALG-EXECUTE` (§58.3). FR-007.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - See the market exactly (Priority: P1)

Books are rebuilt message by message, and gaps are said aloud.

**Why this priority**: a strategy on a broken book is a random strategy.

**Independent Test**: replay a recorded day with planted gaps.

**Acceptance Scenarios**:

1. **AC-001** **Given** a missing message in a feed, **When** the gap is seen, **Then** the book is marked silent, and nothing acts on it until it is rebuilt
2. **AC-002** **Given** a recorded day, **When** it is replayed twice, **Then** the books are the same, byte for byte
3. **AC-003** **Given** an instrument whose terms change on a date, **When** it is read for a day before and after, **Then** the right terms are returned for each day
4. **AC-004** **Given** two contracts with the same name and different rules, **When** they are compared, **Then** they are different instruments

---

### User Story 2 - Turn slow knowledge into a pack (Priority: P1)

Each pack states where it was tested and how long it can take.

**Why this priority**: what cannot be bounded cannot be trusted at speed.

**Independent Test**: compile one teacher and plant an input outside its range.

**Acceptance Scenarios**:

1. **AC-005** **Given** a teacher and a small student, **When** the student is judged, **Then** it keeps the agreed share of the teacher's value on data neither has seen, or it is refused
2. **AC-006** **Given** a pack without an input range, longest time, parents or an end date, **When** it is submitted, **Then** it is refused
3. **AC-007** **Given** an input outside the tested range, **When** the pack runs, **Then** it does nothing and reports it
4. **AC-008** **Given** a signed pack that was changed by one byte, or has expired, **When** a node loads it, **Then** it is refused and the last good one stays

---

### User Story 3 - Never wait (Priority: P1)

Fast paths hold all they need before the moment comes.

**Why this priority**: one slow call makes the whole path slow.

**Independent Test**: remove every slow service while orders are simulated.

**Acceptance Scenarios**:

1. **AC-009** **Given** language models, quantum services and the centre are unreachable, **When** the fast paths run a recorded day, **Then** decisions and times do not change
2. **AC-010** **Given** a path with a call that can wait on something outside its node, **When** it is checked, **Then** the build is refused
3. **AC-011** **Given** a path that misses its time budget, **When** the pack is running, **Then** the entry is dropped, and the path reports it

---

### User Story 4 - Quote both sides with care (Priority: P2)

A market maker in the test environment earns the spread and leaves when it is being picked off.

**Why this priority**: liquidity provision pays little and can lose quickly.

**Independent Test**: run informed simulated traders against the quotes.

**Acceptance Scenarios**:

1. **AC-012** **Given** stock on one side, **When** quotes are set, **Then** they move to reduce it, and stop at the stock limit
2. **AC-013** **Given** prices that keep moving against recent fills, **When** the toxicity limit is reached, **Then** quotes widen, then leave
3. **AC-014** **Given** a planned announcement, **When** its time comes, **Then** quotes are already withdrawn
4. **AC-015** **Given** quotes, **When** they are placed and cancelled without intent to trade, **Then** the pattern is refused

---

### User Story 5 - Know the real speed (Priority: P2)

Speeds are measured end to end with their spread, and never guessed.

**Why this priority**: a claimed speed is usually an average on a good day.

**Independent Test**: measure on recorded peak load.

**Acceptance Scenarios**:

1. **AC-016** **Given** a speed shown anywhere, **When** it is read, **Then** it names hardware, load, date and p99, or says *not measured*
2. **AC-017** **Given** a new pack or program, **When** it is released, **Then** its speed is compared with the last, and a slower one is refused

### Edge Cases

- Two feeds disagree: the book says which one it follows and why.
- A pack ends while a position is open: only the exit rule still runs.
- The teacher was wrong: packs list their parents, and all its descendants are stopped.
- A venue sends a message that is not in its manual: it is kept raw and the book is marked silent.

## Requirements *(mandatory)*

### Functional Requirements

Data

- **FR-001**: Books MUST be exact, replayable and silent after a gap until rebuilt. (AC-001, AC-002)
- **FR-002**: Instrument terms MUST be read by date, and equality MUST need a proof. (AC-003, AC-004)

Packs

- **FR-003**: A student MUST prove the share of value it keeps on unseen data. (AC-005)
- **FR-004**: Packs MUST carry range, longest time, parents, end date and a signature that is not the compiler's. (`CTL-93`; AC-006 to AC-008)

Paths

- **FR-005**: Fast paths MUST work with every slow service removed. (`INV-19`, `CTL-92`; AC-009, AC-010)
- **FR-006**: A missed time budget MUST drop entries and not delay them. (AC-011)

Quotes

- **FR-007**: Quotes MUST be limited by stock, toxicity and calendar, and MUST be meant to trade. (AC-012 to AC-015)

Speed

- **FR-008**: Each speed MUST be a measurement with its conditions or be marked *not measured*. (AC-016, AC-017)

### Key Entities

- **Instrument version**: identifier, from, terms, tick, lot, fees, settlement, rules for the result.
- **Pack**: digest, parents, input range, longest time, end date, stop rule, signature.
- **Strategy state**: pack, stock, result, drift, stage.
- **Speed record**: path, hardware, load, percentiles, date.

## Success Criteria *(mandatory)*

### Measurable Outcomes

Targets come from the blueprint's design values. None has been measured.

- **SC-001**: Recorded days rebuild to identical books.
- **SC-002**: Removing all slow services changes no decision of a fast path.
- **SC-003**: No pack runs outside its range or after its end.
- **SC-004**: Each shown speed has a record behind it.

## Assumptions

- The existing order books, feed decoders, strategy language, compiler and distillation are kept and extended.
- Recorded and synthetic data are enough. No live feed is bought.
- Nanosecond hardware is not part of this feature; the blueprint sets three conditions for it first.

## Dependencies

| Needs | From |
|---|---|
| Signature by an independent party | `ALG-ASSURE` |
| Data rights and times | `ALG-EVIDENCE`, `ALG-MEMORY` |
| Nodes and clocks | `ALG-REGION` |
| Consumed by | `ALG-PLANS`, `ALG-MARKETS`, `ALG-LEARN` |

## Open owner decisions

- **OD-ACTIVITIES**: which venues and instruments come first. Until answered, simulated venues and recorded data are used. Affects FR-001.
