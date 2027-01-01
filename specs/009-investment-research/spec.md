# Feature Specification: Investment Research on Paper

**Feature Key**: `ALG-INVEST` (product outcome `PO-09`)

**Feature Branch**: none; the package lives in `specs/009-investment-research`

**Created**: 2027-01-01

**Status**: Draft

**Input**: "An edge is proven on paper before anyone believes it." Governing source: `docs/blueprint-v4.md`, chapters 26 and 31, components `EC-06`, `EC-07` and `EC-15`.

## Purpose, actors and scope

Most strategies that look profitable are not. This feature finds out cheaply and honestly, counts every attempt, trades only on paper, and protects the enterprise from its own hopes. It also keeps account of money promised to private funds.

| Actor | May | May not |
|---|---|---|
| Researcher (person or software) | Register a strategy and test it | Type in the number of trials; hide a failure |
| Economy steward | Set costs, retire strategies, approve a forward test | Turn a paper result into a position |
| Owner | Set a fund mandate and the limit for illiquid money | Have eligibility declared by software |
| Any reader | See results labelled paper | See one without the label |

**In scope**: registration and testing of strategies, paper trading, and the record of private fund commitments, calls, distributions and values.

**Out of scope**: real orders of any kind, connections to a broker or venue, sizing real positions (`ALG-ALLOC`), paying a capital call (`ALG-EFFECT`), the market feeds already running, controls for real execution (`ALG-EXECUTE`), plans with several legs (`ALG-PLANS`) and hedging (`ALG-MARKETS`).

**Terms**: *Paper* means simulated; no money moves. A *trial* is any variant ever run. The *deflated* score reduces a result for the number of trials. An *unfunded commitment* is money promised to a fund and not yet called.

## Clarifications

### Session 2027-01-01

Answers come from the governing source, not from the owner.

- Q: Does a validated strategy authorize anything? → A: No (§26.4). FR-010, AC-021.
- Q: Are private funds covered by the ban on live trading? → A: They are not orders on a venue; they are gated by a mandate and an L5 decision (§31.2), and nothing here pays. FR-012, AC-024.
- Q: What happens to a strategy already running on paper today? → A: It is registered with its known trials and the fact that earlier ones were not counted under this rule. FR-001.
- Q: Who may open the sealed period? → A: Only assurance answers queries against it (§26.4, `AS-02`). FR-005, AC-009.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Count every attempt (Priority: P1)

A strategy is registered before its data is opened, and every run counts.

**Why this priority**: the best of 200 random strategies looks excellent.

**Independent Test**: run random strategies with a known number of variants.

**Acceptance Scenarios**:

1. **AC-001** **Given** a strategy whose hypothesis, universe, costs and passing mark are not registered, **When** a test starts, **Then** it does not run
2. **AC-002** **Given** a run started in any way, **When** it finishes, fails or is stopped, **Then** it is counted as a trial
3. **AC-003** **Given** a report with a trial count typed by a person, **When** it is submitted, **Then** it is refused; the count comes from the register
4. **AC-004** **Given** the worked example with a score of 1.34 after costs and 200 variants, **When** it is judged, **Then** the verdict is "not established"
5. **AC-005** **Given** a strategy that failed, **When** its family is tested again, **Then** the earlier failures are shown and still counted
6. **AC-028** **Given** a strategy that does not say why the price is wrong, who pays, why they go on paying and what would show it has ended, **When** it is registered, **Then** it is refused and the blank is named

---

### User Story 2 - Test it against the past as it was (Priority: P1)

A test sees only what was known at each date and pays realistic costs.

**Why this priority**: the future leaks into the past through revisions, late reports and missing failures.

**Independent Test**: plant a look-ahead error, a delisted company and a revised figure.

**Acceptance Scenarios**:

1. **AC-006** **Given** a planted look-ahead error, **When** the test runs, **Then** it is caught and the result is void
2. **AC-007** **Given** a universe that leaves out companies that later failed, **When** the test starts, **Then** it is refused
3. **AC-008** **Given** fees, spread, delay, impact, borrowing and the cost of the research itself, **When** the result is shown, **Then** each is subtracted and visible
4. **AC-009** **Given** a sealed period, **When** it is queried a second time for the same strategy, **Then** it is refused
5. **AC-010** **Given** a strategy that passes only in one window, or does not beat the passive alternative at the same risk, **When** it is judged, **Then** it does not pass
6. **AC-030** **Given** known dates of forced buying or selling, such as index changes, expiries and auctions, **When** a strategy is tested, **Then** results on and off those dates are shown apart

---

### User Story 3 - Trade on paper (Priority: P1)

Paper orders fill at prices no better than were really on offer, and every trace says paper.

**Why this priority**: the cheapest way to learn what a backtest hides.

**Independent Test**: replay a day of prices with thin trading, a split and a halt.

**Acceptance Scenarios**:

1. **AC-011** **Given** a paper order, **When** it fills, **Then** the price is never better than the opposite quote shown at that time, and the size never more than a set share of volume
2. **AC-012** **Given** a split, dividend, delisting or halt, **When** it happens, **Then** the paper book follows it
3. **AC-013** **Given** any screen, export, message or record with a paper result, **When** it is produced, **Then** it carries the word "paper"; without it, it is refused
4. **AC-014** **Given** later real prices, **When** they are known, **Then** paper fills are compared with them, and the cost assumptions corrected
5. **AC-015** **Given** a missing price or a damaged book, **When** trading continues, **Then** the book is frozen and says so

---

### User Story 4 - Keep the wall (Priority: P1)

No login, route, component or data path joins research to real money.

**Why this priority**: paper research must have no way to become a real order.

**Independent Test**: try to reach a broker from every place research runs.

**Acceptance Scenarios**:

1. **AC-016** **Given** research and laboratory places, **When** a daily test tries to reach a broker or venue that takes orders, **Then** every attempt fails
2. **AC-017** **Given** a paper record, **When** something outside research reads it as a position, **Then** it is refused
3. **AC-018** **Given** a request for live trading from anyone, **When** it is made, **Then** it is refused and recorded, and no setting changes that; only the owner's new decision in place of ADR 0003 (`OD-LIVE`) could reopen the question
4. **AC-026** **Given** a document from a deal room, or anything made from it, **When** investment research asks for it, **Then** it is refused and recorded, and research that already used it is set aside.

---

### User Story 5 - Stop believing in time (Priority: P2)

A passing strategy is followed forward, and retired when its edge is gone.

**Why this priority**: an edge fades before anyone admits it.

**Independent Test**: feed a forward series whose edge disappears half way.

**Acceptance Scenarios**:

1. **AC-019** **Given** a strategy in forward test, **When** a signal is produced, **Then** it is sealed with its time before the outcome exists
2. **AC-020** **Given** an edge that has faded, **When** monitoring finds it, **Then** the strategy is retired and its record kept
3. **AC-021** **Given** a verdict, **When** it is recorded, **Then** it becomes a claim with its evidence, and authorizes nothing
4. **AC-029** **Given** two facts that must be true if the reason is true, **When** one of them fails, **Then** the strategy is demoted even while it earns

---

### User Story 6 - Know what we promised to funds (Priority: P3)

Commitments, calls, distributions and values are recorded, and the money still owed counts from the day of signing.

**Why this priority**: a promise to pay is a debt before it is called.

**Independent Test**: rebuild the published program of three funds.

**Acceptance Scenarios**:

1. **AC-022** **Given** a commitment that is signed, **When** liquidity is computed, **Then** its stressed 24-month calls are reserved from that day
2. **AC-023** **Given** a fund with calls, distributions and a value, **When** its measures are shown, **Then** cash returned is separate from estimated value, the return is marked interim, and the value shows its date
3. **AC-024** **Given** a commitment without a mandate, or over the illiquid limit, **When** it is proposed, **Then** it is refused, and software never declares the owner eligible
4. **AC-025** **Given** all funds calling early while nothing comes back, **When** the stress is run, **Then** the shortfall and its date are shown
5. **AC-027** **Given** a capital call above the open commitment, or outside its notice period or purpose, **When** it is recorded, **Then** it is held, and the mismatch is shown.

---

### User Story 7 - Keep the working rules of earlier designs (Priority: P2)

Small rules that older designs had worked out are built here and tested one by one.

**Why this priority**: each prevents a loss that somebody already thought of.

**Independent Test**: one made-up case for each rule.

**Acceptance Scenarios**:

1. **AC-031** **Given** the rules `RR-M11`, `RR-M12`, `RR-M13`, `RR-M14`, `RR-M15`, `RR-M16`, `RR-M17`, `RR-M18`, `RR-M19`, `RR-M20` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
2. **AC-032** **Given** the rules `RR-M21`, `RR-M22`, `RR-M32`, `RR-W29`, `RR-R43`, `RR-C18`, `RR-L55`, `RR-R55`, `RR-M59`, `RR-M62` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
3. **AC-033** **Given** a number in one of these rules, **When** it changes, **Then** the change has a date and its evidence, a looser one waits for the owner, and of two differing rules the stricter one holds

### Edge Cases

- A forward test needs 1.6 years for a verdict: the page says how long remains, and no one may shorten it by a new registration.
- A price arrives late or is revised: the test keeps what was known then.
- A fund corrects a past statement: a new record corrects it; both remain.
- A strategy is right for the wrong reason: the verdict is about the registered hypothesis only.

## Requirements *(mandatory)*

### Functional Requirements

Tests

- **FR-001**: A strategy MUST be registered before its data is opened, and every run MUST be counted by the register. (AC-001 to AC-003, AC-005)
- **FR-002**: A verdict MUST use the deflated score and a *t* of at least 3. (AC-004, AC-010)
- **FR-003**: Tests MUST use only what was known at each date and universes that include failures. (AC-006, AC-007)
- **FR-004**: All costs MUST be subtracted and shown, including the cost of the research. (AC-008)
- **FR-005**: A sealed period MUST be queried once. (AC-009)

Paper

- **FR-006**: Paper fills MUST be pessimistic, follow corporate actions and be compared with later real prices. (AC-011, AC-012, AC-014)
- **FR-007**: Every paper result MUST say "paper" wherever it appears. (`BR-17`; AC-013)
- **FR-008**: A damaged or unpriced book MUST freeze. (AC-015)

Wall

- **FR-009**: No login, route, component or data path MUST join research to a real order. (`INV-04`, `INV-17`, `CTL-26` to `CTL-29`; AC-016 to AC-018)

Following and funds

- **FR-010**: Forward signals MUST be sealed before outcomes, and faded strategies retired. (AC-019 to AC-021)
- **FR-011**: Unfunded commitments MUST count in liquidity from signing, at their stressed amount. (AC-022, AC-025)
- **FR-012**: Fund measures MUST separate cash from estimates, and commitments MUST respect the mandate and limit. (AC-023, AC-024)

Added after the coverage review

- **FR-013**: Confidential deal material MUST stay out of investment research. (AC-026)
- **FR-014**: A capital call MUST match its commitment before it becomes a duty. (AC-027)
- **FR-015**: Each strategy MUST name its reason, be demoted when the reason fails, and show its results around forced flows. (§64.9; AC-028, AC-029, AC-030)
- **FR-016**: The working rules of chapter 66 assigned to this feature MUST each be enforced and named in the answer. (§66; AC-031, AC-032, AC-033)

### Key Entities

- **Strategy**: family, hypothesis, universe, signal, costs, passing mark, state.
- **Trial**: strategy version, data versions, costs, result, who ran it.
- **Verdict**: score, deflated score, trials, regimes, reasons.
- **Paper order and book**: instrument, side, size, fill, price source, always marked paper.
- **Fund flow**: fund, date, kind, amount, currency, source, and what it corrects.

### Terms and limits

Section numbers are those of the blueprint. "Proposed" marks a value of this specification that the owner may change.

- **Costs**: the first eight rows of the table in §26.5, from fees to the research itself. Taxes only once the owner's tax residence is set.
- **Share of volume**: at most 10% of average daily volume to start, the house rate in today's cost model; the simulator does not enforce it yet (proposed). The risk steward may lower it; the owner may raise it after 24 hours.
- **Faded edge**: the forward result falls below the lower bound that was registered with the strategy, or the registered change test fires. Both are fixed before the forward test.
- **Which mark governs**: both must pass. The registered mark may be stricter than *t* of 3, never looser.
- **Length of a forward test**: computed from the registered score, its skew and its tails, for 95% certainty that the score is above zero (§26.5).

## Success Criteria *(mandatory)*

### Measurable Outcomes

Targets come from the blueprint's design values. None has been measured.

- **SC-001**: A planted look-ahead error is caught every time.
- **SC-002**: The published deflation table and the fund tables are rebuilt from their inputs.
- **SC-003**: Every daily attempt to reach an order-taking venue from research fails.
- **SC-004**: No exported paper result lacks the label.

## Assumptions

- The existing tests, trial counts, simulated venue and live refusals are kept and extended.
- Free official data and prices already collected suffice. No live stream is bought.
- No mandate for funds exists (`UNK-16`), so that part records and models only.

## Dependencies

| Needs | From |
|---|---|
| History as known then | `ALG-MEMORY` |
| Calculation; experiments; claims | `ALG-INQUIRY`, `ALG-LAB`, `ALG-BELIEF` |
| Liquidity and duties | `ALG-LEDGER` |
| The absence probe; what was made from a deal document; the deal room | `ALG-EFFECT`, `ALG-MEMORY`, `ALG-ACQUIRE` |
| Consumed by | `ALG-ALLOC` |

## Open owner decisions

- **OD-LIVE**: whether live trading is ever wanted. This feature makes it neither possible nor easier. The blueprint now designs real execution in chapter 58 and keeps it off; its controls are `ALG-EXECUTE`. Affects FR-009.
- **OD-PARAMS**: a mandate for private funds and a limit for illiquid money. Until set, commitments are refused. Affects FR-012.
