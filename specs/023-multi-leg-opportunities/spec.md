# Feature Specification: Opportunities with Many Legs

**Feature Key**: `ALG-PLANS` (product outcome `PO-23`)

**Feature Branch**: none; the package lives in `specs/023-multi-leg-opportunities`

**Created**: 2027-01-01

**Status**: Draft

**Input**: "Relations between markets become plans that survive when only part of them happens." Governing source: `docs/blueprint-v4.md`, chapter 59 and section 59.6, components `EC-20`, `EC-21` and `EC-26`.

## Purpose, actors and scope

Some profit exists only across several markets at once. Those trades fail in the middle more often than they complete. This feature finds them in one graph, values them with every cost and every way to fail, and refuses any plan that does not already know how it ends badly.

| Actor | May | May not |
|---|---|---|
| Search | Propose paths of 2 to 20 legs and more by setting | Treat look-alike contracts as equal |
| Plan engine | Order legs, price each partial state, choose the stored action | Assume that venues act together |
| Regional leader | Lead one plan from start to end | Hand over in the middle |
| Any reader | See the expected result, its parts and the worst case | See only the gain of a full success |

**In scope**: the graph, its freshness, search, valuation, partial states, plans across regions, money that is already in place, and comparison with what happened, all in test environments.

**Out of scope**: the risk check and orders (`ALG-EXECUTE`), prices of single markets (`ALG-REFLEX`), and moving money between venues.

**Terms**: An *edge* turns one thing into another at a price, size, time and probability. A *partial state* is any set of legs that filled while others did not. The *reserved loss* is the most a plan may lose, set aside before it starts.

## Clarifications

### Session 2027-01-01

Answers come from the governing source, not from the owner.

- Q: Can all legs be made to happen together? → A: Only inside one venue that offers it. Across venues never (§59.5, `DEC-61`). FR-006.
- Q: Is twenty the limit? → A: No. It is the first setting; value decides (§59.3, `DEC-62`). FR-004.
- Q: Does this include physical goods? → A: The graph can hold them; buying and selling goods is `ALG-MARKETS` (§59.2, §60.6). FR-001.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Keep one honest graph (Priority: P1)

Each relation has its real cost, time, size and proof.

**Why this priority**: an old price in a graph is a false opportunity.

**Independent Test**: plant a stale edge and a near-twin contract.

**Acceptance Scenarios**:

1. **AC-001** **Given** an edge older than its limit, **When** a search runs, **Then** it is not used
2. **AC-002** **Given** two contracts whose rules differ in one word, **When** they are linked as equal, **Then** it is refused without a proof on record
3. **AC-003** **Given** an edge, **When** it is priced, **Then** fees, spread, impact, borrowing, funding, transfer, tax and time are each visible
4. **AC-018** **Given** a venue or protocol nobody listed, **When** it is found, **Then** it is proposed with its rules, risks and legal question, and no connection is made

---

### User Story 2 - Value the whole, with its failures (Priority: P1)

The value counts each way the plan can go, and money that is stuck.

**Why this priority**: the gain of a full success is the least likely number.

**Independent Test**: value one plan with four legs by hand.

**Acceptance Scenarios**:

1. **AC-004** **Given** a plan with known probabilities for each leg, **When** it is valued, **Then** the result is the sum over all outcomes, with likeness between legs, minus every cost
2. **AC-005** **Given** a plan with positive gain only when everything fills, **When** its expected value is not above zero, **Then** it is refused, and the reason shows the partial states
3. **AC-006** **Given** more legs than the setting allows, **When** a path is found, **Then** it is not proposed; the setting starts at 2 to 20
4. **AC-007** **Given** a plan that needs money at a venue, **When** the money is still on its way, **Then** it does not count, and the plan is refused or made smaller

---

### User Story 3 - Know the exit before the start (Priority: P1)

Each partial state has a stored action and a bound.

**Why this priority**: a plan without an exit becomes a position nobody chose.

**Independent Test**: check all partial states of a plan with eight legs.

**Acceptance Scenarios**:

1. **AC-008** **Given** a plan with eight legs, **When** it is checked, **Then** each of the 255 sets of filled legs, 254 of them partial, has an action: complete, resize, reroute, hedge, hold or unwind, with its worst cost; a partly filled or unknown leg counts at the amount that makes the loss largest
2. **AC-009** **Given** one partial state without an action, **When** the plan is offered, **Then** it is refused
3. **AC-010** **Given** a plan that is accepted, **When** the worst case is computed, **Then** that loss is reserved first, and the plan does not start without it
4. **AC-011** **Given** a leg that does not fill by its time, **When** the deadline passes, **Then** the stored action runs without asking anyone
5. **AC-017** **Given** plans of twenty legs, **When** they run in simulation with rejects, partial fills, silence and cuts, **Then** no loss passes the reserved amount except by a market gap, which is named as such

---

### User Story 4 - Work across regions (Priority: P2)

One region leads, silence means no, and each finishes alone.

**Why this priority**: two regions cannot decide at the same instant.

**Independent Test**: run a plan with two legs in each of two simulated regions and cut the link at each step.

**Acceptance Scenarios**:

1. **AC-012** **Given** a plan over two regions, **When** the second does not answer in time, **Then** nothing starts
2. **AC-013** **Given** a link that breaks after the start, **When** each region continues, **Then** it follows its own stored action, and positions are compared when the link returns
3. **AC-014** **Given** a message from an older round, **When** it arrives, **Then** it is refused

---

### User Story 5 - Learn from each plan (Priority: P2)

What happened is set beside what was expected, by leg and by cost.

**Why this priority**: models of cost are wrong until corrected.

**Independent Test**: compare 1,000 simulated plans with their values.

**Acceptance Scenarios**:

1. **AC-015** **Given** a finished plan, **When** it is recorded, **Then** difference by part is shown: price, fees, delay, fills, exit
2. **AC-016** **Given** a kind of plan whose results stay below expectation, **When** the review runs, **Then** its probabilities are corrected, and it stops if value is gone

---

### User Story 6 - Keep the working rules of earlier designs (Priority: P2)

Small rules that older designs had worked out are built here and tested one by one.

**Why this priority**: each prevents a loss that somebody already thought of.

**Independent Test**: one made-up case for each rule.

**Acceptance Scenarios**:

1. **AC-019** **Given** the rules `RR-M50` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
2. **AC-020** **Given** a number in one of these rules, **When** it changes, **Then** the change has a date and its evidence, a looser one waits for the owner, and of two differing rules the stricter one holds

### Edge Cases

- A market closes early: legs there are treated as not filled.
- One leg fills far beyond its size by an error: the extra is a position with its own exit and a report.
- Twenty legs: allowed by the setting, rarely worth it; the value shows why.
- Two plans need the same stock: one reservation wins.

## Requirements *(mandatory)*

### Functional Requirements

Graph

- **FR-001**: Edges MUST carry cost, size, time, probability and age, and stale edges MUST NOT be used. (AC-001, AC-003)
- **FR-002**: Equality MUST need a recorded proof. (AC-002)

Value

- **FR-003**: Value MUST be the sum over outcomes, with dependence and all costs, and MUST be above zero to proceed. (AC-004, AC-005)
- **FR-004**: The number of legs MUST be a setting, 2 to 20 at first. (AC-006)
- **FR-005**: Only money and stock already in place MUST count. (AC-007)

Exit

- **FR-006**: Each partial state MUST have a stored action with a bound. (`INV-18`, `CTL-91`; AC-008, AC-009)
- **FR-007**: The worst loss MUST be reserved first, and deadlines MUST act alone. (AC-010, AC-011)

Regions

- **FR-008**: One region MUST lead, silence MUST mean no, and old messages MUST be refused. (AC-012 to AC-014)

Learning

- **FR-009**: Results MUST be compared with expectation by part and correct the models. (AC-015, AC-016)
- **FR-010**: Plans up to the highest number of legs MUST be tested with realistic failures. (AC-017)
- **FR-011**: New venues MUST be proposed and never joined alone. (§64.9; AC-018)
- **FR-012**: The working rules of chapter 66 assigned to this feature MUST each be enforced and named in the answer. (§66; AC-019, AC-020)

### Key Entities

- **Edge**: from, to, price by size, costs, time, probability, proof, seen at.
- **Plan**: legs, order, deadlines, actions by partial state, expected value, reserved loss.
- **Leg**: edge, size, place, deadline, state.
- **Money need**: venue, currency, amount, when, in place.

## Success Criteria *(mandatory)*

### Measurable Outcomes

Targets come from the blueprint's design values. None has been measured.

- **SC-001**: All 255 partial fills of an eight-leg plan have an action and a bound.
- **SC-002**: In a million simulated courses no plan loses more than its reserve, except by a market gap, which is named.
- **SC-003**: No plan uses a stale or unproven edge.

## Assumptions

- The existing graph, search, cost deductions, plan and multi-leg order code are kept and extended.
- All runs use simulated venues and regions.
- Lasting profit from such trades for a small operator is a hypothesis.

## Dependencies

| Needs | From |
|---|---|
| Regions, envelopes, peer messages | `ALG-REGION` |
| Exact books, terms by date | `ALG-REFLEX` |
| Permits, order life, positions | `ALG-EXECUTE` |
| Consumed by | `ALG-MARKETS`, `ALG-SHELL`, `ALG-LEARN` |

## Open owner decisions

- **OD-ACTIVITIES**: which markets to connect in the graph first. Until answered, simulated venues and recorded data. Affects FR-001.
