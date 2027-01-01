# Feature Specification: Markets, Hedging and Goods

**Feature Key**: `ALG-MARKETS` (product outcome `PO-24`)

**Feature Branch**: none; the package lives in `specs/024-markets-and-hedging`

**Created**: 2027-01-01

**Status**: Draft

**Input**: "Every kind of market has a place, a rule and a way to be refused." Governing source: `docs/blueprint-v4.md`, chapter 60, components `EC-23` and `EC-24`, with `EC-20` to `EC-22`.

## Purpose, actors and scope

Markets differ in what can go wrong: a contract can be worded badly, a hedge can cost more than the loss, a box can sit unsold. This feature gives each kind of market its own honest arithmetic, protects the whole enterprise with an independent hedge function, and creates nothing that it would not be allowed to sell.

| Actor | May | May not |
|---|---|---|
| Owner | Set personal limits; allow an activity | Be pushed to raise a limit |
| Hedge engine | Propose protection, with its cost | Bypass a limit; take a view for profit |
| Commerce engine | Find and value goods, draft listings | Buy, list or pay without a warrant |
| Independent risk check | Refuse | Be overruled by a hedge |

**In scope**: market records by class, event contracts, personal wagering limits, hedging of everything the enterprise owes and owns, goods for resale, and designs of new products and contracts, all studied or simulated.

**Out of scope**: real orders (`ALG-EXECUTE`), plans with several legs (`ALG-PLANS`), quotes (`ALG-REFLEX`), companies (`ALG-ACQUIRE`, `ALG-VENTURE`), and real purchases of goods until money may leave.

**Terms**: A *complete set* is all outcomes of one event, which pays one in total. *Basis risk* is the part of a loss that a hedge does not follow. *Landed cost* is everything spent until goods are sold.

## Clarifications

### Session 2027-01-01

Answers come from the governing source, not from the owner.

- Q: Are sports contracts planned? → A: They are in the design, closed by default, and depend on law. The owner said on 2027-01-01 that they are wanted (§60.1, §60.4, `DEC-72`). FR-002.
- Q: May the system bet on DraftKings or FanDuel by itself? → A: No. FanDuel's terms forbid automated means, and a site whose terms were not read counts as by hand only. The system writes a bet card and a person places it (§60.4). FR-006, FR-015.
- Q: Does the hedge engine belong to trading? → A: No. It is separate from strategies and from risk control (§60.5). FR-007.
- Q: Is buying goods the same as a business? → A: No. A lot is a position with weight; a shop is a venture (§60.6, §60.7). FR-010.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Give every market a record (Priority: P1)

A market is usable only when its fees, hours, settlement, rules and legal answer are known.

**Why this priority**: a market without its rules looks easier than it is.

**Independent Test**: register one market of each class with one fact missing.

**Acceptance Scenarios**:

1. **AC-001** **Given** a market without fees, hours, settlement or a source for its result, **When** it is registered, **Then** it can be studied and not used, and the missing fact is named
2. **AC-002** **Given** a class of market that the law or the owner has not allowed, **When** a proposal uses it, **Then** it is refused with the reason
3. **AC-003** **Given** the map of all classes, **When** it is read, **Then** each class shows its state: studied, simulated, or closed and by whom
4. **AC-019** **Given** each class of §60.2 that can be held, services excluded, among them real estate, private lending, venture shares and digital assets with staking, **When** one synthetic life cycle runs, **Then** it is entered, valued, stressed, settled, taxed and closed through the same interfaces, and a missing custody route or tax treatment refuses it

---

### User Story 2 - Read the rules of an event first (Priority: P1)

Rules are read before prices, size allows for a total loss, and personal limits only tighten.

**Why this priority**: most surprises in event markets are in the text.

**Independent Test**: settle 50 past contracts from their text.

**Acceptance Scenarios**:

1. **AC-004** **Given** a contract with unclear resolution text, **When** it is valued, **Then** it is refused, whatever its price
2. **AC-005** **Given** several contracts on one event, **When** size is computed, **Then** they count as one position that can lose everything
3. **AC-006** **Given** a complete set that costs less than one, **When** it is offered as free profit, **Then** fees, locked money, cancellation and tie rules are counted first
4. **AC-007** **Given** a personal limit for money or time, **When** software or a message asks for more, **Then** it is refused; only the person can raise it, after a waiting time
5. **AC-008** **Given** a losing day, **When** the next size is computed, **Then** it is not larger because of the loss
6. **AC-009** **Given** an operator that forbids automated use, **When** it is registered, **Then** the system stops at analysis
7. **AC-021** **Given** a site that is by hand only, **When** a good bet is found, **Then** a card shows event, side, site, worst price, amount, reason and end time, no program signs in to the site, and after the end or at a worse price it says *no bet*
8. **AC-022** **Given** a method, **When** it asks for real use, **Then** it is refused before 500 paper bets that were recorded before the result and beat the closing price
9. **AC-023** **Given** the worked bet of §60.4, **When** it is priced, **Then** break-even, profit for each bet, tax and what remains equal the blueprint
10. **AC-024** **Given** secret information, another person's account or a hidden location, **When** a bet would use it, **Then** it is refused
11. **AC-025** **Given** a state or country and an operator, **When** the map of places is read, **Then** it is open, paper only or closed with date and source; an answer for one place never opens another, and a missing answer means paper only

---

### User Story 3 - Protect the whole enterprise (Priority: P1)

Exposures of companies, debts, costs and positions are added up, and the cheapest good protection is proposed.

**Why this priority**: separate books hide one shared risk.

**Independent Test**: plant one currency risk in three places.

**Acceptance Scenarios**:

1. **AC-010** **Given** the same risk in three places, **When** exposures are added, **Then** it is shown once, with its parts
2. **AC-011** **Given** an unwanted risk, **When** protection is proposed, **Then** reducing, netting, instruments, insurance, contracts and doing nothing are compared, in normal and stressed times
3. **AC-012** **Given** a hedge that explains less than the agreed share of what it should cover, **When** the review runs, **Then** it is reported and looked at again
4. **AC-013** **Given** a hedge that would break a limit or add risk, **When** it is proposed, **Then** it is refused like any other order

---

### User Story 4 - Buy and sell goods without fooling yourself (Priority: P2)

Goods are worth what most of them will bring, after every cost, in the time they take.

**Why this priority**: the best price is not the usual price.

**Independent Test**: value 200 units with returns and slow sales.

**Acceptance Scenarios**:

1. **AC-014** **Given** a product that looks cheap, **When** it is valued, **Then** landed cost, returns, damage, fees, tax handling and days to sell are included, with a spread of outcomes
2. **AC-015** **Given** a product with unclear right to resell, a recall or doubtful origin, **When** it is found, **Then** it is refused
3. **AC-016** **Given** a first purchase, **When** it is proposed, **Then** it is a small test lot, with the day on which unsold stock is written down
4. **AC-020** **Given** the same item in a shop, an auction and a resale place, **When** prices are compared, **Then** variant, condition and signs of a fake are compared first, and an unsure match is not a gain

---

### User Story 5 - Create only what may be offered (Priority: P3)

New products and markets are designed and simulated, and a legal answer comes before any offer.

**Why this priority**: a new contract can be a regulated act.

**Independent Test**: design one contract and ask what it needs.

**Acceptance Scenarios**:

1. **AC-017** **Given** a design for a new contract, index or market, **When** it is finished, **Then** it has rules for the result, a simulation with hostile traders, and the licences it would need
2. **AC-018** **Given** a design without a legal answer, **When** somebody wants to offer it, **Then** it is refused

---

### User Story 6 - Keep the working rules of earlier designs (Priority: P2)

Small rules that older designs had worked out are built here and tested one by one.

**Why this priority**: each prevents a loss that somebody already thought of.

**Independent Test**: one made-up case for each rule.

**Acceptance Scenarios**:

1. **AC-026** **Given** the rules `RR-M23`, `RR-M24`, `RR-M25`, `RR-M26`, `RR-M27`, `RR-R10`, `RR-R11`, `RR-R12`, `RR-R13`, `RR-R14`, `RR-R15`, `RR-R16` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
2. **AC-027** **Given** the rules `RR-R22`, `RR-R23`, `RR-R24`, `RR-R25`, `RR-R26`, `RR-R27`, `RR-R28`, `RR-M37`, `RR-M38`, `RR-R30`, `RR-R39`, `RR-R40` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
3. **AC-028** **Given** the rules `RR-M40`, `RR-M49`, `RR-R45`, `RR-R46`, `RR-R52`, `RR-R53`, `RR-R54`, `RR-M52`, `RR-M53`, `RR-R58`, `RR-R59`, `RR-M61` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
4. **AC-029** **Given** a number in one of these rules, **When** it changes, **Then** the change has a date and its evidence, a looser one waits for the owner, and of two differing rules the stricter one holds

### Edge Cases

- An event is cancelled: the rules for cancellation were part of the value.
- A currency hedge ends before the payment: the gap is shown.
- Goods are damaged on the way: insurance and loss are counted in the realized result.
- Two hedges for one risk: the second is refused unless the first is replaced.

## Requirements *(mandatory)*

### Functional Requirements

Markets

- **FR-001**: Every market MUST have a complete record before use, and its state MUST be visible. (AC-001, AC-003)
- **FR-002**: Classes that are not allowed MUST be refused. (`CTL-95`; AC-002)

Events

- **FR-003**: Unclear resolution text MUST refuse a contract. (AC-004)
- **FR-004**: Contracts on one event MUST count as one position with total loss possible. (AC-005, AC-006)
- **FR-005**: Personal limits MUST be tightened by anyone and raised only by the person, and losses MUST never raise a size. (`CTL-96`; AC-007, AC-008)
- **FR-006**: Operators' rules on automation MUST be followed. (AC-009)
- **FR-015**: Bets on sites that are by hand only MUST end as a card for a person. (§60.4; AC-021, AC-024)
- **FR-017**: Every state, country and operator MUST have its own legal state on one map. (`DEC-72`; AC-025)
- **FR-016**: A betting method MUST be proven against closing prices, and every price MUST include tax. (§60.4; AC-022, AC-023)

Hedging

- **FR-007**: Exposures of the whole enterprise MUST be added before a hedge is proposed. (AC-010)
- **FR-008**: Each hedge MUST show its cost, stress result, basis risk and alternatives. (AC-011, AC-012)
- **FR-009**: Hedges MUST pass the same checks as other orders. (AC-013)

Goods

- **FR-010**: Goods MUST be valued at landed cost with a spread of outcomes and days. (AC-014, AC-016)
- **FR-011**: Goods without a clean right to resell MUST be refused. (AC-015)

Creation

- **FR-012**: New products and markets MUST have result rules, a hostile simulation and a legal answer before any offer. (AC-017, AC-018)
- **FR-013**: Every class MUST complete one synthetic life cycle before it counts as simulated. (AC-019)
- **FR-014**: Goods MUST be matched by variant, condition and authenticity before prices are compared. (§64.9; AC-020)
- **FR-018**: The working rules of chapter 66 assigned to this feature MUST each be enforced and named in the answer. (§66; AC-026, AC-027, AC-028, AC-029)

### Key Entities

- **Market record**: class, venue, fees, hours, settlement, result source, legal state, state.
- **Exposure**: risk, amount, place, horizon.
- **Hedge**: exposure, method, cost, stress results, effectiveness, ends.
- **Commerce lot**: product, units, landed cost, outcomes, days, write-down date, right to resell.
- **Personal limit**: kind, amount, set by, waiting time.

## Success Criteria *(mandatory)*

### Measurable Outcomes

Targets come from the blueprint's design values. None has been measured.

- **SC-001**: No contract with planted unclear text gets a value.
- **SC-002**: One planted risk in three places appears once.
- **SC-003**: The value of a test lot can be recomputed by hand.
- **SC-004**: No path raises a personal limit without the person.

## Assumptions

- The existing event-market, hedge, commerce and market-creation code is kept and extended.
- Sports events are closed by default and studied only.
- All results here are studies or simulations.

## Dependencies

| Needs | From |
|---|---|
| Books and exposures of companies | `ALG-LEDGER`, `ALG-OPERATE` |
| Plans, quotes, permits | `ALG-PLANS`, `ALG-REFLEX`, `ALG-EXECUTE` |
| Limits and legal answers | `ALG-AUTH`, `ALG-EXECUTE` |
| Consumed by | `ALG-SHELL`, `ALG-LEARN` |

## Open owner decisions

- **OD-ACTIVITIES**: which classes of market to open first, and in which states and countries event and sports markets may open first. The owner wants them worldwide; until the law of a place is answered, that place is studied with paper bets. Affects FR-002.
- **OD-PARAMS**: the yearly budget for protection against rare events. Until set, hedges are compared and not proposed. Affects FR-008.
