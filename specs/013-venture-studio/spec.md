# Feature Specification: Venture Studio

**Feature Key**: `ALG-VENTURE` (product outcome `PO-13`)

**Feature Branch**: none; the package lives in `specs/013-venture-studio`

**Created**: 2027-01-01

**Status**: Draft

**Input**: "Products are tested with customers and stopped early." Governing source: `docs/blueprint-v4.md`, chapter 25, component `EC-12`.

## Purpose, actors and scope

Most new products fail. Failing in weeks is cheap, and failing in years is not. This feature finds problems that people already pay to remove, tests whether they will pay us, releases money in small steps, and stops a venture on the day its own rule says so.

| Actor | May | May not |
|---|---|---|
| Owner | Approve each step of money, launch and terms; steps of money may be signed in advance in a mandate (`ALG-EXPAND`) | Discover a venture that was never approved |
| Economy steward | Research, test, compute, recommend | Launch; contact customers without approval; change a stop rule after the fact |
| Customer | Try, pay, get a refund | Be misled about what exists |

**In scope**: venture records, evidence of demand and its rank, stop rules, tranches of money, unit economics, comparison of routes, stopping and refunds, and hand-off.

**Out of scope**: building and hosting the product (`ALG-EVOLVE`, `ALG-PLATFORM`), sending and spending (`ALG-EFFECT`), running it once it works (`ALG-OPERATE`), and handling card numbers, which never happens here.

**Terms**: A *tranche* is a limited amount of money for one stage. A *stop rule* is a threshold, fixed beforehand, that ends the venture. *Contribution* is price less every cost that grows with customers. *Churn* is the share of customers who leave in a month. *Acquisition cost* is everything spent to win one paying customer.

## Clarifications

### Session 2027-01-01

Answers come from the governing source, not from the owner.

- Q: Does the capital limit stop a venture even when monthly checks pass? → A: Yes. In the published example every month-6 check passes and the combination still crosses the limit. FR-002, AC-005.
- Q: Are interviews evidence? → A: Yes, for the problem stage, where ten qualified talks are required (§25.3). They never pass the demand test. FR-004, FR-005.
- Q: Who refunds? → A: Refunds are proposals like any payment, approved ahead in the tranche where possible. FR-003.
- Q: Must every venture be software? → A: No. Seventeen product types are listed (§25.2), some held for review of rights or licences. FR-005.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Stop on time (Priority: P1)

Stop rules are fixed before the first money, and a stopped venture stops spending within a day.

**Why this priority**: nobody ends their own project willingly.

**Independent Test**: run a synthetic venture past each threshold.

**Acceptance Scenarios**:

1. **AC-001** **Given** a venture without fixed stop rules, **When** money is asked for, **Then** it is refused
2. **AC-002** **Given** a stop rule that becomes true, **When** the daily check runs, **Then** the venture stops, and no new spending starts later than one day after the rule became true
3. **AC-003** **Given** a request to change a stop rule after money was released, **When** it is made, **Then** it is refused; a new tranche may propose new rules for the future
4. **AC-004** **Given** a stop, **When** it happens, **Then** customers are told and money owed is refunded, each as an approved act, and lessons are recorded
5. **AC-005** **Given** checks that each pass while the cash plan crosses its limit, **When** they are evaluated, **Then** the cash limit stops the venture
6. **AC-022** **Given** a stopped idea with a recorded cause, **When** that cause changes, **Then** the idea opens again and names the change

---

### User Story 2 - Measure payment, not interest (Priority: P1)

Evidence counts by what it costs the buyer to give it.

**Why this priority**: kind words cost nothing.

**Independent Test**: enter mixed evidence for one product.

**Acceptance Scenarios**:

1. **AC-006** **Given** praise, sign-ups, deposits and payments, **When** demand is judged, **Then** payments and deposits outrank the others, and a count of interest never passes the demand test
2. **AC-007** **Given** a stage without its evidence, **When** the venture is moved, **Then** it is refused, naming what is missing
3. **AC-008** **Given** a product that does not exist yet, **When** it is offered in a test, **Then** the offer says so before any money changes hands
4. **AC-009** **Given** a claim of demand without a payment record, **When** it is entered, **Then** it has the lowest rank

---

### User Story 3 - Know what one customer is worth (Priority: P1)

Unit economics come from records, and show when money runs out.

**Why this priority**: growth multiplies a loss.

**Independent Test**: rebuild the published venture from its assumptions.

**Acceptance Scenarios**:

1. **AC-010** **Given** the published assumptions, **When** the model runs, **Then** contribution, customer value, payback, break-even and the lowest cash point match
2. **AC-011** **Given** a changed price of a model or supplier, **When** it takes effect, **Then** contribution is computed again the same day
3. **AC-012** **Given** a plan whose lowest cash point passes the approved amount, **When** it is shown, **Then** the stop limit and the month are shown before money is released
4. **AC-013** **Given** fewer than three groups of customers by month, **When** customer value is shown, **Then** it uses a simple rate and says the evidence is thin

---

### User Story 4 - Release money in steps (Priority: P2)

Each step is a limited approval with its own purpose and end.

**Why this priority**: a large budget hides early failure.

**Independent Test**: ask for three tranches in order.

**Acceptance Scenarios**:

1. **AC-014** **Given** a tranche, **When** it is proposed, **Then** it names purpose, payees by class, limit for each item, total and expiry
2. **AC-015** **Given** spending outside the purpose, limit or date, **When** it is attempted, **Then** it is refused
3. **AC-016** **Given** a launch, **When** it is proposed, **Then** terms, privacy notice and refund rules reviewed by counsel are attached
4. **AC-025** **Given** a mandate with a growth rule (`ALG-EXPAND`), **When** a step of money inside it is due, **Then** no new signature is asked; messages, terms and steps outside it are approved one by one

---

### User Story 5 - Compare the ways (Priority: P2)

After demand is shown, building competes with buying, partnering, investing, licensing and doing nothing.

**Why this priority**: building is only one way to serve a need.

**Independent Test**: compare six routes for one tested need.

**Acceptance Scenarios**:

1. **AC-017** **Given** a venture that passed its demand test, **When** it asks for more money, **Then** six routes are shown with their net value
2. **AC-018** **Given** no route that beats doing nothing, **When** the comparison ends, **Then** the need is rejected with its reason
3. **AC-019** **Given** a near-tie, **When** it is shown, **Then** the route that is easier to reverse is preferred
4. **AC-020** **Given** a venture that runs steadily within its bounds, **When** it is handed over, **Then** it becomes an owned business with its records, and leaves the studio
5. **AC-021** **Given** an invention, a name or a text with possible rights, **When** it would be filed, licensed or made public, **Then** it waits for a search of earlier work, the names of the people who made it, a lawyer's review and the owner's approval.
6. **AC-023** **Given** a tool of the platform that is sold to others, **When** a customer uses it, **Then** the customer's data never reaches our own bids, trades or research
7. **AC-024** **Given** a public record of forecasts, **When** it is published, **Then** it includes the misses, every reader gets the same text, and a lawyer's answer on advice rules is on file

---

### User Story 6 - Our own marketing and sales (Priority: P2)

Each business has people who are told about it honestly, led to a payment and kept.

**Why this priority**: a good product nobody hears about earns nothing.

**Independent Test**: run two synthetic channels, one that causes sales and one that only claims them.

**Acceptance Scenarios**:

1. **AC-026** **Given** a page, post or message, **When** it is written, **Then** each claim has its proof, advertising is marked, and one without proof is not published
2. **AC-027** **Given** two channels, **When** they are compared, **Then** only customers the channel really caused count, against a group that did not see it
3. **AC-028** **Given** a channel where a new customer costs more than they bring, **When** the period ends, **Then** its spending stops
4. **AC-029** **Given** a customer, **When** the record is opened, **Then** it runs from first contact to last payment for that business alone
5. **AC-030** **Given** a person who said stop, **When** any department prepares a contact, **Then** it is refused
6. **AC-031** **Given** a text or a list of recipients that the owner has not approved, **When** sending is asked for, **Then** it ends as a draft
7. **AC-032** **Given** any talk with a person, **When** it starts, **Then** it says that they talk with software, and a question about it is answered truthfully

---

### User Story 7 - Keep the working rules of earlier designs (Priority: P2)

Small rules that older designs had worked out are built here and tested one by one.

**Why this priority**: each prevents a loss that somebody already thought of.

**Independent Test**: one made-up case for each rule.

**Acceptance Scenarios**:

1. **AC-033** **Given** the rules `RR-W09`, `RR-S01`, `RR-S02`, `RR-S03`, `RR-S04`, `RR-S05`, `RR-S06` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
2. **AC-034** **Given** a number in one of these rules, **When** it changes, **Then** the change has a date and its evidence, a looser one waits for the owner, and of two differing rules the stricter one holds

---

### User Story 8 - Close what a full reading found missing (Priority: P2)

Parts of the blueprint that no story above covers.

**Why this priority**: the blueprint asks for it and no task built it.

**Independent Test**: the made-up case named in each condition.

**Acceptance Scenarios**:

1. **AC-035** **Given** a problem, **When** its record is made, **Then** the six questions each have evidence with source, or are marked unknown
2. **AC-036** **Given** a competitor list without doing nothing and the buyer's own work, **When** the concept asks to pass, **Then** it is refused
3. **AC-037** **Given** a source whose terms bar automated reading, **When** it is asked for, **Then** it is left to a person
4. **AC-038** **Given** a claim to be better, **When** it is shown, **Then** it names a proven capability
5. **AC-039** **Given** a right we hold, **When** it is recorded, **Then** cost so far, life left, scope, challengers, income and the people who made it are present or marked unknown
6. **AC-040** **Given** a year, **When** it ends, **Then** keep, license, sell and drop are shown with their value, and the next fee is a duty with a date
7. **AC-041** **Given** no decision before the fee is due, **When** the date comes near, **Then** the owner is asked and nothing is renewed alone
8. **AC-042** **Given** unclear ownership, **When** money for a filing is asked for, **Then** it waits for counsel
9. **AC-043** **Given** a customer who leaves, **When** the exit is done, **Then** the reason is asked once, kept and counted, and leaving did not wait for the answer
10. **AC-044** **Given** the description of a typical customer, **When** it is written, **Then** each statement rests on payments or talks, and a guess is marked
11. **AC-045** **Given** a request to build a profile of a private person from outside sources, **When** it is made, **Then** it is refused
12. **AC-046** **Given** a month, **When** it ends, **Then** cases solved the first time and the three most common reasons for leaving are shown and go to the product as items

---

### User Story 9 - Bring its brains to life (Priority: P2)

Each brain answers from its own inputs, keeps its own memory, is judged from outside and fails as written.

**Why this priority**: a brain that is only a name on a list cannot be trusted or stopped.

**Independent Test**: made-up inputs, a planted case and a switched-off brain.

**Acceptance Scenarios**:

1. **AC-047** **Given** the contract of `BN-28` and made-up inputs of each kind ("Teams, markets, traction"), **When** it is asked, **Then** it gives its outputs ("Stage decisions, reserve plan"), each with sources, version and time, and each number with a range or chance, and a missing input is named
2. **AC-048** **Given** a young company with praise and no paying customer, **When** its next money is asked for, **Then** the base rate of its stage is used, the next step is refused, and the cheapest missing proof is named
3. **AC-049** **Given** the Venture Capital brain is switched off, **When** its answer is needed, **Then** its written fallback holds and is shown: "No new stage money"
4. **AC-050** **Given** results that became known later, **When** a brain of this story is judged, **Then** its measure is computed outside the brain, and its weight follows with the reason
5. **AC-051** **Given** the contract of `BN-29` and made-up inputs of each kind ("Market and customer data with rights"), **When** it is asked, **Then** it gives its outputs ("Segments, price tests, channel plans"), each with sources, version and time, and each number with a range or chance, and a missing input is named
6. **AC-052** **Given** a price test in which the dearer price sells less and earns more, **When** the result is read, **Then** the price that earns more is proposed with its range, and the number of customers behind it
7. **AC-053** **Given** the Commercial brain is switched off, **When** its answer is needed, **Then** its written fallback holds and is shown: "Prices stay"
8. **AC-054** **Given** the contract of `BN-30` and made-up inputs of each kind ("Complaints, searches, patents, technology"), **When** it is asked, **Then** it gives its outputs ("Product concepts, tests, requirements"), each with sources, version and time, and each number with a range or chance, and a missing input is named
9. **AC-055** **Given** two hundred complaints, most of them about one unmet need, **When** needs are grouped, **Then** the need, its buyers and a one-week test are written down, and a similar idea that failed is shown
10. **AC-056** **Given** the Product Innovation brain is switched off, **When** its answer is needed, **Then** its written fallback holds and is shown: "No new concepts"

---

### User Story 10 - Prove this feature against the blueprint's own lists (Priority: P2)

Failures are survived, forms and records keep their rules, and worked examples come out the same.

**Why this priority**: a list that is never tried is only paper.

**Independent Test**: each entry of the lists once, with made-up data.

**Acceptance Scenarios**:

1. **AC-057** **Given** the interfaces `IF-64`, **When** a right, a wrong, an old and a repeated message arrive, **Then** each is handled as its row of Appendix B says: the right one is taken where the row allows it, and a closed interface has no address and answers nothing
2. **AC-058** **Given** the record kinds `DE-38`, **When** one is written, changed, read without a right and reaches its end, **Then** its key, its changeability, its label and its keeping time are those of Appendix C, and no second store claims to be its source
3. **AC-059** **Given** the figures of `WE-25`, `WE-42`, **When** the finished parts work through them, **Then** each amount, order of steps and refusal equals the blueprint to the last digit shown, and a difference is reported as a fault in the program or in the example

### Edge Cases

- A venture uses data whose rights forbid resale: it is held until rights are confirmed in writing.
- A launched product leaks data between customers: it is halted at once.
- Support time grows with each customer: contribution falls and the rule may fire.
- The studio's checks fail to run: releases of money stop, and running products continue within their limits.

## Requirements *(mandatory)*

### Functional Requirements

Discipline

- **FR-001**: Stop rules MUST be fixed before the first tranche and MUST NOT change for money already released. (AC-001, AC-003)
- **FR-002**: A venture whose stop rule is true MUST stop spending within one day. (AC-002, AC-005)
- **FR-003**: Stopping MUST include notice, refunds owed and recorded lessons. (AC-004)

Evidence

- **FR-004**: Demand MUST be judged from records of payment or deposit where payment can be measured. (AC-006, AC-009)
- **FR-005**: A stage MUST NOT pass without its evidence. (AC-007)
- **FR-006**: An offer MUST say what does not exist yet. (AC-008)

Money

- **FR-007**: Unit economics MUST be computed from records and show the lowest cash point. (AC-010 to AC-013)
- **FR-008**: Money MUST be released only in approved tranches with purpose, payees, limits and expiry. (AC-014, AC-015)
- **FR-009**: Launch MUST have terms, privacy notice and refund rules reviewed by counsel. (AC-016)

Choice

- **FR-010**: Every tested need MUST be compared across six routes, doing nothing included. (AC-017 to AC-019)
- **FR-011**: A steady venture MUST be handed over with its records. (AC-020)

Added after the coverage review

- **FR-012**: Rights MUST be checked before anything is filed or published. (AC-021)
- **FR-013**: Stopped ideas MUST reopen with their cause, customers' data MUST stay apart, and a mandate MUST replace signatures only inside its limits. (§64.4, §64.5, §64.7; AC-022, AC-023, AC-024, AC-025)

- **FR-014**: Marketing MUST publish only proven claims and count only customers it caused. (§65.4; AC-026, AC-027, AC-028)
- **FR-015**: Each customer MUST have one record for each business, and a *stop* MUST hold everywhere. (AC-029, AC-030)
- **FR-016**: Sales MUST send only approved text to approved recipients, and MUST NOT pretend to be a person. (AC-031, AC-032)
- **FR-017**: The working rules of chapter 66 assigned to this feature MUST each be enforced and named in the answer. (§66; AC-033, AC-034)
- **FR-018**: The parts of the blueprint listed in this story MUST exist and behave as its conditions say. (§25.3, 25.4, 60.7, 65.1, 65.4; AC-035 to AC-046)
- **FR-019**: Each brain of this story MUST have a contract, a memory of its own, an outside measure and a written way to fail. (§53.3, §57.2; AC-047 to AC-056)
- **FR-020**: The failures, forms, records and examples listed in this story MUST be tried one by one, and each difference reported. (Chapters 46, 47 and 63; Appendices B and C; AC-057 to AC-059)

### Key Entities

- **Venture**: problem, buyer, job, price idea, stage, stop rules, state, lessons.
- **Demand evidence**: kind, rank, customer group, payment record, date.
- **Tranche**: stage, purpose, payee classes, limits, expiry, approval.
- **Unit economics**: period, price, contribution, acquisition cost, churn, lowest cash point.
- **Route comparison**: route, net value, how easily reversed, reason.

### Terms and limits

Section numbers are those of the blueprint. "Proposed" marks a value of this specification that the owner may change.

- **Measures for stop rules**: the cost of winning a customer, retention, margin, payback and cash (§25.6), and a last date.
- **Evidence for each stage**: the table of §25.3.
- **Start of the day**: the one day counts from the time of the measurement that made the rule true. Bills for commitments made before that are paid and listed apart; they are not new spending.
- **Which limit governs**: the smallest of tranche, stage and total. The cash limit overrides all.
- **Refunds, chargebacks, partial months**: refunds and chargebacks lower the revenue of the month they belong to. A partial month is not counted for retention or payback.
- **Two products or two buyers**: each has its own stop rules and economics. The venture stops when the combined cash limit is reached.
- **Steady**: every registered measure inside its bounds for three closed months in a row (proposed).

## Success Criteria *(mandatory)*

### Measurable Outcomes

Targets come from the blueprint's design values. None has been measured.

- **SC-001**: The published venture, including its lowest cash point of $117,691, is rebuilt from its assumptions.
- **SC-002**: No stopped venture shows new spending later than one day after the rule became true. Refunds and earlier commitments are listed apart.
- **SC-003**: No venture has received money without stop rules.
- **SC-004**: No demand test is passed on interest alone.

## Assumptions

- No venture exists. Everything is tested with a synthetic one, and no campaign runs in this phase.
- Payments go through a processor that the owner sets up. Card numbers are never stored.
- A few ventures run at a time.

## Dependencies

| Needs | From |
|---|---|
| Problems and experiments | `ALG-INQUIRY`, `ALG-LAB` |
| Net value and comparison | `ALG-ALLOC` |
| Envelopes and approvals | `ALG-AUTH` |
| Spending and messages | `ALG-EFFECT` |
| Hand-over | `ALG-OPERATE` |

## Open owner decisions

- **OD-PARAMS**: experimental bucket and loss limit for each venture. Until set, no tranche is released. Affects FR-008.
- **OD-OUTREACH**: talking to prospective customers through the product. Until then, people do it and record the result. Affects FR-004.
