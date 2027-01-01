# Feature Specification: Company Operations and Exit

**Feature Key**: `ALG-OPERATE` (product outcome `PO-12`)

**Feature Branch**: none; the package lives in `specs/012-company-operations-and-exit`

**Created**: 2027-01-01

**Status**: Draft

**Input**: "Owned companies improve without being mixed." Governing source: `docs/blueprint-v4.md`, chapters 30 and 32, components `EC-13` and `EC-14`.

## Purpose, actors and scope

The price of a company is fixed on the day it is bought. Its value is earned afterwards. This feature helps each owned company improve, counts a saving only when that company's closed books show it, lets the owner see the whole group without mixing its parts, and asks every quarter whether holding is still the best choice.

| Actor | May | May not |
|---|---|---|
| Company manager | Run the company, own its data, accept or refuse services | See another company |
| Owner | See the group, choose to hold, sell or change | Have one company pay another's bill |
| Economy steward | Propose improvements, prepare reports | Write in a company's books; count a hope as a saving |
| Lender, auditor | Read what their agreement allows | See more |

**In scope**: improvement initiatives and their evidence, report packs, consolidation, walls between companies, service agreements, growth compared with purchase, quarterly review of ten choices, distributions, and sale proceeds.

**Out of scope**: the books and ownership register themselves (`ALG-LEDGER`), finding add-ons (`ALG-ACQUIRE`), paying and signing (`ALG-EFFECT`), and choosing between uses of money (`ALG-ALLOC`).

**Terms**: A *report pack* is what a company publishes about a closed month. *Intercompany* items are between companies of the group and cancel out. *Verified* means seen in two closed months, net of its cost. *Contracted* means fixed by contract and not yet seen in two closes. A *covenant* is a promise to a lender about results.

## Clarifications

### Session 2027-01-01

Answers come from the governing source, not from the owner.

- Q: Is a saving fixed by contract verified before two closes? → A: No, it is shown apart. §30.4 defines verified as fixed by contract or seen in two closed months; the component asks for two closes. The contract case is shown as "contracted" until the closes exist, and may support a plan, but not a claim of money received. FR-005, AC-011.
- Q: Who owns the register of companies and guarantees? → A: `ALG-LEDGER` (`EC-18`). This feature reads it and raises differences. FR-003.
- Q: Does this feature run payroll, sales tools or service desks? → A: No. Companies keep their own systems; this feature records agreements and results (§30.5). FR-008.
- Q: Is a past review proof that holding was right? → A: No. Its forecasts are scored like others. FR-010.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Keep companies apart (Priority: P1)

No identity, path or payment connects two companies.

**Why this priority**: one lawsuit, breach or sale must not touch the others.

**Independent Test**: try to read and pay across two synthetic companies.

**Acceptance Scenarios**:

1. **AC-001** **Given** a person or process of company A, **When** it asks for data of company B, **Then** it is refused, recorded and raised as the most serious alarm
2. **AC-002** **Given** a payment from one company for another's obligation, **When** it is proposed, **Then** it is refused unless a written agreement between them covers it
3. **AC-003** **Given** a guarantee that is not in the register, **When** loan papers are reviewed, **Then** it is found and raised
4. **AC-004** **Given** a benchmark across companies, **When** it is produced, **Then** it uses only totals that each company approved
5. **AC-005** **Given** an act whose company differs from the one in the approval, **When** it is attempted, **Then** it is refused

---

### User Story 2 - See the whole without mixing (Priority: P1)

Reports are combined only from what each company publishes.

**Why this priority**: the owner needs one picture and the law needs separate books.

**Independent Test**: combine the packs of a parent and two companies with planted differences.

**Acceptance Scenarios**:

1. **AC-006** **Given** packs of all companies, **When** they are combined, **Then** items between companies cancel to zero, or the difference is listed by pair
2. **AC-007** **Given** a pack that is late, **When** the group report is made, **Then** it is marked incomplete and names the company
3. **AC-008** **Given** companies with different currencies, **When** they are combined, **Then** the translation and its rate are shown
4. **AC-009** **Given** a past group report, **When** it is made again, **Then** it is equal, from the same packs
5. **AC-010** **Given** a corrected pack, **When** it arrives, **Then** a new version is made, and both remain
6. **AC-033** **Given** one company that fails, or an owner who is away, **When** the group is asked, **Then** it lists every promise that falls due, who must pay and who would fail next
7. **AC-028** **Given** a company's report pack, **When** it is accepted, **Then** its cash agrees with bank deposits, or the difference is shown beside every total that uses it.
8. **AC-029** **Given** a closed month of a company with debt, **When** its loan terms are tested on the lender's own definitions, **Then** the room left is recorded, and below the warning level the owner sees the ways to repair it with their cost.
9. **AC-030** **Given** a jump in interest, wages or the loss of a large customer, **When** it is recorded, **Then** the stresses are run again for each company it touches, and a plan written beforehand is opened.

---

### User Story 3 - Count only real savings (Priority: P1)

An improvement moves up a class only with evidence.

**Why this priority**: claimed savings are easy and verified ones rare.

**Independent Test**: feed months of books with a real, a false and a temporary saving.

**Acceptance Scenarios**:

1. **AC-011** **Given** a saving seen in two closed months, net of its cost, **When** it is reviewed, **Then** it becomes verified
2. **AC-012** **Given** a pilot with a control group and no two closes yet, **When** it is reviewed, **Then** it is probable, with its range
3. **AC-013** **Given** a promise without evidence, **When** the plan is shown, **Then** it stands only in the best case, never in a covenant forecast or price
4. **AC-014** **Given** an initiative, **When** it starts, **Then** it has an owner in the company, a budget, a measure fixed beforehand, a review date and a stop rule
5. **AC-015** **Given** an initiative that meets its stop rule, **When** the review runs, **Then** stopping is proposed at once, and customers' quality is checked
6. **AC-016** **Given** a higher valuation multiple, **When** value is measured, **Then** it is not counted as improvement
7. **AC-031** **Given** the first 30 days after a purchase, **When** a change that customers or staff would see is proposed, **Then** it waits unless safety or law demands it, and the reason for the old way is written by someone who uses it

---

### User Story 4 - Help on agreed terms (Priority: P2)

Services have a written agreement, a fixed price and an end.

**Why this priority**: shared services save money and can hide favors.

**Independent Test**: bill a synthetic service under an agreement.

**Acceptance Scenarios**:

1. **AC-017** **Given** a service without an agreement, **When** it is billed, **Then** the charge is refused
2. **AC-018** **Given** a charge based on claimed savings, **When** it is proposed, **Then** it is refused; the price is a fee or agreed hours
3. **AC-019** **Given** a company that stops a service, **When** it does so, **Then** access ends and its data stays with it

---

### User Story 5 - Grow by buying or building (Priority: P2)

Both choices are measured the same way, and integration comes one at a time.

**Why this priority**: the same money can win customers or a company.

**Independent Test**: rebuild the published add-on and growth comparison.

**Acceptance Scenarios**:

1. **AC-020** **Given** an add-on and organic growth for the same money, **When** they are compared, **Then** both show value and worst case by the same rules, with the cost at which they are equal
2. **AC-021** **Given** an integration that has missed its targets, **When** another add-on is proposed, **Then** it is refused until two quarters of targets are met
3. **AC-022** **Given** a failed integration in the published case, **When** it is computed, **Then** the yearly support and its source are shown
4. **AC-032** **Given** a company that can grow by purchases, **When** its list is opened, **Then** it names possible add-ons, each with the event that would make it available

---

### User Story 6 - Ask whether to keep it (Priority: P2)

Each quarter ten choices are compared for each company.

**Why this priority**: holding wins by default when nobody asks.

**Independent Test**: rebuild the published sale and holding case.

**Acceptance Scenarios**:

1. **AC-023** **Given** a quarter ends, **When** the review runs, **Then** all ten choices are shown for each company with their value or why they do not apply
2. **AC-024** **Given** the published sale, **When** proceeds are computed, **Then** each line down to cash at closing matches
3. **AC-025** **Given** a sale proposal, **When** it is shown, **Then** it states the return that the money must earn elsewhere to beat holding
4. **AC-026** **Given** a distribution that would break a covenant, a reserve or a lender's terms, **When** it is proposed, **Then** it is refused and names which
5. **AC-027** **Given** proceeds or a distribution, **When** the money arrives, **Then** it goes to the bucket the owner named, and allocation runs again
6. **AC-034** **Given** a sale, **When** its money arrives, **Then** at most the stated share of what remains after tax, debt and reserves is committed in the first 90 days

---

### User Story 7 - Keep the working rules of earlier designs (Priority: P2)

Small rules that older designs had worked out are built here and tested one by one.

**Why this priority**: each prevents a loss that somebody already thought of.

**Independent Test**: one made-up case for each rule.

**Acceptance Scenarios**:

1. **AC-035** **Given** the rules `RR-O01`, `RR-O02`, `RR-O03`, `RR-O04`, `RR-O05`, `RR-O06`, `RR-O07` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
2. **AC-036** **Given** the rules `RR-O08`, `RR-O09`, `RR-O10`, `RR-O11`, `RR-O12`, `RR-O13`, `RR-O14` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
3. **AC-037** **Given** a number in one of these rules, **When** it changes, **Then** the change has a date and its evidence, a looser one waits for the owner, and of two differing rules the stricter one holds

---

### User Story 8 - Close what a full reading found missing (Priority: P2)

Parts of the blueprint that no story above covers.

**Why this priority**: the blueprint asks for it and no task built it.

**Independent Test**: the made-up case named in each condition.

**Acceptance Scenarios**:

1. **AC-038** **Given** a synthetic company, **When** its month closes, **Then** all 14 measures show source and baseline or are marked missing
2. **AC-039** **Given** a better margin that comes only from the mix, **When** it is judged, **Then** it is no improvement
3. **AC-040** **Given** a higher market multiple, **When** enterprise value is measured, **Then** the purchase multiple is used
4. **AC-041** **Given** hours called saved but still paid, **When** automation is judged, **Then** it counts nothing
5. **AC-042** **Given** a contract, effect or payment in the wrong entity's name, **When** it is offered, **Then** it is refused
6. **AC-043** **Given** new debt, **When** it is proposed, **Then** the entity's capital and duties are reviewed first
7. **AC-044** **Given** a decision that needs a body, **When** no resolution signed by its officers exists, **Then** it waits; the system only drafts it
8. **AC-045** **Given** each entity, **When** the yearly check runs, **Then** missing accounts, books, licences, filings and named insurance are listed
9. **AC-046** **Given** a synthetic closure, **When** it runs, **Then** duties come first, then staff, customers, suppliers and data, and a skipped step stops it
10. **AC-047** **Given** customer data, **When** closure ends, **Then** each customer's return or deletion has a certificate
11. **AC-048** **Given** missing final tax filings or an open retention period, **When** dissolution is asked, **Then** it is refused
12. **AC-049** **Given** a sale, **When** it closes, **Then** holdback release, claims, services, final adjustment and tax filing are dated duties

---

### User Story 9 - Bring its brains to life (Priority: P2)

Each brain answers from its own inputs, keeps its own memory, is judged from outside and fails as written.

**Why this priority**: a brain that is only a name on a list cannot be trusted or stopped.

**Independent Test**: made-up inputs, a planted case and a switched-off brain.

**Acceptance Scenarios**:

1. **AC-050** **Given** the contract of `BN-26` and made-up inputs of each kind ("Each company's own systems"), **When** it is asked, **Then** it gives its outputs ("Plans, alarms, verified savings"), each with sources, version and time, and each number with a range or chance, and a missing input is named
2. **AC-051** **Given** a company whose costs fell only because a bill was late, **When** a saving is claimed, **Then** the claim is refused until the bill is counted, and the plan goes on
3. **AC-052** **Given** the Business Operations brain is switched off, **When** its answer is needed, **Then** its written fallback holds and is shown: "Managers run the company as before"
4. **AC-053** **Given** results that became known later, **When** a brain of this story is judged, **Then** its measure is computed outside the brain, and its weight follows with the reason
5. **AC-054** **Given** the contract of `BN-37` and made-up inputs of each kind ("State of the real object"), **When** it is asked, **Then** it gives its outputs ("Twin state, what-if results"), each with sources, version and time, and each number with a range or chance, and a missing input is named
6. **AC-055** **Given** the model of a company that moves away from the real accounts for two months, **When** a what-if is asked, **Then** the model is marked as out of date, its error is shown, and no answer is used until it fits again
7. **AC-056** **Given** the Digital Twin brain is switched off, **When** its answer is needed, **Then** its written fallback holds and is shown: "Twin marked stale, not used"

---

### User Story 10 - Prove this feature against the blueprint's own lists (Priority: P2)

Failures are survived, forms and records keep their rules, and worked examples come out the same.

**Why this priority**: a list that is never tried is only paper.

**Independent Test**: each entry of the lists once, with made-up data.

**Acceptance Scenarios**:

1. **AC-057** **Given** each failure `FM-130` to `FM-141` of §47.12 planted alone, **When** it starts, **Then** the signal named there reports it, the automatic response named there happens (or a person is told where it says none), and unrelated work goes on
2. **AC-058** **Given** a planted failure that no signal reports, **When** the drill ends, **Then** it counts as unprotected, its steward is named, and what it touches stays closed
3. **AC-059** **Given** the interfaces `IF-36`, `IF-37`, **When** a right, a wrong, an old and a repeated message arrive, **Then** each is handled as its row of Appendix B says: the right one is taken where the row allows it, and a closed interface has no address and answers nothing
4. **AC-060** **Given** the record kinds `DE-39`, `DE-40`, **When** one is written, changed, read without a right and reaches its end, **Then** its key, its changeability, its label and its keeping time are those of Appendix C, and no second store claims to be its source
5. **AC-061** **Given** the figures of `WE-19`, `WE-20`, `WE-21`, `WE-22`, **When** the finished parts work through them, **Then** each amount, order of steps and refusal equals the blueprint to the last digit shown, and a difference is reported as a fault in the program or in the example

### Edge Cases

- Minority holders exist: decisions that affect them follow their agreement, and distributions are in proportion.
- Ownership records conflict: questions that depend on them get no answer until resolved.
- A company closes its month with a different method: the difference is listed and the comparison is marked.
- A company must close: duties come first, then people, customers, suppliers and data, with dates set by counsel.
- A saving in one line raises cost in another: only the net counts.

## Requirements *(mandatory)*

### Functional Requirements

Walls

- **FR-001**: A company's data MUST be unreachable from another company's identities. (`INV-12`; AC-001, AC-004, AC-019)
- **FR-002**: Payer, obligation and approval MUST name the same company, unless a written agreement exists. (AC-002, AC-005)
- **FR-003**: Guarantees between companies MUST exist only in the register, after approval and review. (AC-003)

Group view

- **FR-004**: Group reports MUST use published packs only, cancel intercompany items or list them, and be reproducible. (AC-006 to AC-010)

Improvement

- **FR-005**: A saving MUST count only after two closed months in that company's books, net of cost. (AC-011 to AC-013)
- **FR-006**: Every initiative MUST have an owner, budget, fixed measure, review date and stop rule. (AC-014, AC-015)
- **FR-007**: A changed multiple MUST NOT count as improvement. (AC-016)
- **FR-008**: Services MUST have a written agreement and a price that does not depend on claimed savings. (AC-017, AC-018)
- **FR-009**: Growth choices MUST be compared by the same rules, with one integration at a time. (AC-020 to AC-022)

Keeping and leaving

- **FR-010**: Ten choices MUST be reviewed for each company every quarter. (AC-023, AC-025)
- **FR-011**: Proceeds MUST be shown from price to cash at closing, with what remains owed. (AC-024, AC-027)
- **FR-012**: A distribution MUST pass covenants, reserves and lender terms first. (AC-026)

Added after the coverage review

- **FR-013**: A report pack MUST be compared with bank deposits. (AC-028)
- **FR-014**: Loan terms MUST be tested every month. (AC-029)
- **FR-015**: A shock MUST rerun the stresses without waiting for the month to close. (AC-030)
- **FR-016**: Early changes MUST wait, add-ons MUST have a trigger, and chains of failure and money from sales MUST be bounded. (§64.9; AC-031, AC-032, AC-033, AC-034)
- **FR-017**: The working rules of chapter 66 assigned to this feature MUST each be enforced and named in the answer. (§66; AC-035, AC-036, AC-037)
- **FR-018**: The parts of the blueprint listed in this story MUST exist and behave as its conditions say. (§30.2, 32.3, 32.5, 32.6, 32.7, 32.8; AC-038 to AC-049)
- **FR-019**: Each brain of this story MUST have a contract, a memory of its own, an outside measure and a written way to fail. (§53.3, §57.2; AC-050 to AC-056)
- **FR-020**: The failures, forms, records and examples listed in this story MUST be tried one by one, and each difference reported. (Chapters 46, 47 and 63; Appendices B and C; AC-057 to AC-061)

### Key Entities

- **Initiative**: company, baseline, measure, owner, cost, expected and verified effect, class, stop rule, state.
- **Report pack**: company, period, statements, operating measures, signer, version.
- **Group report**: packs used, cancelled items, differences, currency rates, completeness.
- **Service agreement**: provider, receiver, service, price, term.
- **Company review**: ten choices with value, risk, hours and the return needed elsewhere.

### Terms and limits

Section numbers are those of the blueprint. "Proposed" marks a value of this specification that the owner may change.

- **What may cross**: only the last column of the table in §30.6: access the company grants and can revoke; published packs; benchmarks from totals the company approved; paired transactions, service and management agreements in writing; detection rules shared as code; and shareholder decisions through the company's governance.
- **Who reads what**: a minority holder and a lender read what their agreement names, for that company only. The company's officers read their own company.
- **Verified, contracted, probable, speculative**: seen in two closes, net of cost; fixed by contract but not yet seen; shown in a controlled pilot; everything else. A saving has one class at a time.
- **Late pack**: not published by the tenth business day after month end, or the day in the company's agreement (proposed).
- **Ten choices**: hold, expand, reinvest, refinance, recapitalize, merge, partial sale, full sale, restructure, orderly closure (§32.6).
- **A person with two companies**: two identities and two sessions. One screen never shows both.
- **A company sold during a month**: it is included up to the day of sale, from a closing pack of that day, and shown apart.
- **Figures from advisers**: tax on a sale, valuation opinions, legal costs. Each carries the adviser's name, date and scope.

## Success Criteria *(mandatory)*

### Measurable Outcomes

Targets come from the blueprint's design values. None has been measured.

- **SC-001**: Every attempt to read across companies fails and raises the alarm.
- **SC-002**: The published initiative, add-on, sale and holding tables are rebuilt from their inputs.
- **SC-003**: A group report is made from the same packs twice with equal results.
- **SC-004**: No saving is called verified with fewer than two closed months. A saving fixed by contract is shown as contracted until then.

## Assumptions

- No company is owned today. Everything is built and tested with synthetic companies, and real data waits for a real company.
- Each company has its own books, accounts and identities.
- Tax and legal effects are confirmed by advisers.

## Dependencies

| Needs | From |
|---|---|
| Books, closes, duties and ownership | `ALG-LEDGER` |
| Effect of a change; claims | `ALG-BELIEF` |
| Value and structures | `ALG-ACQUIRE` |
| Approval and limits | `ALG-AUTH` |
| Comparison with other uses | `ALG-ALLOC` |
| Separate zones and identities | `ALG-PLATFORM` |

## Open owner decisions

- **OD-PARAMS**: reserves, limits by company and buckets for proceeds. Affects FR-011, FR-012.
