# Feature Specification: Enterprise Ledger

**Feature Key**: `ALG-LEDGER` (product outcome `PO-03`)

**Feature Branch**: none; the package lives in `specs/003-enterprise-ledger`

**Created**: 2027-01-01

**Status**: Draft

**Input**: "The owner knows what is held, owed and promised." Governing source: `docs/blueprint-v4.md`, chapter 27, section 45.5, components `EC-01`, `EC-02`, `EC-03`, `EC-18`, `EC-19`.

## Purpose, actors and scope

The owner can ask what money there is, what it may be used for, what must be paid and who owns what. The answers come from entries that always balance and are never edited, compared with the bank every day. Money that has not been checked counts as not available.

| Actor | May | May not |
|---|---|---|
| Owner | Approve adjustments, move money between purposes, sign a month's close, pay at the bank | Edit or delete an entry |
| Accountant or adviser | Propose signed adjustments, read everything for their entity | Post directly |
| Posting rule | Create entries from matched events | Post from an event it has no rule for |
| Model or agent | Suggest a match or a category for a person to confirm | Post, confirm a match, clear a difference, state a balance |

**In scope**: entries for each legal entity, purpose buckets and reservations, comparison with statements, obligations and their calendar, who owns what, closing a month.

**Out of scope**: moving money (a person does that, `ALG-EFFECT` records it), consolidated accounts (`ALG-OPERATE`), loan modelling (`ALG-ACQUIRE`), comparing roads and loan offers worldwide (`ALG-TREASURY`), limits (`ALG-AUTH`), trading positions beyond today's paper books.

**Terms**: a *break* is any difference between the ledger and an outside statement. *Available* money is in a purpose bucket, confirmed by a statement within three business days, and neither restricted nor committed.

## Clarifications

### Session 2027-01-01

Answers come from the governing source, not from the owner.

- Q: May anything be posted to a month that is being closed? → A: A soft-closed month accepts only adjustments signed by a person; a closed month accepts nothing (§45.5). FR-016, AC-005.
- Q: How long may a bank statement be out of date before its money stops counting? → A: Three business days (§27.3). FR-008, AC-012.
- Q: Who may move money between purposes? → A: Only the owner, by approving a proposal (§27.3). FR-009, AC-011.
- Q: What if there is no bank feed? → A: The owner uploads the bank's export; it is read by the same rules (§27.5). FR-011, AC-017.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Books that balance and cannot be rewritten (Priority: P1)

Each legal entity keeps its own books. An entry balances or is refused. A mistake is corrected with a reversal.

**Why this priority**: every other figure in the product is derived from these.

**Independent Test**: post synthetic entries from many callers at once, then try to alter them by every route.

**Acceptance Scenarios**:

1. **AC-001** **Given** an entry whose debits and credits differ in any currency, **When** it is posted, **Then** it is refused and nothing changes
2. **AC-002** **Given** a posted entry, **When** anyone tries to change or remove it, including an administrator of the application, **Then** it is refused
3. **AC-003** **Given** the same event, **When** it arrives twice, or after a crash, **Then** it is posted once
4. **AC-004** **Given** a wrong entry, **When** it is corrected, **Then** a reversal and a new entry point to the original and both remain
5. **AC-005** **Given** a closed month, **When** an entry dated in it arrives, **Then** it is refused, with the instruction to post in the open month with a reference
6. **AC-006** **Given** the full history, **When** balances are computed again from the first entry, **Then** they equal the stored ones to the smallest unit
7. **AC-007** **Given** one entry altered directly in storage, **When** the chain is checked, **Then** the change is detected and the entity's figures are marked not verified

---

### User Story 2 - The same dollar is never promised twice (Priority: P1)

Money sits in six buckets: reserve, operating, investment, acquisition, research, experimental. Each shows what is restricted, committed and available.

**Why this priority**: it is the simplest way a small enterprise gets into trouble.

**Independent Test**: use the blueprint's worked position of $1,000,000 and many requests at once.

**Acceptance Scenarios**:

1. **AC-008** **Given** the worked position in section 27.3, **When** available money is shown, **Then** it is $719,500 in total and $90,000 in the experimental bucket
2. **AC-009** **Given** $90,000 available for experiments and $719,500 overall, **When** $100,000 is requested for an experiment, **Then** it is refused and the bucket is named
3. **AC-010** **Given** two requests for the last dollar, **When** they arrive together, **Then** exactly one succeeds
4. **AC-011** **Given** a request to move money between buckets, **When** it is made, **Then** it becomes a proposal for the owner and changes nothing by itself
5. **AC-012** **Given** an account with no matching statement for more than three business days, **When** money is requested from it, **Then** nothing is available

---

### User Story 3 - Prove the books against the bank (Priority: P1)

Statement lines, receipts and entries are matched by rule. What does not match is classified, aged and given to someone.

**Why this priority**: a ledger nobody compared is an opinion.

**Independent Test**: feed synthetic statements with planted errors of each of the six kinds.

**Acceptance Scenarios**:

1. **AC-013** **Given** statements with planted errors of all six kinds (timing, missing entry, missing statement line, amount, duplicate, unknown), **When** they are compared, **Then** every error is found and given the right class
2. **AC-014** **Given** a difference nobody can explain, **When** the day ends, **Then** it stays visible and ages; no balancing entry is made
3. **AC-015** **Given** a suggested match from a model, **When** nobody confirms it, **Then** it stays a suggestion
4. **AC-016** **Given** a difference older than three business days, **When** the owner opens the screen, **Then** it is at the top, and new exposure from that account is blocked
5. **AC-017** **Given** the bank feed is unavailable, **When** a person uploads the bank's own export, **Then** it is read by the same rules, and the source of each line is recorded
6. **AC-028** **Given** a difference traced to a wrong posting rule, **When** a person confirms it, **Then** that version of the rule stops posting and its new entries wait as open differences.

---

### User Story 4 - Keep every promise (Priority: P1)

Every duty to pay, file, renew or notify has a document, a date, a buffer and reserved money.

**Why this priority**: a missed payment or filing costs more than most mistakes.

**Independent Test**: simulate seven days without the system and compare with the last export.

**Acceptance Scenarios**:

1. **AC-018** **Given** an invoice that arrives twice with small differences in its number, **When** it is recorded, **Then** it becomes one obligation with two sources
2. **AC-019** **Given** an obligation due soon and a discretionary request for the same money, **When** both are considered, **Then** the obligation is funded first
3. **AC-020** **Given** a seven-day outage, **When** the owner uses the last offline copy, **Then** nothing due in that time is missing from it
4. **AC-021** **Given** any halt state, **When** an obligation falls due, **Then** the calendar still shows it and still warns
5. **AC-022** **Given** a changed bank account on an invoice, **When** it is recorded, **Then** payment is held until the change is confirmed by another channel
6. **AC-027** **Given** confirmed balances and recorded duties, **When** the daily projection runs, **Then** expected and stressed cash for 13 weeks and 24 months show each shortfall with its date, and a loan that ends within 18 months is raised.
7. **AC-029** **Given** the register of assets and contracts, **When** the yearly insurance review is due, **Then** each important asset or duty without cover, or with too little, is listed.

---

### User Story 5 - Know who owns what (Priority: P2)

Entities, interests, officers and signing rights are recorded with the dates they held.

**Why this priority**: it matters once there is more than one entity, and mistakes are legal ones.

**Independent Test**: use twenty synthetic structures with hand-computed answers.

**Acceptance Scenarios**:

1. **AC-023** **Given** a structure with indirect holdings, **When** ownership at a past date is asked, **Then** the economic share and the voting share are both right and shown apart
2. **AC-024** **Given** an interest with no document, **When** it is entered, **Then** it is refused

---

### User Story 6 - Close a month (Priority: P2)

The system prepares a month; the owner signs it. Between the two, the month is soft-closed and takes only adjustments signed by a person.

**Why this priority**: the first close can be done by hand from the same figures.

**Independent Test**: close a synthetic month with one open difference, then without it.

**Acceptance Scenarios**:

1. **AC-025** **Given** a month with an unexplained difference, or a transfer between entities that does not match, **When** close is requested, **Then** it is refused and the reason is named; a payment that is only in transit is listed and does not block
2. **AC-026** **Given** a month that is ready, **When** the owner signs, **Then** the month locks, and the report carries the rates, rules and entries behind each figure
3. **AC-030** **Given** a closed month, **When** the report is made, **Then** it shows how many months the reserve would last, and warns below the owner's reserve of 12 months of the ceiling plus 10%.
4. **AC-031** **Given** several purchases of one holding, **When** a sale is planned, **Then** the choice of tax lots and its effect on tax are shown as a question for the tax adviser; nothing is chosen alone

---

### User Story 7 - One wallet for the whole world (Priority: P1)

Money is added once. The wallet shows all of it, supplies every place from one source and takes back what is not needed.

**Why this priority**: topping up each exchange by hand leaves money idle in one place and missing in another.

**Independent Test**: replay the worked movement of §27.13 on synthetic accounts.

**Acceptance Scenarios**:

1. **AC-032** **Given** accounts at banks, brokers and exchanges in three currencies, **When** the wallet is opened, **Then** it shows the total, each place, each currency, what is free, held and on its way, and the age of each figure
2. **AC-033** **Given** new owner money, **When** it arrives in the home account, **Then** every place can be supplied from it, and no screen asks for a second deposit elsewhere
3. **AC-034** **Given** a place below its floor, above its ceiling or between them, **When** supply is calculated, **Then** it is filled to the target, emptied to the target or left alone
4. **AC-035** **Given** the worked movement of §27.13, **When** it is replayed, **Then** every amount and the total equal the blueprint before, during and after the transfers
5. **AC-036** **Given** money on its way, **When** something wants to spend it, **Then** it is refused until arrival is confirmed, and the total never changes
6. **AC-037** **Given** a place that is unregistered, newer than 24 hours or of another owner, or a move of money between two exchanges without a signed flow mandate, **When** a transfer is proposed, **Then** it is refused and the reason is named
7. **AC-038** **Given** money at a place plus money on its way above the most that may be lost there, **When** supply is calculated, **Then** the amount is refused, not reduced in silence
8. **AC-039** **Given** a statement that differs from the books, a halt or unreserved due bills, **When** supply is calculated, **Then** that place, or everything, gets no money, and the books are not changed to fit
9. **AC-040** **Given** two legal entities, **When** the wallet shows them together, **Then** no transfer between them is made by supply, and each total stays its own
10. **AC-041** **Given** no signed ranges, **When** supply finishes, **Then** it ends as one list for the owner, and no program can send it
11. **AC-042** **Given** the Monday example of §27.13, **When** it is planned, **Then** the money leaves on Thursday before 17:00, and not on Friday
12. **AC-043** **Given** several ways to send with fee, speed, latest hour and closed days at both ends, **When** a need is planned, **Then** the cheapest way that arrives in time is chosen, and a need that no way can meet is reported at once with its date
13. **AC-044** **Given** an uncertain need, **When** it is weighed, **Then** money moves only if the expected cost of being without it is larger than the cost of moving it
14. **AC-045** **Given** needs larger than the money, **When** they are ordered, **Then** duties come first, then protection of open positions, then the best use for its risk
15. **AC-046** **Given** a month of forecasts, **When** it ends, **Then** each is scored by place and kind, and ranges change only inside signed limits

---

### User Story 8 - Keep the working rules of earlier designs (Priority: P2)

Small rules that older designs had worked out are built here and tested one by one.

**Why this priority**: each prevents a loss that somebody already thought of.

**Independent Test**: one made-up case for each rule.

**Acceptance Scenarios**:

1. **AC-047** **Given** the rules `RR-R11`, `RR-W10`, `RR-W11`, `RR-W12`, `RR-W13`, `RR-W14`, `RR-W15`, `RR-W16`, `RR-W17`, `RR-W18`, `RR-W19` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
2. **AC-048** **Given** the rules `RR-W20`, `RR-W22`, `RR-R31`, `RR-W27`, `RR-W31`, `RR-W32`, `RR-W33`, `RR-W34`, `RR-W35`, `RR-W36` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
3. **AC-049** **Given** a number in one of these rules, **When** it changes, **Then** the change has a date and its evidence, a looser one waits for the owner, and of two differing rules the stricter one holds

---

### User Story 9 - Close what a full reading found missing (Priority: P2)

Parts of the blueprint that no story above covers.

**Why this priority**: the blueprint asks for it and no task built it.

**Independent Test**: the made-up case named in each condition.

**Acceptance Scenarios**:

1. **AC-050** **Given** an invoice without an order or proof of delivery, or with another amount, **When** the list is made, **Then** the line is left out and the reason is named
2. **AC-051** **Given** an approved list, **When** one payee, amount, account or date changes, **Then** the approval is void
3. **AC-052** **Given** a bank payment that was on no approved list, **When** it is matched, **Then** it is an open difference the same day
4. **AC-053** **Given** an early-payment discount, **When** the line is shown, **Then** its worth and last date are shown
5. **AC-054** **Given** open invoices, **When** the day ends, **Then** amounts are shown by age and days to collect
6. **AC-055** **Given** cash without a matching invoice, **When** it arrives, **Then** it stays in suspense and is no income
7. **AC-056** **Given** a promise to pay by e-mail, **When** it is recorded, **Then** cash does not change
8. **AC-057** **Given** an overdue invoice, **When** a reminder is due, **Then** a draft with the full contact history waits for a person
9. **AC-058** **Given** a model's reading of loan terms, **When** no person has confirmed it against the text, **Then** it is not used
10. **AC-059** **Given** a chance of breach above 10%, above 25% or within one quarter, **When** it is computed for four quarters, **Then** the owner is told, a talk with the lender is prepared, or optional spending of that company is frozen
11. **AC-060** **Given** a lender statement, **When** it differs from the recomputed schedule, **Then** it is an open difference
12. **AC-061** **Given** balances in two foreign currencies, **When** the month closes, **Then** they are remeasured with the dated official rate and the difference is one entry for exchange gain or loss
13. **AC-062** **Given** an exchange of currency, **When** both bank lines arrive, **Then** rate, source and time are recorded
14. **AC-063** **Given** the month, **When** the report is made, **Then** the exposure in each currency is shown
15. **AC-064** **Given** a synthetic closing statement, **When** the schedule is made, **Then** sources, uses and funds flow agree to the cent and goodwill is what remains
16. **AC-065** **Given** the schedule without the accountant's recorded approval, **When** posting is asked, **Then** it is refused
17. **AC-066** **Given** an earn-out, seller note, holdback or rollover, **When** the deal closes, **Then** each is an obligation or an interest with its document
18. **AC-067** **Given** a closed period, **When** the package is made, **Then** it holds journal, trial balance, reconciliations, approvals, rule versions and chain heads
19. **AC-068** **Given** only the package, **When** a report is rebuilt, **Then** it equals the original to the cent
20. **AC-069** **Given** one changed line in the package, **When** it is checked, **Then** the change is found
21. **AC-070** **Given** the auditor, **When** live access is asked, **Then** it is refused
22. **AC-071** **Given** one synthetic case of each action in the table of 27.10 except *Trade with real money*, **When** it runs from start to match, **Then** its entries and the record it is matched with are as the table says, and a request to trade with real money is refused, because nothing is activated
23. **AC-072** **Given** an approval or a model output without a reconciled event, **When** posting is tried, **Then** nothing is posted
24. **AC-073** **Given** a tax rule that the adviser has not confirmed, **When** a decision uses it, **Then** the comparison stays before tax and says so
25. **AC-074** **Given** all stored contracts, **When** the quarter ends, **Then** each date or duty that is missing in the calendar is listed with its page
26. **AC-075** **Given** a planted contract with a missing duty, **When** the comparison runs, **Then** it is found
27. **AC-076** **Given** every guarantee and indemnity, **When** worst cases are computed, **Then** amount, holder, end and trigger are counted in them, and one without an amount blocks the result
28. **AC-077** **Given** a closed month, **When** the report is made, **Then** the yield of each place stands beside the benchmark, after fees and inflation
29. **AC-078** **Given** no benchmark, **When** the report is made, **Then** it says that none is set
30. **AC-079** **Given** money reserved for duties, **When** idle cash is shown, **Then** it stands apart and is never offered for yield

---

### User Story 10 - Bring its brains to life (Priority: P2)

Each brain answers from its own inputs, keeps its own memory, is judged from outside and fails as written.

**Why this priority**: a brain that is only a name on a list cannot be trusted or stopped.

**Independent Test**: made-up inputs, a planted case and a switched-off brain.

**Acceptance Scenarios**:

1. **AC-080** **Given** the contract of `BN-15` and made-up inputs of each kind ("Cash, forecasts, rates, limits"), **When** it is asked, **Then** it gives its outputs ("Ladders, currency and funding proposals"), each with sources, version and time, and each number with a range or chance, and a missing input is named
2. **AC-081** **Given** a wage payment that falls on a public holiday, **When** cash is planned, **Then** the money is ready on the working day before, and nothing is tied up past that day
3. **AC-082** **Given** the Treasury brain is switched off, **When** its answer is needed, **Then** its written fallback holds and is shown: "Cash stays where it is"
4. **AC-083** **Given** results that became known later, **When** a brain of this story is judged, **Then** its measure is computed outside the brain, and its weight follows with the reason
5. **AC-084** **Given** the contract of `BN-16` and made-up inputs of each kind ("Depth, volumes, lockups, settlement"), **When** it is asked, **Then** it gives its outputs ("Liquidity ladder, pre-positioning needs"), each with sources, version and time, and each number with a range or chance, and a missing input is named
6. **AC-085** **Given** four holdings, one of them locked for 90 days, **When** cash is needed in two days, **Then** the ladder says how much is ready in hours, days and months and at what cost, and the locked one counts as zero
7. **AC-086** **Given** the Liquidity brain is switched off, **When** its answer is needed, **Then** its written fallback holds and is shown: "Assume the worst 5% of history"

---

### User Story 11 - Prove this feature against the blueprint's own lists (Priority: P2)

Failures are survived, forms and records keep their rules, and worked examples come out the same.

**Why this priority**: a list that is never tried is only paper.

**Independent Test**: each entry of the lists once, with made-up data.

**Acceptance Scenarios**:

1. **AC-087** **Given** each failure `FM-001` to `FM-008` of §47.2 planted alone, **When** it starts, **Then** the signal named there reports it, the automatic response named there happens (or a person is told where it says none), and unrelated work goes on
2. **AC-088** **Given** a planted failure that no signal reports, **When** the drill ends, **Then** it counts as unprotected, its steward is named, and what it touches stays closed
3. **AC-089** **Given** each failure `FM-009` to `FM-016` of §47.2 planted alone, **When** it starts, **Then** the signal named there reports it, the automatic response named there happens (or a person is told where it says none), and unrelated work goes on
4. **AC-090** **Given** the interfaces `IF-26`, `IF-27`, `IF-28`, `IF-38`, `IF-62`, **When** a right, a wrong, an old and a repeated message arrive, **Then** each is handled as its row of Appendix B says: the right one is taken where the row allows it, and a closed interface has no address and answers nothing
5. **AC-091** **Given** the record kinds `DE-26`, `DE-27`, `DE-28`, `DE-29`, `DE-44`, `DE-45`, **When** one is written, changed, read without a right and reaches its end, **Then** its key, its changeability, its label and its keeping time are those of Appendix C, and no second store claims to be its source

### Edge Cases

- The ledger cannot be read: nothing is available and `H1` holds.
- A payment in transit is a timing break and clears by rule when the line arrives.
- A currency without an official rate for the day: the amount is shown in its own currency and not converted.
- A refund received twice: a duplicate break that the owner recovers.
- An entity that has been sold keeps its history and accepts no new entries.

## Requirements *(mandatory)*

### Functional Requirements

Entries

- **FR-001**: The system MUST accept only entries that balance in every currency and carry entity, date, source event and rule version. (`BR-01`; AC-001, AC-003)
- **FR-002**: Entries MUST never be changed or removed; corrections MUST be reversals. (`INV-03`; AC-002, AC-004)
- **FR-003**: Balances MUST be derived from entries and reproducible from the first one. (AC-006)
- **FR-004**: Each entity's entries MUST be linked so that a later alteration is detected. (AC-007)
- **FR-005**: A model MUST NOT post, confirm a match or state a balance. (`BR-08`, Constitution IV; AC-015)

Availability

- **FR-006**: Money MUST be separated into the six purpose buckets, with restricted, committed and available amounts for each. (`BR-02`; AC-008, AC-009)
- **FR-007**: A reservation MUST be one indivisible check and hold. (`BR-03`; AC-010)
- **FR-008**: Money not confirmed within three business days MUST NOT be available. (`INV-16`; AC-012, AC-016)
- **FR-009**: Moving money between buckets MUST be a proposal. (AC-011)

Comparison

- **FR-010**: Every account MUST be compared with an outside statement each business day, and each break classified and aged. (AC-013, AC-014, AC-016)
- **FR-011**: Statements MUST be accepted from a feed or from a person's upload of the bank's export. (AC-017)

Obligations

- **FR-012**: Every obligation MUST have a source document, due date, buffer and reserved amount, and MUST outrank discretionary spending. (`BR-18`; AC-018, AC-019)
- **FR-013**: The calendar MUST work in every halt state and MUST produce a weekly offline copy covering at least 30 days. (AC-020, AC-021)
- **FR-014**: A changed payee account MUST block payment until confirmed by another channel. (AC-022)

Entities and periods

- **FR-015**: Ownership MUST be answerable for any past date from dated documents, separately for economic and voting shares. (AC-023, AC-024)
- **FR-016**: A soft-closed month MUST accept only adjustments signed by a person. A month MUST close only with no unexplained difference and the owner's signature, and MUST then refuse entries. (AC-005, AC-025, AC-026)

Added after the coverage review

- **FR-017**: Cash MUST be projected every day, normal and stressed. (AC-027)
- **FR-018**: A faulty posting rule MUST be set aside without touching posted history. (AC-028)
- **FR-019**: Insurance MUST be compared with what is owned and promised. (AC-029)

Added after the coverage review

- **FR-020**: Every close MUST say how long the money lasts. (AC-030)
- **FR-021**: The choice of tax lots MUST be shown with its effect and left to the tax adviser. (§27.9; AC-031)

The global wallet

- **FR-022**: All money MUST be visible in one wallet, by place, currency, state and age. (§27.13; AC-032)
- **FR-023**: Every place MUST be supplied from the home account of its entity, and from nowhere else. (AC-033, AC-037, AC-040)
- **FR-024**: Supply MUST follow the floor, target, ceiling and largest loss of each place. (AC-034, AC-035, AC-038)
- **FR-025**: Money on its way MUST be counted and MUST NOT be spendable. (AC-036)
- **FR-026**: A difference, a halt or unreserved bills MUST stop supply. (`BR-18`; AC-039)
- **FR-027**: Supply MUST end as a list until the owner signs ranges. (`OD-WALLET`; AC-041)
- **FR-028**: Supply MUST plan backwards from the time of each need, by way, fee, latest hour and closed days. (§27.13; AC-042, AC-043)
- **FR-029**: Uncertain needs MUST be weighed by cost, and scarce money MUST follow a fixed order. (AC-044, AC-045)
- **FR-030**: Forecasts of need MUST be scored and improve the ranges inside signed limits. (AC-046)
- **FR-031**: The working rules of chapter 66 assigned to this feature MUST each be enforced and named in the answer. (§66; AC-047, AC-048, AC-049)
- **FR-032**: The parts of the blueprint listed in this story MUST exist and behave as its conditions say. (§27.4, 27.7, 27.8, 27.9, 27.10, 27.11, 30.2, 30.3, 50.3; AC-050 to AC-079)
- **FR-033**: Each brain of this story MUST have a contract, a memory of its own, an outside measure and a written way to fail. (§53.3, §57.2; AC-080 to AC-086)
- **FR-034**: The failures, forms, records and examples listed in this story MUST be tried one by one, and each difference reported. (Chapters 46, 47 and 63; Appendices B and C; AC-087 to AC-091)

### Key Entities

- **Place and range**: an account of one entity at a bank, broker or exchange, with floor, target, ceiling and largest loss.
- **Entry**: entity, date, lines with account, side, amount and currency, source event, rule version.
- **Account**: its meaning, type and active period for one entity.
- **Bucket and reservation**: purpose, held amounts, what they are for, when they lapse.
- **Statement line and break**: what the outside record says, class, age, resolution.
- **Obligation**: who owes what to whom, by when, with what consequence and document.
- **Legal entity and interest**: who holds what share and votes, from when to when.
- **Period**: open, soft-closed or closed.

### Terms and limits

Section numbers are those of the blueprint. "Proposed" marks a value of this specification that the owner may change.

- **Six kinds of difference**: who resolves each and by when is the table of §27.6. Three business days for timing, missing entry, missing line and amount; at once for duplicate and unknown.
- **Business day**: a day on which the bank that holds the account is open, in the country of the account.
- **Offline copy**: duties for the next 30 days, with payee, amount, date, account and how to pay; the balances last proven; and the people to call (proposed).
- **Refund, reversal, partial payment**: each is a new entry that names the entry it answers. Nothing is changed or netted.
- **A failed chain check**: the entity is frozen, the last state that checks is found, later entries are rebuilt from statements and receipts, and a person signs the reopening. The broken copy is kept.

## Success Criteria *(mandatory)*

### Measurable Outcomes

Targets come from the blueprint's design values. None has been measured.

- **SC-001**: No entry set ever fails to balance in a test with 1,000 parallel postings.
- **SC-002**: All planted statement errors are found, and none is hidden by a balancing entry.
- **SC-003**: Unknown and duplicate differences reach the owner the same day; no other difference is older than 3 business days without the owner seeing it.
- **SC-004**: A simulated seven-day outage misses no obligation.
- **SC-005**: 95% of postings and reservations finish within 0.05 seconds at 5 a second.
- **SC-006**: Ownership answers match hand computation in all twenty test structures.

## Assumptions

- Amounts are whole minor units with a currency. Rates come from official series.
- The first release uses synthetic statements. A real bank connection is read-only and is a separate approved step.
- Today's paper trading books keep their own ledger program. Enterprise books are added beside them, with the same engine rules.
- Whether an outside accounting product holds the statutory books of an owned company is that company's choice (§27.1).

## Dependencies

| Needs | From |
|---|---|
| Receipts of effects | `ALG-EFFECT` |
| Statement files and their checks | `ALG-EVIDENCE` |
| Approved adjustments, halt state | `ALG-AUTH` |
| Consumed by | `ALG-AUTH` (limits), `ALG-ALLOC`, `ALG-OPERATE`, `ALG-COMMAND`, `ALG-ASSURE` |

## Open owner decisions

- **OD-STORE**: which database holds the deployed books. Blocks deployment, not development.
- **OD-WALLET**: whether the wallet may fill and empty registered accounts by itself inside signed ranges. Until then it ends at a list. Affects FR-027.
- **OD-PARAMS**: the amount in each bucket and the liquidity floor are the owner's. Until set, nothing is available for new commitments.
