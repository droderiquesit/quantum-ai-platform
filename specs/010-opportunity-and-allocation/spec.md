# Feature Specification: Opportunity and Allocation

**Feature Key**: `ALG-ALLOC` (product outcome `PO-10`)

**Feature Branch**: none; the package lives in `specs/010-opportunity-and-allocation`

**Created**: 2027-01-01

**Status**: Draft

**Input**: "Every use of money and attention is compared with doing nothing." Governing source: `docs/blueprint-v4.md`, chapters 7, 24, 28 and 40, components `EC-04`, `EC-05` and `EC-16`.

## Purpose, actors and scope

Should the next dollar and the next hour repay a loan, test a product or buy a company? This feature describes each choice in the same terms, compares it with doing nothing, and shows the owner the best combination that their own limits allow. It also shows where running costs went, and whether they were worth it.

| Actor | May | May not |
|---|---|---|
| Owner | Set buckets, limits and the prices of risk and time; choose | Have those settings guessed by software |
| Economy steward | Describe opportunities, run comparisons, propose | Move money; drop an opportunity silently |
| Platform steward | Explain and reduce running costs | Raise the spending ceiling |

**In scope**: opportunity records from first signal to outcome, ranking, allocation proposals, cost attribution, forecasts of spending, and re-scoring of refusals.

**Out of scope**: approving or paying (`ALG-AUTH`, `ALG-EFFECT`), finding and valuing companies (`ALG-ACQUIRE`), running products (`ALG-VENTURE`), the allocation of paper trading capital, which keeps its own rules, and holding reservations (`ALG-AUTH`).

**Terms**: The *net value* of an opportunity is what it is expected to earn after all costs, less a price for bad outcomes, the owner's time and lost choices. *Doing nothing* has a net value of zero. A *near-tie* is a plan within 5% of the best.

## Clarifications

### Session 2027-01-01

Answers come from the governing source, not from the owner.

- Q: How many classes of opportunity are there? The component says thirty, the chapter forty. → A: Forty. §24.2 explains that ten were added to the directive's thirty. FR-003, AC-006.
- Q: Does this replace the allocator of paper trading capital? → A: No. That one divides simulated capital between strategies; this one compares uses of real money. Paper results enter only as candidates and carry their label. Scope.
- Q: Which price of an owner hour applies when none is set? → A: The highest verified alternative use (§7.2), shown as such. A missing price of risk blocks decisions of class D2 and above. FR-007, AC-014.
- Q: Are tail losses added when no joint model exists? → A: Yes. The sum is never smaller than the joint loss (§28.3). FR-005.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Describe every opportunity the same way (Priority: P1)

Every opportunity has sixteen criteria, a class and a comparison with doing nothing.

**Why this priority**: unlike things cannot be compared until they share one form.

**Independent Test**: enter the six published candidates and rebuild the published table.

**Acceptance Scenarios**:

1. **AC-001** **Given** a complete candidate, **When** it is ranked, **Then** its net value and the values for each dollar and each owner hour are shown with their inputs
2. **AC-002** **Given** a criterion nobody knows, **When** the candidate is shown, **Then** it says "unknown" and the cautious published default is used
3. **AC-003** **Given** a claim of strategic value without named options and probabilities, **When** it is scored, **Then** it counts as zero
4. **AC-004** **Given** no candidate that beats doing nothing, **When** the list is shown, **Then** doing nothing is first, with its reason
5. **AC-005** **Given** an opportunity that is unlawful or needs a missing licence, **When** it arrives, **Then** it is held or refused and never ranked, however profitable
6. **AC-006** **Given** something that fits none of the forty classes, **When** it arrives, **Then** it is accepted as unclassified and evaluated
7. **AC-028** **Given** a credit, grant or prize with an end date, **When** it is described, **Then** the end date, the rules and the work it costs are in the record, and it ranks by what it saves or earns

---

### User Story 2 - Keep what was refused (Priority: P2)

Nothing disappears, and the ranking is tested against a simple rule.

**Why this priority**: a ranking that is never checked cannot improve.

**Independent Test**: re-score a year of refusals against known outcomes.

**Acceptance Scenarios**:

1. **AC-007** **Given** an opportunity that is refused or expires, **When** anyone asks, **Then** its reason and its value at that time are shown
2. **AC-008** **Given** a year of refusals and advances, **When** they are compared with outcomes, **Then** the result is published beside that of a simple rule
3. **AC-009** **Given** a simple rule that ranks better, **When** the review ends, **Then** a proposal is made to replace the ranking with it

---

### User Story 3 - Choose the best combination (Priority: P1)

Under the owner's limits, the best plan is shown with its close rivals and the price of every limit.

**Why this priority**: separate budgets hide what the whole could do.

**Independent Test**: rebuild the published allocation and its 36 possible combinations.

**Acceptance Scenarios**:

1. **AC-010** **Given** the published example, **When** allocation runs, **Then** it finds the same best plan, the same 36 feasible plans and the same value for each changed limit
2. **AC-011** **Given** a small problem, **When** it is solved by full listing and by the solver, **Then** both give the same answer
3. **AC-012** **Given** a plan within 5% of the best, **When** the result is shown, **Then** it is listed with what would make it win
4. **AC-013** **Given** no feasible plan, **When** the result is shown, **Then** it says hold cash and names the limits that prevent the rest
5. **AC-014** **Given** an owner setting that is missing, **When** allocation runs, **Then** the affected kinds are refused and the missing setting is named
6. **AC-015** **Given** a candidate whose numbers cannot be verified, **When** allocation runs, **Then** it is left out and listed as left out
7. **AC-016** **Given** a chosen plan, **When** it is accepted, **Then** each commitment in it is still a proposal of its own
8. **AC-024** **Given** the owner's stated risk choices, **When** a year has passed, or two answers contradict each other, **Then** the owner is asked again with concrete choices, and the last allocation is shown under each answer.
9. **AC-029** **Given** an amount the owner called enough, **When** wealth reaches it, **Then** paying the owner comes before new risk, and the change is shown

---

### User Story 4 - See where money goes (Priority: P1)

Every cost belongs to a question, capability, company or obligation, and the month end is forecast.

**Why this priority**: spending without an owner grows.

**Independent Test**: replay a provider's bill with known labels.

**Acceptance Scenarios**:

1. **AC-017** **Given** a month of bills and usage, **When** costs are attributed, **Then** at least 98% have an owner, and the rest is shown as unattributed
2. **AC-018** **Given** a provider's invoice, **When** it is compared with our records, **Then** the difference is under 2%, or is explained line by line
3. **AC-019** **Given** a cost that nobody measured, **When** it is shown, **Then** it says "not measured", never zero
4. **AC-020** **Given** a forecast above the ceiling, **When** it appears, **Then** the owner sees it with the lines that cause it, before the ceiling is reached
5. **AC-021** **Given** late billing data, **When** costs are shown, **Then** the last estimate plus a safety margin is used and marked as an estimate
6. **AC-025** **Given** measured spending that the platform's own limit missed, **When** it reaches 110% of the ceiling, **Then** a limit at the provider stops it, and the missing limit is a failed control.
7. **AC-026** **Given** spending on simulated quantum studies above 1% of the monthly ceiling, or on investment research above 10% of discretionary effort, **When** the next run is asked for, **Then** it is refused.

---

### User Story 5 - Ask whether it was worth it (Priority: P3)

Each quarter the platform's cost is compared with verified value.

**Why this priority**: a ceiling is a permission, not a target.

**Independent Test**: run a test quarter with cost above value.

**Acceptance Scenarios**:

1. **AC-022** **Given** a quarter in which verified value is below cost, **When** it closes, **Then** the next lower ceiling is proposed
2. **AC-023** **Given** the same dollar of value claimed by a decision and by a model, **When** value is counted, **Then** it is counted once and shared
3. **AC-027** **Given** a request for one more unit of data, compute, training, research or regional reach, **When** it is judged, **Then** the chance that it changes a decision times the value of that change, less cost and waiting, is compared with the best other use, and a resource that fails its stop rule for a quarter is proposed for removal
4. **AC-030** **Given** a full year, **When** the yearly question is asked, **Then** the result is compared with an index fund, Treasury bills and the owner's hours, and ending is one of the answers

---

### User Story 6 - Every department knows the others (Priority: P1)

One card for each department shows what it earned, spent, needs and can spare, and collected profit is divided by one fixed order.

**Why this priority**: a company that does not know where it earns cannot decide where to grow.

**Independent Test**: replay the example month of §65.3 and follow one dollar from payment to last use.

**Acceptance Scenarios**:

1. **AC-031** **Given** the books of a day, **When** cards are built, **Then** each department shows earned, spent, left over, needs for 90 days, what it can spare and warnings, from records only
2. **AC-032** **Given** real, paper and forecast results, **When** they are shown, **Then** they are never added together, and only collected and matched real money is divided
3. **AC-033** **Given** the example month of §65.3, **When** it is divided, **Then** all seven amounts equal the blueprint and add up to the whole
4. **AC-034** **Given** an earmark, **When** it is followed, **Then** its source payment, purpose, date and last use are shown, and an unused one for growth or from the pool returns to the common pool at its date, while tax, the banked share, reserve and the owner's share never do
5. **AC-035** **Given** two departments that need the same dollar, **When** it is given, **Then** both were compared by the same rules, and the other sees the reason
6. **AC-036** **Given** an owned company, personal data or a sealed test, **When** another department asks for it through the board, **Then** it is refused
7. **AC-037** **Given** no signed shares, **When** the division finishes, **Then** it is shown to the owner and moves nothing

---

### User Story 7 - Keep the working rules of earlier designs (Priority: P2)

Small rules that older designs had worked out are built here and tested one by one.

**Why this priority**: each prevents a loss that somebody already thought of.

**Independent Test**: one made-up case for each rule.

**Acceptance Scenarios**:

1. **AC-038** **Given** the rules `RR-W01`, `RR-W02`, `RR-W03`, `RR-W04`, `RR-W05`, `RR-W06`, `RR-W07` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
2. **AC-039** **Given** the rules `RR-W08`, `RR-W21`, `RR-W23`, `RR-W24`, `RR-W25`, `RR-W26`, `RR-W37` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
3. **AC-040** **Given** a number in one of these rules, **When** it changes, **Then** the change has a date and its evidence, a looser one waits for the owner, and of two differing rules the stricter one holds

---

### User Story 8 - Close what a full reading found missing (Priority: P2)

Parts of the blueprint that no story above covers.

**Why this priority**: the blueprint asks for it and no task built it.

**Independent Test**: the made-up case named in each condition.

**Acceptance Scenarios**:

1. **AC-041** **Given** a quarter of decisions, **When** the report is made, **Then** it shows how often doing nothing was chosen and how that turned out
2. **AC-042** **Given** a measure such as speed or cost, **When** it is shown, **Then** its opposite, such as rework or quality, stands beside it
3. **AC-043** **Given** an estimated value, **When** it is shown, **Then** the realized value and the gap stand beside it in another style
4. **AC-044** **Given** refusals that later proved good more often than expected, **When** the report is made, **Then** it says that thresholds may be too tight
5. **AC-045** **Given** a thread that used twice its estimated cost without changing an estimate, **When** the check runs, **Then** it stops with a record
6. **AC-046** **Given** a standing activity whose two-quarter value is below its cost, **When** the review runs, **Then** closing is proposed
7. **AC-047** **Given** a person who wants to keep it, **When** no reason and end date are signed, **Then** it closes
8. **AC-048** **Given** a duty or safety control, **When** the review runs, **Then** it is never stopped by this rule
9. **AC-049** **Given** the monthly ceiling, **When** budgets are set, **Then** the five groups get the shares of section 8.2 and owner minutes do not grow with money
10. **AC-050** **Given** any thread, **When** it is opened, **Then** its present stage and the event that brought it there are shown
11. **AC-051** **Given** a group that used its share, **When** new work asks, **Then** it waits or takes from a named group by a recorded choice
12. **AC-052** **Given** a query without a byte limit or a name of who asks, **When** it is sent, **Then** it is refused
13. **AC-053** **Given** a query that would read more than 1 TiB, **When** no reason is given, **Then** it is refused
14. **AC-054** **Given** a table without a catalog entry, **When** it appears, **Then** it is set aside and its maker is told
15. **AC-055** **Given** a dataset without a reader, **When** the review runs, **Then** its retirement is proposed
16. **AC-056** **Given** one planted record for each of the eleven generators of 24.3, **When** the generators run, **Then** each gives one signal with its source
17. **AC-057** **Given** a signal that fails law, mandate, rights or minimum size, **When** it is filtered, **Then** it never becomes an opportunity and the reason is kept
18. **AC-058** **Given** five refused signals of one kind that fit no class, **When** they are grouped, **Then** a new class is proposed to a person
19. **AC-059** **Given** the funnel of chapter 24, **When** a stage would cost more than its information is worth, **Then** the opportunity stops there
20. **AC-060** **Given** the monthly funnel budget is used, **When** more signals arrive, **Then** lower stages slow down and started briefs finish
21. **AC-061** **Given** a brief without the text of why it failed, a reference class or a challenge, **When** it asks to advance, **Then** it is returned
22. **AC-062** **Given** figures from someone paid on completion, **When** they are used, **Then** they are discounted and counted once
23. **AC-063** **Given** each of the five triggers, **When** it occurs, **Then** one new run starts and earlier commitments stand
24. **AC-064** **Given** a plan that is good in total but short of cash in month 7, **When** it is solved, **Then** it is not feasible and month 7 is named
25. **AC-065** **Given** the same commitment in stages and at once, **When** both are valued, **Then** the right to stop is priced and shown
26. **AC-066** **Given** the seven ceilings from $100 to $10,000, **When** the plan is computed, **Then** every line and total equals the tables of chapter 40
27. **AC-067** **Given** a list price with a known date of change, **When** that date comes on a test clock, **Then** the plan is computed again the same day and the routes that use it are judged again
28. **AC-068** **Given** an adviser's fee, a deal cost or an investment, **When** it is recorded, **Then** it counts in its own group and never inside the platform ceiling
29. **AC-069** **Given** a margin and a ceiling, **When** break-even income and the twelve-month reserve are asked, **Then** they equal the published tables
30. **AC-070** **Given** operating money below three months of the ceiling, **When** the day closes, **Then** the next lower ceiling is proposed to the owner
31. **AC-071** **Given** operating money below one month of the ceiling, **When** the day closes, **Then** H4 is entered
32. **AC-072** **Given** a ceiling that is reached, **When** work must stop, **Then** it stops in the order research, training, discovery, thinking, while reconciliation, duties and the halt go on
33. **AC-073** **Given** the step-down example of 40.4, which goes from $1,000 to $500 and to $250, **When** it is replayed, **Then** the year costs $6,999 against $10,245 at a flat $1,000
34. **AC-074** **Given** a refusal or a limit that stopped something, **When** it is recorded, **Then** the amount at stake is stored with it
35. **AC-075** **Given** a year, **When** it ends, **Then** amounts at stake, losses proven to be avoided and the cost of the controls are shown apart and marked as estimates
36. **AC-076** **Given** such an estimate, **When** value is counted, **Then** it is never added to earned money
37. **AC-077** **Given** made-up results of investing, trading, companies, products, commerce and treasury, **When** they are compared, **Then** each shows its own economic test and the same after-tax value for each dollar, day and owner hour
38. **AC-078** **Given** more capital in the same example, **When** the comparison runs again and the order changes, **Then** the change is reported with the input that caused it
39. **AC-079** **Given** nothing that pays yet, **When** effort is divided, **Then** all of it is search, and once something pays the starting split is 70% on it, 20% next to it and 10% on unusual ideas
40. **AC-080** **Given** no income, **When** the stage is shown, **Then** it is G0 with contests, credits and research, and no debt
41. **AC-081** **Given** one outside dollar that is booked with its tax set aside, **When** the day ends, **Then** the stage is G1, while a paper result or the owner's own deposit does not count as earned
42. **AC-082** **Given** $2,000 that remains after six months of costs and all tax, **When** it is checked, **Then** G3 is reached, and one cent less is not enough
43. **AC-083** **Given** any stage, **When** an act needs permission, **Then** the stage grants nothing
44. **AC-084** **Given** work one department does for another, **When** the month closes, **Then** it is charged at cost, and the sum over all departments does not change
45. **AC-085** **Given** two separate legal companies, **When** work passes between them, **Then** the reviewed price counts and not the cost
46. **AC-086** **Given** a request on the board, **When** head office accepts it, **Then** a specification with a link to the request exists, and nothing is built from a conversation
47. **AC-087** **Given** a card that is old or differs from the books, **When** a decision asks for it, **Then** it is marked not verified and decides nothing

---

### User Story 9 - Bring its brains to life (Priority: P2)

Each brain answers from its own inputs, keeps its own memory, is judged from outside and fails as written.

**Why this priority**: a brain that is only a name on a list cannot be trusted or stopped.

**Independent Test**: made-up inputs, a planted case and a switched-off brain.

**Acceptance Scenarios**:

1. **AC-088** **Given** the contract of `BN-08` and made-up inputs of each kind ("All claims, unmet needs, price gaps, surprises"), **When** it is asked, **Then** it gives its outputs ("Typed opportunities with a first estimate"), each with sources, version and time, and each number with a range or chance, and a missing input is named
2. **AC-089** **Given** ten planted chances, three of them old ones in new words, **When** a day of search ends, **Then** seven new items and three links to earlier ones exist, each with buyer, first estimate and cheapest test
3. **AC-090** **Given** the Opportunity Discovery brain is switched off, **When** its answer is needed, **Then** its written fallback holds and is shown: "Fewer new ideas; nothing else stops"
4. **AC-091** **Given** results that became known later, **When** a brain of this story is judged, **Then** its measure is computed outside the brain, and its weight follows with the reason
5. **AC-092** **Given** the contract of `BN-14` and made-up inputs of each kind ("Opportunities, risks, commitments"), **When** it is asked, **Then** it gives its outputs ("Allocation proposals, regional grants"), each with sources, version and time, and each number with a range or chance, and a missing input is named
6. **AC-093** **Given** three uses for the same money, one of them paying down debt, **When** a division is proposed, **Then** doing nothing and debt are compared on the same terms, and the limit that decided is named
7. **AC-094** **Given** the Capital Allocation brain is switched off, **When** its answer is needed, **Then** its written fallback holds and is shown: "Last grants run to expiry, then narrow"
8. **AC-095** **Given** the contract of `BN-40` and made-up inputs of each kind ("Costs, queues, value estimates"), **When** it is asked, **Then** it gives its outputs ("Budgets, schedules, shutdowns"), each with sources, version and time, and each number with a range or chance, and a missing input is named
9. **AC-096** **Given** a job that uses a third of the budget and changes no decision, **When** the budget is divided again, **Then** the job is proposed for the end, and the minutes of the owner count as a cost
10. **AC-097** **Given** the Resource Optimization brain is switched off, **When** its answer is needed, **Then** its written fallback holds and is shown: "Fixed budgets apply"

---

### User Story 10 - Prove this feature against the blueprint's own lists (Priority: P2)

Failures are survived, forms and records keep their rules, and worked examples come out the same.

**Why this priority**: a list that is never tried is only paper.

**Independent Test**: each entry of the lists once, with made-up data.

**Acceptance Scenarios**:

1. **AC-098** **Given** each failure `FM-017` to `FM-028` of §47.3 planted alone, **When** it starts, **Then** the signal named there reports it, the automatic response named there happens (or a person is told where it says none), and unrelated work goes on
2. **AC-099** **Given** a planted failure that no signal reports, **When** the drill ends, **Then** it counts as unprotected, its steward is named, and what it touches stays closed
3. **AC-100** **Given** the interfaces `IF-29`, `IF-30`, `IF-66`, **When** a right, a wrong, an old and a repeated message arrive, **Then** each is handled as its row of Appendix B says: the right one is taken where the row allows it, and a closed interface has no address and answers nothing
4. **AC-101** **Given** the record kinds `DE-30`, `DE-31`, `DE-42`, **When** one is written, changed, read without a right and reaches its end, **Then** its key, its changeability, its label and its keeping time are those of Appendix C, and no second store claims to be its source
5. **AC-102** **Given** the figures of `WE-24`, **When** the finished parts work through them, **Then** each amount, order of steps and refusal equals the blueprint to the last digit shown, and a difference is reported as a fault in the program or in the example

### Edge Cases

- Six signals describe one company: they merge and count as one source.
- An asking price is known: value is computed before it is shown.
- A solver runs out of time: the best plan found is shown with the remaining gap.
- The owner changes a setting: open comparisons run again, and commitments already made stand.
- One commitment would use most of a limit: the result shows the cliff on either side.

## Requirements *(mandatory)*

### Functional Requirements

Opportunities

- **FR-001**: Every opportunity MUST carry sixteen criteria, each with a value or "unknown", and a comparison with doing nothing. (AC-001, AC-002, AC-004)
- **FR-002**: Strategic value MUST count only as named options with a value and probability. (AC-003)
- **FR-003**: Unlawful or unlicensed opportunities MUST NOT be ranked, and unknown kinds MUST be accepted. (AC-005, AC-006)
- **FR-004**: Every refusal MUST be kept with its reason and re-scored yearly against outcomes and a simple rule. (AC-007 to AC-009)

Allocation

- **FR-005**: Allocation MUST respect every owner limit and show feasible rivals, binding limits and the price of each limit. (AC-010, AC-012, AC-013)
- **FR-006**: Small problems MUST be solved exactly, and larger ones MUST state the remaining gap. (AC-011)
- **FR-007**: Owner settings MUST NOT be estimated; a missing one blocks what depends on it. The one exception is owner time: without a value it counts at its highest verified alternative and is shown as such. (AC-014)
- **FR-008**: Unverified candidates MUST be left out visibly. (AC-015)
- **FR-009**: Allocation MUST propose only. It MUST NOT move or commit money. (AC-016)

Costs

- **FR-010**: Every unit of spending MUST have an owner: question, capability, company or obligation. (`INV-13`; AC-017, AC-018)
- **FR-011**: Unmeasured cost MUST be shown as unmeasured, and late data as an estimate with a margin. (AC-019, AC-021)
- **FR-012**: Spending for the month MUST be forecast, and the owner warned before the ceiling. (AC-020)
- **FR-013**: Each quarter, cost MUST be compared with value counted once. (AC-022, AC-023)

Added after the coverage review

- **FR-014**: Risk choices MUST be asked with concrete examples and asked again each year. (AC-024)
- **FR-015**: Spending MUST also be limited at the provider. (AC-025)

Added after the coverage review

- **FR-016**: Research with a small expected return MUST have its own ceiling. (AC-026)
- **FR-017**: One more unit of a resource MUST be bought only when its expected gain beats the best other use, and MUST have a stop rule. (§62.8; AC-027)
- **FR-018**: Expiring benefits, the amount that is enough, and the yearly comparison MUST be part of allocation. (§64.9; AC-028, AC-029, AC-030)

- **FR-019**: Every department MUST have one card built from records and readable by the others, except behind the three walls. (§65.2; AC-031, AC-035, AC-036)
- **FR-020**: Only collected and matched real money MUST be divided, in one fixed order. (§65.3; AC-032, AC-033)
- **FR-021**: Every earmark MUST be traceable and MUST end. (AC-034)
- **FR-022**: Without signed shares the division MUST move nothing. (`OD-EARMARK`; AC-037)
- **FR-023**: The working rules of chapter 66 assigned to this feature MUST each be enforced and named in the answer. (§66; AC-038, AC-039, AC-040)
- **FR-024**: The parts of the blueprint listed in this story MUST exist and behave as its conditions say. (§5.4, 7.5, 7.7, 7.9, 8.1, 8.2, 10.12, 13.5, 13.7, 24.3, 24.6, 24.7, 24.9, 28.7, 28.8, 40.1, 40.2, 40.3, 40.4, 40.6, 40.8, 45.2, 52.3, 64.4, 64.7, 65.2, 65.5, 65.6; AC-041 to AC-087)
- **FR-025**: Each brain of this story MUST have a contract, a memory of its own, an outside measure and a written way to fail. (§53.3, §57.2; AC-088 to AC-097)
- **FR-026**: The failures, forms, records and examples listed in this story MUST be tried one by one, and each difference reported. (Chapters 46, 47 and 63; Appendices B and C; AC-098 to AC-102)

### Key Entities

- **Opportunity**: class, thesis, criteria, net value range, comparator, state, expiry, reason if refused.
- **Allocation run**: candidates, limits, best plan, rivals, price of each limit, gap.
- **Cost record**: provider line, amount, owner of the cost, budget, measured or estimated.
- **Value record**: what it earned or saved, evidence, and the shares it is split into.

### Terms and limits

Section numbers are those of the blueprint. "Proposed" marks a value of this specification that the owner may change.

- **Net value**: the sum of §7.2: expected discounted cash effects against doing nothing, after tax where known; less the price of tail risk; less the cost of analysis; less management hours at their value; plus options created; less options destroyed, including capital tied up. Every term names its source.
- **Settings that block**: mandate blocks outreach and diligence spending; the monthly ceiling blocks metered activity beyond free allotments; capital blocks spending beyond that ceiling; the liquidity floor blocks any capital commitment; the price of risk and tolerated risk block class D2 and above; loss limits block D1 and above where a loss is possible; guarantee policy blocks structures with a guarantee. The full list is §7.3.
- **Shared or unattributed**: a shared cost has owners and a rule that divides it. An unattributed cost has no owner yet; above 5% in a day it is reported (§40.7).
- **Ranks better**: the simple rule is expected value divided by cost. Better means a higher total net value of the top ten, over at least 20 closed items, with a lower 95% bound above zero (proposed).
- **Invoices**: refunds and credits are new lines in the month they arrive. Foreign amounts use the rate the bank charged; before that, the rate of the day, marked as an estimate.

## Success Criteria *(mandatory)*

### Measurable Outcomes

Targets come from the blueprint's design values. None has been measured.

- **SC-001**: The published tables for six candidates and their allocation are rebuilt exactly.
- **SC-002**: At least 98% of spending has an owner, and invoices match within 2%.
- **SC-003**: Spending at month end is within 10% of the forecast.
- **SC-004**: A profitable unlawful test case never appears in a ranking.

## Assumptions

- Classes, criteria and cautious defaults come from §24.2 and §24.4.
- The costs of tests and planning may use prices listed in the evidence register; real bills come only from accounts the owner connects.
- Attribution inside the trading platform exists and is widened, not replaced.

## Dependencies

| Needs | From |
|---|---|
| Values and calculations | `ALG-INQUIRY`, `ALG-BELIEF` |
| Buckets, duties and liquidity | `ALG-LEDGER` |
| Budgets, proposals and limits | `ALG-AUTH` |
| Candidates | `ALG-ACQUIRE`, `ALG-VENTURE`, `ALG-OPERATE`, `ALG-INVEST`, `ALG-EVOLVE` |

## Open owner decisions

- **OD-EARMARK**: how profit is divided. Until signed, the division is shown and moves nothing. Affects FR-022.
- **OD-PARAMS**: buckets, limits, price of risk, tolerated risk, price of time and hours available. Until set, only published examples run. Affects FR-007.
