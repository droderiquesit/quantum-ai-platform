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
3. **AC-033** **Given** the example month of §65.3, **When** it is divided, **Then** all six amounts equal the blueprint and add up to the whole
4. **AC-034** **Given** an earmark, **When** it is followed, **Then** its source payment, purpose, date and last use are shown, and an unused one for growth or from the pool returns to the common pool at its date, while tax, reserve and the owner's share never do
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
