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

---

### User Story 6 - Close what a full reading found missing (Priority: P2)

Parts of the blueprint that no story above covers.

**Why this priority**: the blueprint asks for it and no task built it.

**Independent Test**: the made-up case named in each condition.

**Acceptance Scenarios**:

1. **AC-018** **Given** a planted stall, **When** load arrives at times fixed beforehand, **Then** the stall appears in p99, p99.9 and the maximum, and a tool that waits for the system is shown to miss it
2. **AC-019** **Given** a recorded day with its opening burst, **When** the benchmark runs, **Then** it is played at 1, 2 and 5 times speed and repeated on three days
3. **AC-020** **Given** the budgets of EP-1 and EP-2, **When** a result is written, **Then** it stands beside 10 µs median, 50 µs p99 and 200 µs p99.9, and beside 15 ms median and 50 ms p99, with sample size and no mean
4. **AC-021** **Given** only software timestamps, **When** a whole path is reported, **Then** it is labelled as a part and not as wire to wire
5. **AC-022** **Given** a path over its budget for a sustained minute, **When** it sheds, **Then** new entries stop first and quotes second, while reductions and cancellations continue to the end
6. **AC-023** **Given** a load that would delay a cancel, **When** both wait, **Then** the cancel is handled first
7. **AC-024** **Given** the load falls, **When** the path recovers, **Then** quotes and entries return only after the budget was met again, and the episode is recorded
8. **AC-025** **Given** a new pack, **When** it asks to serve a region, **Then** it has passed replay and shadow on that region's own data, and a pass in another region does not count
9. **AC-026** **Given** the switch, **When** it happens, **Then** the old pack stays loaded and its state is complete
10. **AC-027** **Given** a stop condition of the new pack, **When** it becomes true, **Then** the old pack acts at the next tick without a message to the centre
11. **AC-028** **Given** a parent model or data set that is withdrawn, **When** descendants are listed, **Then** every loaded pack made from it is suspended
12. **AC-029** **Given** several price sources and our own last trade, **When** fair value is computed, **Then** our trade has no part in it, and with too few sources no quote is made
13. **AC-030** **Given** half a spread of 4.0, a fee of 0.5 and an adverse move of 2.6 basis points, **When** the result is computed, **Then** 0.9 is left
14. **AC-031** **Given** an adverse move of 3.6, **When** it is computed, **Then** the result is minus 0.1 and the strategy leaves

---

### User Story 7 - Bring its brains to life (Priority: P2)

Each brain answers from its own inputs, keeps its own memory, is judged from outside and fails as written.

**Why this priority**: a brain that is only a name on a list cannot be trusted or stopped.

**Independent Test**: made-up inputs, a planted case and a switched-off brain.

**Acceptance Scenarios**:

1. **AC-032** **Given** the contract of `BN-04` and made-up inputs of each kind ("Order book, trades, acknowledgements, balances"), **When** it is asked, **Then** it gives its outputs ("Book state, local signals, quotes, orders, anomalies"), each with sources, version and time, and each number with a range or chance, and a missing input is named; its quotes and orders go to the practice venue only and say PAPER TRADING
2. **AC-033** **Given** a made-up venue that drops messages and then sends a wrong size, **When** the local brain reads it, **Then** it marks the book as broken, withdraws its simulated quotes and keeps its exits
3. **AC-034** **Given** the Local Intelligence brain is switched off, **When** its answer is needed, **Then** its written fallback holds and is shown: "Cancel resting orders, keep exits"
4. **AC-035** **Given** results that became known later, **When** a brain of this story is judged, **Then** its measure is computed outside the brain, and its weight follows with the reason
5. **AC-036** **Given** the contract of `BN-12` and made-up inputs of each kind ("Full depth books"), **When** it is asked, **Then** it gives its outputs ("Quotes, takes, cancels"), each with sources, version and time, and each number with a range or chance, and a missing input is named; its quotes and orders go to the practice venue only and say PAPER TRADING
6. **AC-037** **Given** informed made-up traders who always trade before the price moves, **When** it quotes on a simulated venue, **Then** losses after 1, 10 and 60 seconds are measured, quotes widen and then leave before the loss budget is used
7. **AC-038** **Given** the High-Frequency brain is switched off, **When** its answer is needed, **Then** its written fallback holds and is shown: "Quotes withdrawn"

---

### User Story 8 - Prove this feature against the blueprint's own lists (Priority: P2)

Failures are survived, forms and records keep their rules, and worked examples come out the same.

**Why this priority**: a list that is never tried is only paper.

**Independent Test**: each entry of the lists once, with made-up data.

**Acceptance Scenarios**:

1. **AC-039** **Given** the interfaces `IF-71`, `IF-81`, `IF-82`, **When** a right, a wrong, an old and a repeated message arrive, **Then** each is handled as its row of Appendix B says: the right one is taken where the row allows it, and a closed interface has no address and answers nothing
2. **AC-040** **Given** the record kinds `DE-80`, `DE-81`, `DE-85`, `DE-91`, **When** one is written, changed, read without a right and reaches its end, **Then** its key, its changeability, its label and its keeping time are those of Appendix C, and no second store claims to be its source
3. **AC-041** **Given** the figures of `WE-39`, **When** the finished parts work through them, **Then** each amount, order of steps and refusal equals the blueprint to the last digit shown, and a difference is reported as a fault in the program or in the example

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
- **FR-009**: The parts of the blueprint listed in this story MUST exist and behave as its conditions say. (§55.2, 55.5, 55.7, 55.8, 56.3, 56.8, 60.3; AC-018 to AC-031)
- **FR-010**: Each brain of this story MUST have a contract, a memory of its own, an outside measure and a written way to fail. (§53.3, §57.2; AC-032 to AC-038)
- **FR-011**: The failures, forms, records and examples listed in this story MUST be tried one by one, and each difference reported. (Chapters 46, 47 and 63; Appendices B and C; AC-039 to AC-041)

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
