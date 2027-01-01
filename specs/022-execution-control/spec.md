# Feature Specification: Environments and Independent Execution Control

**Feature Key**: `ALG-EXECUTE` (product outcome `PO-22`)

**Feature Branch**: none; the package lives in `specs/022-execution-control`

**Created**: 2027-01-01

**Status**: Draft

**Input**: "Seven environments stay apart, and production execution is designed, proven in tests and off." Governing source: `docs/blueprint-v4.md`, chapter 58 and sections 62.1 and 62.6, components `AU-08`, `AU-10`, `EC-25`, `EF-03`, `EF-07`, `EF-08` and `FN-12`.

## Purpose, actors and scope

Testing is a place, not a product. This feature separates seven environments and proves, on simulated venues only, the controls that real execution would need: a risk check that no strategy can influence, orders that are never lost or doubled, a position record that can be trusted, and a legal answer that is no until someone qualified says yes. It builds no path to a real venue.

| Actor | May | May not |
|---|---|---|
| Strategy | Ask for an order | Reach a venue; choose its own limits |
| Independent risk check | Issue a permit for one order, or refuse | Propose, enlarge or reprice |
| Qualified adviser | Record what the law allows, with an end date | Be replaced by software |
| Owner | Decide whether anything real is ever switched on; stop all | Be assumed to agree |

**In scope**: environment labels and walls, the five-key rule as a tested decision, permits, the life of an order against simulated venues, positions and settlement, legal eligibility, and the venue contract with its conformance tests.

**Out of scope**: **any** connection, credential, address or program for a real venue, bank or custodian. Those wait for `OD-LIVE`, a new decision record and their own specification.

**Terms**: An *activity* is one kind of trading at one venue from one account. The *five keys* are the owner's activation, a legal answer, a grant of capital, proven evidence and the independent risk check. A *permit* allows one order once. An *unknown* order was sent and not answered.

## Clarifications

### Session 2027-01-01

Answers come from the governing source, not from the owner.

- Q: Does this feature make live trading possible? → A: No. It contains no connection, credential, address or program for a real venue, and the existing refusals stay (§45.8, ADR 0003). FR-003.
- Q: Is paper trading then still the product? → A: No. It is environment 5 of 7 (§58.1, §58.2). FR-001.
- Q: Who holds the five keys? → A: The owner, a qualified adviser, the capital service, independent assurance and the independent risk check (§58.3). FR-003.
- Q: Do money transfers use permits? → A: No. Each needs a warrant of its own (§58.5, `DEC-70`), which belongs to `ALG-EFFECT`. FR-006.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Keep seven environments apart (Priority: P1)

Every record and program belongs to exactly one environment, and production needs no test part.

**Why this priority**: a test that touches something real is an accident.

**Independent Test**: send a record from each environment to each other.

**Acceptance Scenarios**:

1. **AC-001** **Given** a record, login or program without an environment, **When** it is used, **Then** it is refused
2. **AC-002** **Given** a record from one environment, **When** another reads it as its own, **Then** it is refused, and mixing is reported
3. **AC-003** **Given** every test part removed, **When** the other programs are built and tested, **Then** they pass
4. **AC-004** **Given** a screen or export, **When** it shows a figure, **Then** the environment is part of the figure
5. **AC-028** **Given** the whole code base, **When** it is scanned and compiled, **Then** no code outside tests can build a production label, permit or activation, the regional cell cannot accept one, and nothing outside the risk path depends on the label's production value

---

### User Story 2 - Hold the five keys (Priority: P1)

No activity is allowed unless five separate holders agree, and today none is.

**Why this priority**: one mistake must never be enough.

**Independent Test**: try every combination of missing keys.

**Acceptance Scenarios**:

1. **AC-005** **Given** all 31 combinations with at least one key missing, old or forged, **When** an order is asked for, **Then** it is refused and the missing key is named
2. **AC-006** **Given** no activation by the owner, **When** any program starts, **Then** every activity is off, and no setting can turn one on
3. **AC-007** **Given** a rehearsal with synthetic keys and resting simulated orders, **When** one key is withdrawn and the next check runs, **Then** no new risk is allowed, and resting simulated orders are cancelled
4. **AC-022** **Given** the 32nd combination, all five synthetic keys valid in a rehearsal, **When** a simulated order is asked for, **Then** it is admitted for the simulated venue only, and the same answer cannot be expressed for production
5. **AC-027** **Given** one signing identity, **When** it offers two of the five keys, **Then** the set is refused, and no single signing identity or release can produce more than one key

---

### User Story 3 - Check risk from outside (Priority: P1)

Fourteen checks run in a separate program with its own prices and its own count of exposure.

**Why this priority**: a strategy cannot be the judge of its own order.

**Independent Test**: send a million random orders.

**Acceptance Scenarios**:

1. **AC-008** **Given** an order outside any limit, price band, rate, session or budget, **When** it is checked, **Then** it is refused with the check and the value
2. **AC-009** **Given** a permit that was used, changed or is older than its life, **When** an order arrives with it, **Then** it is refused
3. **AC-010** **Given** a risk check that cannot read its limits, prices or halt state, **When** an order is asked for, **Then** it is refused
4. **AC-011** **Given** the check restarts, **When** the first order arrives, **Then** exposure has been rebuilt from venue and journal first
5. **AC-024** **Given** a simulated strategy, **When** its day, its fall from the peak or its stage reaches a limit of §58.4, **Then** new risk stops, sizes halve or trading halts as written there, and only the owner loosens it
6. **AC-025** **Given** a payment destination registered less than 24 hours ago, or asked for by a strategy, **When** a simulated transfer is asked for, **Then** it is refused

---

### User Story 4 - Never lose or double an order (Priority: P1)

Each order has one number for life, and an unanswered one is counted as filled until known.

**Why this priority**: silence from a venue is not a refusal.

**Independent Test**: cut the connection at every step against a simulated venue.

**Acceptance Scenarios**:

1. **AC-012** **Given** an order sent without an answer, **When** the set time passes, **Then** a query goes out; the order has been *unknown* and counted in full for risk since it was sent, and it is never sent again under a new number
2. **AC-013** **Given** a fill that arrives twice, late or after a cancel, **When** it is recorded, **Then** it counts once
3. **AC-014** **Given** a connection that breaks, **When** it returns, **Then** messages are replayed, and state is compared before new orders
4. **AC-015** **Given** a simulated venue with its own behavior, **When** its adapter is tested, **Then** one shared suite passes, including every kind of error, and a feature it lacks is refused and not imitated
5. **AC-023** **Given** an order about to be sent, **When** the journal has not confirmed it, **Then** it is not sent

---

### User Story 5 - Know what is owned (Priority: P1)

Own record, venue, custodian and bank are kept apart and compared.

**Why this priority**: two records that disagree mean one is wrong.

**Independent Test**: plant one lost and one repeated report.

**Acceptance Scenarios**:

1. **AC-016** **Given** a difference between two views, **When** it is found, **Then** the account opens no new position, and the worse view counts until it is closed
2. **AC-017** **Given** a trade that is done but not settled, **When** cash is computed, **Then** it is not spendable until it settles
3. **AC-018** **Given** a closed day, **When** it is posted, **Then** the books balance, by currency and account
4. **AC-026** **Given** the books, **When** the list for an emergency is printed, **Then** every simulated position is on it once, with its venue and closing instruction, and nothing else is

---

### User Story 6 - Let the law answer first (Priority: P2)

Permission depends on activity, product, venue, person, entity and place, and the normal answer is no.

**Why this priority**: software cannot decide what is lawful.

**Independent Test**: ask for ten activities with and without records.

**Acceptance Scenarios**:

1. **AC-019** **Given** no record, an old record or two that disagree, **When** eligibility is asked, **Then** the answer is no, with the reason
2. **AC-020** **Given** a place that cannot be established, **When** an activity depends on place, **Then** the answer is no
3. **AC-021** **Given** a recorded answer, **When** it is used, **Then** it carries the adviser's own signature, the scope and the date it ends; a name without a valid signature, or a signature by the owner or by software, counts as no answer

---

### User Story 7 - Keep the working rules of earlier designs (Priority: P2)

Small rules that older designs had worked out are built here and tested one by one.

**Why this priority**: each prevents a loss that somebody already thought of.

**Independent Test**: one made-up case for each rule.

**Acceptance Scenarios**:

1. **AC-029** **Given** the rules `RR-M01`, `RR-M02`, `RR-M03`, `RR-M04`, `RR-M05`, `RR-M06`, `RR-M07`, `RR-M08`, `RR-M09`, `RR-M10`, `RR-R03` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
2. **AC-030** **Given** the rules `RR-R04`, `RR-R05`, `RR-R06`, `RR-R07`, `RR-R08`, `RR-R09`, `RR-R17`, `RR-R18`, `RR-R19`, `RR-R20`, `RR-R21` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
3. **AC-031** **Given** the rules `RR-R22`, `RR-M30`, `RR-M31`, `RR-M33`, `RR-M34`, `RR-M36`, `RR-R32`, `RR-R33`, `RR-R36`, `RR-R37`, `RR-R38` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
4. **AC-032** **Given** the rules `RR-M42`, `RR-M43`, `RR-M44`, `RR-M45`, `RR-R42`, `RR-M48`, `RR-R44`, `RR-R48`, `RR-R49`, `RR-R50`, `RR-R51` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
5. **AC-033** **Given** the rules `RR-M54`, `RR-M55`, `RR-M56`, `RR-M57`, `RR-M58`, `RR-M60`, `RR-R57` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
6. **AC-034** **Given** a number in one of these rules, **When** it changes, **Then** the change has a date and its evidence, a looser one waits for the owner, and of two differing rules the stricter one holds

---

### User Story 8 - Close what a full reading found missing (Priority: P2)

Parts of the blueprint that no story above covers.

**Why this priority**: the blueprint asks for it and no task built it.

**Independent Test**: the made-up case named in each condition.

**Acceptance Scenarios**:

1. **AC-035** **Given** a made-up activation in the test environment, **When** it ends, **Then** its credential, route and identity are gone within a day and the daily checks cover them again
2. **AC-036** **Given** a planted leftover of each kind, **When** the check runs, **Then** it is found and reported
3. **AC-037** **Given** two made-up activities, **When** the first is opened, **Then** the second stays closed
4. **AC-038** **Given** 59 forward days with 100 decisions, or 60 days with 99, **When** the forward stage is asked to end, **Then** it is refused and the missing number is named
5. **AC-039** **Given** an effect size that needs a larger sample, **When** the two minimums are compared, **Then** the larger one holds
6. **AC-040** **Given** a strategy that skips a stage, or brings evidence that expired, **When** it asks for the next stage, **Then** it is refused
7. **AC-041** **Given** any stage that needs real orders, **When** it is asked for, **Then** it stays closed and its size is zero
8. **AC-042** **Given** an adapter without a signed sheet, or a sheet without one of the listed facts, **When** a strategy wants it, **Then** it is refused
9. **AC-043** **Given** a strategy that needs something the sheet lacks, **When** it is matched, **Then** it does not run there and the lack is named
10. **AC-044** **Given** account permissions that differ from the expected ones, **When** they are read, **Then** the account opens nothing new
11. **AC-045** **Given** a changed interface version, **When** it is seen, **Then** the venue is set back and recorded sessions, replay and suite run again in order; no step opens a real venue
12. **AC-046** **Given** a signed simulated envelope, **When** many permits are cut at the same moment, **Then** each is deducted before use and their sum never passes the envelope
13. **AC-047** **Given** an envelope outside a risk limit or the legal answer, **When** it is asked for, **Then** it is made smaller or refused, and never larger than the person approved
14. **AC-048** **Given** a permit that is refused, expired or partly used, **When** it ends, **Then** exactly the unused part returns once
15. **AC-049** **Given** a payment, transfer or withdrawal, **When** it asks for an envelope or a permit, **Then** it is refused, because each needs its own warrant
16. **AC-050** **Given** a trade, **When** its days pass on the market calendar, **Then** its stage is known each day, the position counts from the trade date and the cash from settlement
17. **AC-051** **Given** a planted failed or partial delivery, **When** settlement is due, **Then** a break opens with an owner and an age, and the cash and goods stay not spendable
18. **AC-052** **Given** a fill without a match for more than 60 seconds, or a cash difference older than one business day, **When** the comparison runs, **Then** that account opens nothing new
19. **AC-053** **Given** a position without an exit plan, **When** it would open, **Then** it is refused
20. **AC-054** **Given** H2, **When** it is entered, **Then** resting orders are cancelled, and a hedge that the exit plan names stays
21. **AC-055** **Given** a full or broken set of checks for new risk, **When** a reduction is asked for, **Then** it is judged by its own shorter list and is not trapped
22. **AC-056** **Given** each event of section 58.9 in simulation, among them an unexpected fill, a halted market and a failed exchange, **When** it happens, **Then** the first action and the follow-up are as written, and nothing is moved automatically from a failed exchange

---

### User Story 9 - Prove this feature against the blueprint's own lists (Priority: P2)

Failures are survived, forms and records keep their rules, and worked examples come out the same.

**Why this priority**: a list that is never tried is only paper.

**Independent Test**: each entry of the lists once, with made-up data.

**Acceptance Scenarios**:

1. **AC-057** **Given** each failure `FM-150` to `FM-157` of §47.14 planted alone, **When** it starts, **Then** the signal named there reports it, the automatic response named there happens (or a person is told where it says none), and unrelated work goes on
2. **AC-058** **Given** a planted failure that no signal reports, **When** the drill ends, **Then** it counts as unprotected, its steward is named, and what it touches stays closed
3. **AC-059** **Given** each failure `FM-196` to `FM-207` of §47.19 planted alone, **When** it starts, **Then** the signal named there reports it, the automatic response named there happens (or a person is told where it says none), and unrelated work goes on
4. **AC-060** **Given** each failure `FM-208` to `FM-219` of §47.19 planted alone, **When** it starts, **Then** the signal named there reports it, the automatic response named there happens (or a person is told where it says none), and unrelated work goes on
5. **AC-061** **Given** the interfaces `IF-47`, `IF-77`, `IF-78`, `IF-80`, `IF-84`, `IF-85`, `IF-89`, **When** a right, a wrong, an old and a repeated message arrive, **Then** each is handled as its row of Appendix B says: the right one is taken where the row allows it, and a closed interface has no address and answers nothing; for `IF-47` no address, identity, program or credential exists at all, and `IF-78` and `IF-80` meet simulated adapters only
6. **AC-062** **Given** the record kinds `DE-87`, `DE-88`, `DE-94`, `DE-103`, **When** one is written, changed, read without a right and reaches its end, **Then** its key, its changeability, its label and its keeping time are those of Appendix C, and no second store claims to be its source
7. **AC-063** **Given** the figures of `WE-37`, **When** the finished parts work through them, **Then** each amount, order of steps and refusal equals the blueprint to the last digit shown, and a difference is reported as a fault in the program or in the example

### Edge Cases

- The venue says an order is unknown that our journal shows as sent: it stays *unknown* and a person is told.
- The price moves through a limit by a gap: the loss is reported as a gap and not hidden.
- The owner presses halt while a plan has an open leg: only its stored exit may run.
- A legal answer ends during the day: no new risk from that moment.

## Requirements *(mandatory)*

### Functional Requirements

Environments

- **FR-001**: Each record, identity and program MUST have exactly one environment, and mixing MUST be refused. (`CTL-87`; AC-001, AC-002, AC-004)
- **FR-002**: Nothing outside testing MUST depend on a test part. (`INV-21`; AC-003)

Keys

- **FR-003**: An activity MUST be refused unless all five keys are valid, and there MUST be no activation today. (`INV-17`, `CTL-83`; AC-005 to AC-007). Simulated orders use synthetic keys of a rehearsal, which no production type accepts
- **FR-004**: No setting, model, agent or message MUST be able to activate anything. (AC-006)

Risk check

- **FR-005**: The independent check MUST run apart from strategies with its own data and MUST refuse what it cannot verify. (`CTL-84`; AC-008, AC-010, AC-011)
- **FR-006**: A permit MUST allow one exact order once. (`CTL-88`; AC-009)

Orders

- **FR-007**: An unanswered order MUST count as filled and MUST never be sent again under a new number. (`CTL-89`; AC-012)
- **FR-008**: Repeated and late messages MUST count once, and state MUST be compared after a break. (AC-013, AC-014)
- **FR-009**: Every adapter MUST pass one suite against a simulated venue. (AC-015)

Positions

- **FR-010**: Four views MUST be compared, and a difference MUST stop new positions. (`CTL-90`; AC-016)
- **FR-011**: Unsettled money MUST NOT be spendable, and books MUST balance. (AC-017, AC-018)

Law

- **FR-012**: Eligibility MUST be no unless a dated answer signed by a qualified person says yes. (`CTL-95`; AC-019 to AC-021)
- **FR-013**: The five-key decision MUST be proven in both directions with synthetic keys, for simulated orders only. (AC-005, AC-022)
- **FR-014**: An order MUST be in the journal before it is sent. (AC-023)
- **FR-015**: Stages, loss brakes, waiting times for destinations and a way to close without software MUST be proven in simulation. (AC-024 to AC-026)
- **FR-016**: One identity MUST NOT supply two keys. (AC-027)
- **FR-017**: A production label, permit or activation MUST NOT be constructible outside tests while ADR 0003 stands. (AC-028)
- **FR-018**: The working rules of chapter 66 assigned to this feature MUST each be enforced and named in the answer. (§66; AC-029, AC-030, AC-031, AC-032, AC-033, AC-034)
- **FR-019**: The parts of the blueprint listed in this story MUST exist and behave as its conditions say. (§45.8, 58.4, 58.5, 58.6, 58.7, 58.8, 58.9; AC-035 to AC-056)
- **FR-020**: The failures, forms, records and examples listed in this story MUST be tried one by one, and each difference reported. (Chapters 46, 47 and 63; Appendices B and C; AC-057 to AC-063)

### Key Entities

- **Environment**: kind, label, identities, keys, stores.
- **Activation**: activity, venue, account, ceiling, signer, state. None exists.
- **Permit**: order digest, limits checked, life, environment, state.
- **Order record**: number, permit, state, messages, fills, times.
- **Position view**: account, instrument, source, quantity, settlement, as of.
- **Eligibility answer**: activity, product, venue, person, entity, place, answer, adviser, ends.

## Success Criteria *(mandatory)*

### Measurable Outcomes

Targets come from the blueprint's design values. None has been measured.

- **SC-001**: All 31 incomplete combinations of keys are refused.
- **SC-002**: In a million random failure sequences no simulated order is lost or doubled.
- **SC-003**: Any single lost or repeated report is found within one comparison.
- **SC-004**: The existing tests that refuse live trading pass unchanged.

## Assumptions

- The three layers that refuse live trading today stay exactly as they are. This feature adds to them.
- Simulated venues imitate real ones, including silence and errors.
- Real execution would need its own specification, threat review and decision record after `OD-LIVE`.

## Dependencies

| Needs | From |
|---|---|
| Halt, limits, approvals, signing | `ALG-AUTH` |
| Proof that no real path exists | `ALG-EFFECT`, `ALG-ASSURE` |
| Books and duties | `ALG-LEDGER` |
| Consumed by | `ALG-PLANS`, `ALG-MARKETS`, `ALG-SHELL` |

## Open owner decisions

- **OD-LIVE**: whether real execution is wanted in this product, and for what first. The design exists; the code rule (ADR 0003) still forbids it. Affects FR-003.
- **OD-ACTIVITIES**: which activities, venues, entity and states to ask counsel about. Until answered every legal answer is no. Affects FR-012.
