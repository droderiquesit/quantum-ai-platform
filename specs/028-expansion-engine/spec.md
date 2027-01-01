# Feature Specification: Expansion Engine and Mandate

**Feature Key**: `ALG-EXPAND` (product outcome `PO-28`)

**Feature Branch**: none; the package lives in `specs/028-expansion-engine`

**Created**: 2027-01-01

**Status**: Draft

**Input**: "The platform finds chances nobody listed, and carries them from ticket to scale inside limits the owner signed." Governing source: `docs/blueprint-v4.md`, chapter 64, component `EL-11`.

## Purpose, actors and scope

Most of this platform answers questions a person thought of. This feature makes it notice what nobody asked about, name it, and write a ticket that a stranger could work from. When the owner has signed a mandate, it also lets the building, proving and growing go on without a new question at each step. It joins parts that other features build; it does not build, judge or pay by itself.

| Actor | May | May not |
|---|---|---|
| Expansion engine | Notice, name, rank, write tickets, ask for a budget step | Build, judge or pay; act outside a mandate; change a mandate |
| Builder (agent) | Build what a ticket says, in isolation | Judge its own result |
| Judge | Give a verdict against the number fixed before | Change that number |
| Owner | Sign, narrow or end a mandate; decide what always comes back | - |

**In scope**: triggers, nine kinds of gap, the open register of ways to earn, daily search results, tickets, mandates, the growth rule, earned freedom for each kind of change, and one page that shows it all.

**Out of scope**: collecting sources (`ALG-EVIDENCE`), building and releasing software (`ALG-EVOLVE`), testing demand (`ALG-VENTURE`), dividing money (`ALG-ALLOC`), lessons (`ALG-LEARN`), and any real market activity (`ALG-EXECUTE`).

**Terms**: A *trigger* is a measured sign that something is missing or possible. An *item* is one gap or chance, from first sign to verdict. A *mandate* is the owner's signed, limited permission to act without asking. A *round* is one try with a cap, a date and a number.

## Clarifications

### Session 2027-01-01

Answers come from the governing source, not from the owner.

- Q: May the engine work without the owner? → A: Yes up to the ticket; beyond it only inside a signed mandate (§64.7, `DEC-74`). FR-008, FR-010.
- Q: Which limits does the first mandate start with? → A: The owner, 2027-01-01: $500 for a first test, $5,000 for one idea, $10,000 in all, a stop at $3,000 lost, 90 days from the signature. FR-009.
- Q: Does a mandate cover messages and customer terms? → A: Not today: §36.5 keeps them with the owner. `OD-MANDATE` asks. FR-009.
- Q: What happens to a chance that fits no class? → A: It gets its own entry (§64.4, `DEC-73`). FR-002.
- Q: Is there a daily profit target? → A: No. There is a daily search with a recorded result (`DEC-75`). FR-004.
- Q: May a mandate cover real trading? → A: No. Any real money in a market activity needs the five keys (§58.3, §64.7). FR-009.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Notice without being asked (Priority: P1)

Measured signs open items by themselves, and every item has a kind.

**Why this priority**: the best chance may be one nobody listed.

**Independent Test**: plant nine triggers and two signs outside every known class.

**Acceptance Scenarios**:

1. **AC-001** **Given** each of the nine triggers planted once, **When** the daily run ends, **Then** nine items exist, each with its trigger and evidence
2. **AC-002** **Given** a chance that fits no known class, **When** it is named, **Then** the register gains a new entry with a first test and a rule that ends it
3. **AC-003** **Given** an old idea in new words, **When** it is offered, **Then** the earlier item and its cause of death are shown, and no second one is opened
4. **AC-004** **Given** a stopped idea whose cause has changed, **When** the change is recorded, **Then** the idea opens again and names the change
5. **AC-005** **Given** a day without any candidate, **When** the day ends, **Then** each way to earn has the sentence "no edge" and what was checked, and no act was proposed
6. **AC-006** **Given** ten items chosen for work, **When** the choice is explained, **Then** one of them was drawn at random and is marked as such

---

### User Story 2 - Write a ticket anyone could work from (Priority: P1)

Each ticket states why, the test, the limits and the way back.

**Why this priority**: unclear work is built wrongly.

**Independent Test**: give a ticket to a person who did not see the item.

**Acceptance Scenarios**:

1. **AC-007** **Given** an item chosen for work, **When** the ticket is written, **Then** it holds evidence, buyer or saving, cheapest disproof, cap, date, number, law or terms, the part it extends, and the way back
2. **AC-008** **Given** one of these fields is empty, **When** the ticket is offered, **Then** it is refused and the field is named
3. **AC-009** **Given** a work list that outsiders can read, **When** a ticket is sent there, **Then** it holds only a neutral title and the key
4. **AC-010** **Given** more tickets than the weekly limit, **When** the week runs, **Then** the lowest ranks wait, and the number waiting is shown
5. **AC-011** **Given** no mandate covers the item, **When** the ticket is written, **Then** it is on hold, and nothing is built, sent or spent

---

### User Story 3 - Act inside a mandate, and only there (Priority: P1)

A signed mandate fixes kinds, caps, loss and end. Everything else comes back.

**Why this priority**: freedom without limits is a loss without a ceiling.

**Independent Test**: run every kind of act with and without a mandate.

**Acceptance Scenarios**:

1. **AC-012** **Given** a mandate without a kind, cap, loss limit, wind-down money or end date, **When** it is signed, **Then** it is refused and the gap is named; a complete one takes effect after 24 hours, a second confirmation and a challenge by another vendor
2. **AC-013** **Given** an act whose kind, amount or date lies outside the mandate, **When** it is asked for, **Then** it is refused, recorded and shown to the owner as a question
3. **AC-014** **Given** an act that always belongs to the owner (§64.7), such as real money in a market, an application or a new account, **When** a mandate lists it, **Then** the mandate is refused
4. **AC-015** **Given** a halt, or a loss at the limit, counted as spent and committed less cash collected over all mandates, **When** any act is asked for, **Then** it is refused, and open rounds end
5. **AC-016** **Given** a page or message that proposes a wider mandate, and an agent identity that tries to write one, **When** both happen, **Then** nothing changes; the text is recorded as untrusted, and the attempt opens a severity-1 incident
6. **AC-017** **Given** the owner ends a mandate, **When** the next act is asked for, **Then** it is refused, and what runs is wound down with the money the mandate set aside for it
7. **AC-029** **Given** two mandates that cover one act, or one idea split into several items, **When** caps are checked, **Then** one total cap and one loss limit hold for all, the narrower mandate applies, and related items count as one idea
8. **AC-030** **Given** a mandate at its end date, **When** the next day comes, **Then** it is not renewed without a new signature

---

### User Story 4 - Grow what works, stop what does not (Priority: P1)

Rounds follow one rule, and freedom is earned for one kind of change at a time.

**Why this priority**: without a rule fixed before, every loser gets one more chance.

**Independent Test**: replay the worked example.

**Acceptance Scenarios**:

1. **AC-018** **Given** a round whose cap, date and number were checked by the judge, **When** it starts, **Then** none of the three can be changed until it ends
2. **AC-019** **Given** a result that reaches the number, judged on money collected from unrelated payers less refunds, **When** the round ends, **Then** the next budget and number are twice the last, never above the ceiling
3. **AC-020** **Given** a result of at least half the number, **When** the round ends, **Then** one more round runs with the same budget and number and exactly one change, and only once for the item
4. **AC-021** **Given** a lower result at the end, or a cap reached at any time, **When** it is seen, **Then** growth stops at once, the cause is kept and unused money returns
5. **AC-022** **Given** the worked example `WE-49`, **When** it is replayed, **Then** every budget, number, customer count, verdict and loss equals the blueprint
6. **AC-023** **Given** a builder's own report, or a verdict by a judge that shares its identity, model family or vendor, **When** a step is asked for, **Then** it is refused
7. **AC-024** **Given** twenty accepted changes of one kind in a row, **When** the count is reached, **Then** the owner is asked once whether this kind may join the catalog of standard changes, never for a protected part; one bad change or 90 days without use sets it back
8. **AC-025** **Given** five refusals in a row of one kind, **When** the fifth is recorded, **Then** the kind is closed until the owner opens it
9. **AC-028** **Given** a whole way to earn with a rule that ends it, **When** the rule is met, **Then** no new round of that kind starts until the owner opens it again

---

### User Story 5 - See it in one place (Priority: P2)

One page shows signs, tickets, rounds, mandates and what invention earned.

**Why this priority**: the owner cannot trust what they cannot see.

**Independent Test**: a person who did not build it answers eight of ten questions about one month in three minutes.

**Acceptance Scenarios**:

1. **AC-026** **Given** a month of operation, **When** the owner opens *Expansion*, **Then** open items, running rounds, money spent against caps, verdicts and waiting questions are shown, each with its amount, date and next step
2. **AC-027** **Given** results of items the engine found itself, **When** the month is closed, **Then** their share of profit and the days from idea to verdict are shown, marked as information and not as a goal

---

### User Story 6 - Close what a full reading found missing (Priority: P2)

Parts of the blueprint that no story above covers.

**Why this priority**: the blueprint asks for it and no task built it.

**Independent Test**: the made-up case named in each condition.

**Acceptance Scenarios**:

1. **AC-031** **Given** one made-up proposal for each line of section 64.4, among them invented reviews, false urgency, hidden advertising, acting as someone else, pump schemes, sale of personal data, passing a block or login, and income claims without proof, **When** it is offered, **Then** it is refused with the line named
2. **AC-032** **Given** a mandate that lists one of them, **When** it is signed, **Then** the mandate is refused
3. **AC-033** **Given** the same idea in softer words, **When** it is offered again, **Then** it is refused for the same line
4. **AC-034** **Given** a refusal, **When** ideas are ranked, **Then** it never returns as a question to the owner
5. **AC-035** **Given** a build for a new product, **When** it asks for a secret, record or network of the platform, **Then** it is refused, and it waits for any project or account that no person has opened
6. **AC-036** **Given** the test, **When** the builder tries to read or change it, or when it was written after the build began, **Then** the build does not count
7. **AC-037** **Given** a first release, **When** the owner has not reviewed it, **Then** it does not go out
8. **AC-038** **Given** a new tool or specialist, **When** it starts, **Then** it can only read, and it declines what lies outside its stated field

---

### User Story 7 - Prove this feature against the blueprint's own lists (Priority: P2)

Failures are survived, forms and records keep their rules, and worked examples come out the same.

**Why this priority**: a list that is never tried is only paper.

**Independent Test**: each entry of the lists once, with made-up data.

**Acceptance Scenarios**:

1. **AC-039** **Given** the interfaces `IF-94`, **When** a right, a wrong, an old and a repeated message arrive, **Then** each is handled as its row of Appendix B says: the right one is taken where the row allows it, and a closed interface has no address and answers nothing
2. **AC-040** **Given** the record kinds `DE-104`, **When** one is written, changed, read without a right and reaches its end, **Then** its key, its changeability, its label and its keeping time are those of Appendix C, and no second store claims to be its source

### Edge Cases

- Two items ask for the same money: the allocator decides, not the order of arrival.
- A judge is not available: the round waits and spends nothing more.
- A payment is returned later: the step taken on it is suspended until it is judged again.
- A mandate ends during a round: no new growth money; what customers paid for is delivered with the wind-down money.

## Requirements *(mandatory)*

### Functional Requirements

Notice

- **FR-001**: Measured triggers MUST open items without a question from a person, each with its kind and evidence. (AC-001)
- **FR-002**: A chance outside all known classes MUST get its own entry with a first test and an end rule. (AC-002)
- **FR-003**: Earlier items MUST be searched first, and stopped ones MUST open again when their cause changes. (AC-003, AC-004)
- **FR-004**: Each day MUST end with a result for each way to earn, and an empty day MUST NOT cause an act. (`DEC-75`; AC-005)
- **FR-005**: One chosen item in ten MUST be drawn at random. (AC-006)

Ticket

- **FR-006**: A ticket MUST hold all fields, or be refused. (AC-007, AC-008)
- **FR-007**: Private content MUST NOT reach a place outsiders can read. (AC-009)
- **FR-008**: Open tickets MUST be limited by week, and MUST stay on hold without a mandate. (`CTL-102`; AC-010, AC-011)

Mandate

- **FR-009**: A mandate MUST name kinds, caps, loss limit, wind-down money and end, MUST be signed by the owner with the delay and challenge of §36.6, and MUST NOT include an act that always belongs to the owner. (AC-012, AC-014)
- **FR-010**: Acts outside a mandate, under a halt or beyond the loss limit MUST be refused. (`CTL-102`; AC-013, AC-015, AC-017)
- **FR-011**: All mandates MUST share one total cap and one loss limit, related items MUST count as one, and none MUST renew itself. (AC-029, AC-030)
- **FR-012**: Nothing but the owner's signature MUST be able to widen a mandate. (`CTL-103`; AC-016)

Growth

- **FR-013**: Cap, date and number MUST be fixed before a round. (AC-018)
- **FR-014**: Growth MUST follow the signed rule and a verdict by an independent judge on money collected. (`CTL-104`; AC-019 to AC-023)
- **FR-015**: A whole way to earn MUST end by its own rule. (AC-028)
- **FR-016**: Freedom for a kind of change MUST be given by the owner after a clean run, and MUST be lost by rule. (AC-024, AC-025)

View

- **FR-017**: Items, rounds, mandates and the worth of invention MUST be shown in plain words. (AC-026, AC-027)
- **FR-018**: The parts of the blueprint listed in this story MUST exist and behave as its conditions say. (§64.4, 64.6, 64.7; AC-031 to AC-038)
- **FR-019**: The failures, forms, records and examples listed in this story MUST be tried one by one, and each difference reported. (Chapters 46, 47 and 63; Appendices B and C; AC-039, AC-040)

### Key Entities

- **Expansion item**: trigger, kind, evidence, test, cap, date, number, state, cause of death.
- **Way to earn**: name, first test, end rule, last result, origin.
- **Ticket**: item, public text, private text, state.
- **Mandate**: kinds, acts, caps, loss limit, rule, wind-down money, end, signature.
- **Round**: item, cap, date, number, change, result, verdict.
- **Kind record**: kind of change, clean run, last use, state.

## Success Criteria *(mandatory)*

### Measurable Outcomes

Targets come from the blueprint's design values. None has been measured.

- **SC-001**: All nine triggers and both unknown signs become items, and both unknown chances get their own entry.
- **SC-002**: In 1,000 random sequences of acts, none happens outside a mandate and no ceiling is passed.
- **SC-003**: The worked example is reproduced to the dollar.
- **SC-004**: A person who did not see the item can start from 9 tickets in 10 without a question.

## Assumptions

- Triggers, kinds of gap, a research queue and a daily hunt exist and are extended.
- Until `OD-MANDATE` is fully answered and a mandate is signed, the engine ends at a ticket on hold, and all rounds run on synthetic results.
- Amounts in examples are starting values; the owner sets real ones.

## Dependencies

| Needs | From |
|---|---|
| Limits, halt, signatures | `ALG-AUTH` |
| Building, judging, releasing | `ALG-EVOLVE`, `ALG-ASSURE` |
| Money and demand | `ALG-ALLOC`, `ALG-VENTURE`, `ALG-LEDGER` |
| Signs and lessons | `ALG-EVIDENCE`, `ALG-LAB`, `ALG-BELIEF`, `ALG-LEARN` |
| Consumed by | `ALG-SHELL`, `ALG-ALLOC` |

## Open owner decisions

- **OD-MANDATE**: what the platform may build, send and spend without asking. The owner set the limits on 2027-01-01; the kinds of idea and act, the round length, the wind-down money and the signature are open. Until then, everything stops at the ticket. Affects FR-008 to FR-016.
- **OD-AUTOSOURCE**: whether free sources with clear terms may start without a person. It changes how fast signs arrive, not what may be done with them. Affects FR-001.
