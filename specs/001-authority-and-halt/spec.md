# Feature Specification: Authority and Halt

**Feature Key**: `ALG-AUTH` (product outcome `PO-01`)

**Feature Branch**: none; the package lives in `specs/001-authority-and-halt`

**Created**: 2027-01-01

**Status**: Draft

**Input**: "A person decides what may happen, and can stop it." Governing source: `docs/blueprint-v4.md`, chapters 35 and 36, sections 3.4, 3.10 and 7.3, components `AU-01` to `AU-07` and `XP-04`.

## Purpose, actors and scope

Nothing leaves the enterprise because someone, or some model, said so. It leaves because a person or a rule that person approved allowed exactly that action, once, before a deadline. This feature owns that decision and the ability to stop.

| Actor | May | May not |
|---|---|---|
| Owner | Approve protected activities, set owner parameters, loosen limits after the delay, release any halt | Skip a delay, or approve through a message |
| Steward (one person may hold several roles) | Tighten limits, engage a halt, propose | Loosen a limit, or approve their own proposal |
| Independent person (adviser or successor) | Give the second approval a D4 decision needs, within their scope | Approve outside that scope |
| Successor, if the owner registered one | See state, receive obligations, move `H4` to `H2` | Release further |
| Software identity, including any agent or model | Create draft proposals, ask for a reservation | Approve, loosen, widen its own reach, or release `H2` or above |

**In scope**: proposals, classification, limits and reservations, budgets, approvals, warrants, envelopes, halt states, protected objectives.

**Out of scope**: carrying out the effect (`ALG-EFFECT`), ledger truth (`ALG-LEDGER`), running the control tests (`ALG-ASSURE`), the phone's general screens (`ALG-COMMAND`).

**Terms**: levels L1 to L5 say what kind of authority is needed. Classes D0 to D4 say how much scrutiny, from the amount at risk. A *warrant* permits one effect, once. An *envelope* permits routine effects of a stated kind up to a cap. An *owner parameter* is a value only the owner can supply.

## Clarifications

### Session 2027-01-01

Answers come from the governing source, not from the owner.

- Q: Who may release each halt state? → A: The owner may release any. A registered successor may only move `H4` to `H2`. Nobody else may release `H2` or above. (§39.8, §45 halt rules)
- Q: What may a successor do besides that? → A: See state, receive the obligation calendar, and act under the legal authority the owner's documents give; nothing more. With no successor set, the enterprise stays dormant. (§39.8)
- Q: What does a halt do to warrants already issued? → A: They are suspended, and resume only if still valid after a person releases the halt. Protective obligations already warranted and content-free notices continue. (§36.9)
- Q: Does a limit breached by events cause action? → A: It blocks new exposure of that kind, informs the owner and opens a remediation proposal. It never sells. (§35.4)
- Q: How does a drawdown limit act before it is reached? → A: At 50% the owner is informed, at 75% every new exposure needs the owner, at 100% `H1` holds until the owner resets it. (`RL-08`)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Refuse what is not plainly allowed (Priority: P1)

A component or a person proposes an action with exact parameters. The system says allow, deny or needs a person, and names the rule and the numbers behind the answer. Anything unknown, stale or unset is refused.

**Why this priority**: every other story relies on refusal being the default. On its own it already gives the owner a trustworthy answer to "may this happen?".

**Independent Test**: submit synthetic proposals against a synthetic verified state, without any effect or approval existing, and compare each answer with the known one.

**Acceptance Scenarios**:

1. **AC-001** **Given** a proposal whose type no rule covers, **When** it is submitted, **Then** the answer is *needs a person*, the missing rule is named, and nothing is reserved.
2. **AC-002** **Given** a proposal that needs an owner parameter that is not set, **When** it is submitted, **Then** it is denied and the parameter is named; no default is used.
3. **AC-003** **Given** a proposal without a do-nothing alternative, **When** it is submitted, **Then** it is rejected as incomplete.
4. **AC-004** **Given** a limit input older than its freshness bound, **When** any proposal depending on it is checked, **Then** that limit is reported as breached and the stale input is named.
5. **AC-005** **Given** each of the limits `RL-01` to `RL-24`, **When** a passing, a breaching and a missing-input case is run, **Then** the three answers are pass, breach and breach.
6. **AC-006** **Given** $700,000 of exposure to an industry capped at $1,240,000, **When** two proposals of $400,000 arrive at the same time, **Then** exactly one is accepted and the other is refused naming `RL-05`.
7. **AC-007** **Given** a proposal carrying its own risk figure, **When** it is checked, **Then** that figure is ignored and the recorded state is used.
8. **AC-039** **Given** a limit breached by a price or a monthly close, **When** it is re-evaluated, **Then** new exposure of that kind is blocked, the owner is informed, a remediation proposal is opened and nothing is sold.
9. **AC-040** **Given** a drawdown at 50%, 75% and 100% of its limit, **When** a new exposure is proposed, **Then** the owner is informed, needed, and `H1` holds, in that order.
10. **AC-008** **Given** several proposals within 30 days that share a purpose, counterparty or record, **When** their total reaches a higher class, **Then** each is treated at the class of the total.
11. **AC-047** **Given** two active rules that contradict each other, **When** the rule set is loaded, **Then** it is refused and both rules are named.
12. **AC-049** **Given** a rule, envelope, parameter or approval that names a live financial effect, **When** it is submitted or loaded, **Then** it is refused and recorded.

---

### User Story 2 - Stop everything, and stay stopped (Priority: P1)

An authorized person presses stop, or a defined condition trips. The chosen halt state takes hold within seconds and holds until a person releases it.

**Why this priority**: a system that cannot be stopped must not be started. This story is useful even when nothing else is running.

**Independent Test**: drive the halt state through every allowed and forbidden transition with synthetic components that acknowledge, and with the message channel removed.

**Acceptance Scenarios**:

1. **AC-009** **Given** any state, **When** an authorized person engages `H2`, **Then** effects stop within 5 seconds and every component acknowledges within 60 seconds.
2. **AC-010** **Given** the message channel is unavailable, **When** a halt is engaged, **Then** the effect side still sees it within 5 seconds by a direct check.
3. **AC-011** **Given** state `H2`, `H3` or `H4`, **When** a software identity asks for release, **Then** it is refused and the attempt is recorded.
4. **AC-012** **Given** `H1` entered for a purely technical cause, **When** the cause clears and the control passes its re-test, **Then** the state returns to `H0` without a person; if the cause was not technical, it does not.
5. **AC-013** **Given** a component that cannot read the halt state, **When** it is about to act outward, **Then** it behaves as in `H2`.
6. **AC-014** **Given** `H2` or above, **When** an effect is requested, **Then** only pre-warranted protective obligations and content-free notices proceed.
7. **AC-038** **Given** `H4`, and 72 hours after a successor asked to take over, on day 30 or later, without an answer from the owner, **When** the registered successor releases it, **Then** the state becomes `H2` and no lower; a release to `H1` or `H0` is refused.
8. **AC-015** **Given** each automatic trigger in the blueprint's section 35.7, **When** it is raised, **Then** the state it names is entered and a lower state never replaces a higher one.
9. **AC-041** **Given** an owner who has acknowledged nothing for 3, 7 and 30 days, **When** each day is reached, **Then** `H1`, `H2` and `H4` are entered in turn, and a registered successor is told from day 7.
10. **AC-042** **Given** a halt, **When** a program has not confirmed within 60 seconds, **Then** its credentials are withdrawn and the highest severity is raised.
11. **AC-050** **Given** a program that does not state which of its activities each halt level stops, **When** it starts, **Then** it refuses to start and names the missing statement.

---

### User Story 3 - Approve exactly this, once (Priority: P1)

A person reads a proposal rendered from its records and approves it with a fresh assertion bound to its exact content. The approval becomes one warrant that works once, before it expires, for that action only.

**Why this priority**: it is the only way an effect becomes possible, and the place where a mistake costs most.

**Independent Test**: approve a synthetic proposal, then try forged, altered, replayed, expired, revoked and doubly consumed warrants against a stand-in verifier.

**Acceptance Scenarios**:

1. **AC-016** **Given** an approved proposal, **When** one character of it changes, **Then** the approval no longer matches and no warrant is issued.
2. **AC-017** **Given** a valid warrant, **When** two requests consume it at the same time, **Then** exactly one succeeds.
3. **AC-018** **Given** a forged, altered, replayed, expired or revoked warrant, **When** it is presented, **Then** it is refused and the reason is recorded.
4. **AC-019** **Given** a D2, D3 or D4 protected decision, **When** it is approved, **Then** no warrant is issued before 1, 24 or 72 hours.
5. **AC-020** **Given** a D4 decision approved by the owner alone, **When** the delay has passed, **Then** no warrant is issued until an independent person within scope has also approved.
6. **AC-021** **Given** a D3 or D4 proposal, **When** the owner has not opened the recorded challenge, **Then** approval is not available.
7. **AC-022** **Given** an approval expressed by chat, e-mail, text message or notification reply, **When** it is received, **Then** it may start a proposal and never approves one.
8. **AC-023** **Given** a person who created a proposal under a role that is separate from approval, **When** they try to approve it as an independent reviewer, **Then** it is refused.
9. **AC-024** **Given** a restore of the warrant records from a backup, **When** service resumes, **Then** every unconsumed warrant is void.
10. **AC-025** **Given** the approval screen, **When** it shows a proposal, **Then** the exact parameters, payee, do-nothing comparison, worst case, limits with headroom, unknowns and challenge all come from records, nothing is preselected and bulk approval is impossible.
11. **AC-043** **Given** a change to the warrant, halt or reservation rules, **When** the change is offered, **Then** a small model of those rules is checked in every order of events first, and the change waits until the five stated properties hold.
12. **AC-045** **Given** the approvals of a week, **When** the week ends, **Then** the owner confirms a digest of them, and the outside reviewer samples them each quarter.
13. **AC-046** **Given** a registered successor who asks to take over, **When** 30 days without the owner have not passed, or 72 hours since the request have not passed, or the owner answers, **Then** the request stays closed.

---

### User Story 4 - Spend only inside numbers set beforehand (Priority: P2)

Routine work runs inside envelopes and budgets the owner approved. Spend, compute and agent effort are reserved before use. Runaway work stops inside its own reservation.

**Why this priority**: without it the owner either approves every small item or loses control of the total. Stories 1 to 3 work without it, one decision at a time.

**Independent Test**: run a synthetic workload that reserves, settles, expires and overruns against a hierarchy of budgets.

**Acceptance Scenarios**:

1. **AC-026** **Given** an approved envelope, **When** an effect fits its payee class, per-item cap, total, type and expiry, **Then** a warrant is issued automatically that names the envelope and what remains.
2. **AC-027** **Given** an envelope, **When** a transfer, agreement, guarantee, solicitation, account, permission or shutdown control is requested under it, **Then** it is refused, because those need their own approval.
3. **AC-028** **Given** an envelope, **When** anyone tries to widen it, **Then** a new approval is required; narrowing takes effect at once and revokes unconsumed warrants outside the new bounds.
4. **AC-029** **Given** a budget, **When** concurrent requests together exceed it, **Then** the accepted ones never total more than the budget.
5. **AC-030** **Given** work in a loop, **When** it reaches its reservation, **Then** it is stopped there and no other budget is drawn on.
6. **AC-031** **Given** the budget record is unavailable, **When** a reservation is requested, **Then** it is refused.
7. **AC-044** **Given** a notice, the return of a version, or a change that needs no person, **When** permission is asked for, **Then** it comes only from a standing authorization that fixes the recipients or targets, the content and the rate, and that the owner gave.
8. **AC-048** **Given** a limit that needs a balance, **When** the ledger's figure is missing, old or unconfirmed, **Then** the answer is no, and the missing figure is named.

---

### User Story 5 - Change the rules slowly and openly (Priority: P2)

The owner sets parameters, and changes limits and protected objectives, through a procedure that cannot be rushed. Tightening is immediate.

**Why this priority**: limits that can be loosened in a hurry do not protect. It can follow the first release because initial values can be entered by the same path once.

**Independent Test**: attempt tightening, loosening and a protected-objective amendment with a controllable clock.

**Acceptance Scenarios**:

1. **AC-032** **Given** any limit, **When** a steward tightens it, **Then** it applies at once with a recorded reason.
2. **AC-033** **Given** any limit, **When** the owner loosens it, **Then** it applies only after 24 hours and a second confirmation; before that the old value governs.
3. **AC-034** **Given** a software identity, **When** it proposes to loosen a limit that bounds it, **Then** nothing changes without a person.
4. **AC-035** **Given** a protected-objective amendment, **When** any of the seven steps is missing or the seven-day wait has not passed, **Then** it does not take effect.
5. **AC-036** **Given** the live and the archived copy of the protected objectives, **When** they differ by one character, **Then** `H2` is entered.
6. **AC-037** **Given** the owner's capital is set or changes by more than a quarter, **When** the approval console is next opened, **Then** each class band is shown as a share of capital and must be confirmed before any D2 or higher activity.

---

### User Story 6 - Keep the working rules of earlier designs (Priority: P2)

Small rules that older designs had worked out are built here and tested one by one.

**Why this priority**: each prevents a loss that somebody already thought of.

**Independent Test**: one made-up case for each rule.

**Acceptance Scenarios**:

1. **AC-051** **Given** the rules `RR-R01`, `RR-R02`, `RR-R12`, `RR-R29`, `RR-A31`, `RR-R47`, `RR-W38`, `RR-R56`, `RR-A35` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
2. **AC-052** **Given** a number in one of these rules, **When** it changes, **Then** the change has a date and its evidence, a looser one waits for the owner, and of two differing rules the stricter one holds

---

### User Story 7 - Close what a full reading found missing (Priority: P2)

Parts of the blueprint that no story above covers.

**Why this priority**: the blueprint asks for it and no task built it.

**Independent Test**: the made-up case named in each condition.

**Acceptance Scenarios**:

1. **AC-053** **Given** the role of one part, **When** it writes to another part's tables, **Then** the database refuses
2. **AC-054** **Given** any program role, **When** it tries to change or delete a ledger entry or a consumed warrant, **Then** the database refuses
3. **AC-055** **Given** the list of roles, **When** only the ledger role may insert journal lines and only the warrant role may consume a warrant, **Then** the check passes, and a planted extra right makes it fail
4. **AC-056** **Given** each provider that can cause an effect, **When** the list is made, **Then** it says where to freeze it, who may, and what to check after
5. **AC-057** **Given** a new provider without such an entry, **When** it is registered, **Then** it stays closed
6. **AC-058** **Given** the platform switched off, **When** the list is followed on stand-ins, **Then** every effect stops and the time is recorded
7. **AC-059** **Given** a made-up proposal for each forbidden activity of section 7.10, **When** it is judged, **Then** it is refused with the rule named, however large its gain
8. **AC-060** **Given** a trade idea on a company whose private papers we hold, **When** it is proposed on paper, **Then** it is refused as inside information
9. **AC-061** **Given** a product plan built on compulsion or on a hidden term, **When** it is proposed, **Then** it is refused
10. **AC-062** **Given** an activity without the license it needs, **When** it is proposed, **Then** it is refused
11. **AC-063** **Given** four equal holdings at correlation 0.5 and ten at 0.3, **When** the number is computed, **Then** it is 1.6 and 2.7
12. **AC-064** **Given** exposures 0.5, 0.3 and 0.2 at 0.6, **When** computed, **Then** it is 1.33
13. **AC-065** **Given** two holdings that share industry, region, customer, lender or key person, **When** correlation is missing, **Then** a stressed value from the shared driver is used
14. **AC-066** **Given** the 210-customer example, **When** concentration is shown, **Then** it is about 16 effective customers
15. **AC-067** **Given** the ten scenarios of 35.6, **When** they run, **Then** every holding and company is hit at once and the first thing that breaks is named with its date
16. **AC-068** **Given** a scenario set past its quarterly review, **When** a limit uses it, **Then** RL-13 and RL-14 count as breached
17. **AC-069** **Given** the whole state, **When** the reverse search runs each quarter, **Then** the smallest mix of shocks that breaks the liquidity floor is reported
18. **AC-070** **Given** a proposal to loosen a limit, **When** the owner sees it, **Then** past decisions and losses under the new value are shown
19. **AC-071** **Given** no such simulation, **When** the change is confirmed, **Then** it is refused
20. **AC-072** **Given** a new limit, **When** it is added, **Then** a passing, a failing and a missing-data test must exist; a limit that can never be reached is refused
21. **AC-073** **Given** a planted conflict by name, owner or related company, **When** the proposal is prepared, **Then** it is stopped before the approval screen and the conflict is named
22. **AC-074** **Given** declared conflicts that are not set, **When** a proposal with a counterparty arrives, **Then** it is denied and the parameter is named
23. **AC-075** **Given** a changed list of conflicts, **When** it is saved, **Then** waiting proposals are checked again
24. **AC-076** **Given** one proposal for each activity in the table of 36.4, **When** its extra condition is missing, **Then** it is refused and the condition is named
25. **AC-077** **Given** a guarantee of any size, **When** it is classed, **Then** it is D4
26. **AC-078** **Given** a financing application, **When** it is approved, **Then** only a person can submit it
27. **AC-079** **Given** production execution, **When** it is asked, **Then** it is refused, because none is active
28. **AC-080** **Given** an absence declared beforehand, **When** its days pass, **Then** the waiting times are longer only inside the declared dates and the normal 3, 7 and 30 days apply after
29. **AC-081** **Given** H4, **When** a month passes on a test clock, **Then** the duty calendar is still exported, ledger and copies are kept, and the cost is compared with the blueprint's dormant budget
30. **AC-082** **Given** no successor and an operating bucket that would run out while dormant, **When** each month passes before that, **Then** the channels the owner registered are told
31. **AC-083** **Given** a successor in charge, **When** they try to change objectives, raise a limit or open exposure, **Then** it is refused; they can see the state, receive the duty calendar and release H4 to H2
32. **AC-084** **Given** the 30-day mark and a successor, **When** the successor signs in with their own registered key, **Then** 72 hours pass before the access opens, the owner is told on every channel, and an owner who returns can cancel it

---

### User Story 8 - Bring its brains to life (Priority: P2)

Each brain answers from its own inputs, keeps its own memory, is judged from outside and fails as written.

**Why this priority**: a brain that is only a name on a list cannot be trusted or stopped.

**Independent Test**: made-up inputs, a planted case and a switched-off brain.

**Acceptance Scenarios**:

1. **AC-085** **Given** the contract of `BN-18` and made-up inputs of each kind ("Exposures from the records, not from strategies"), **When** it is asked, **Then** it gives its outputs ("Limits proposals, stress losses, vetoes"), each with sources, version and time, and each number with a range or chance, and a missing input is named
2. **AC-086** **Given** a strategy that reports less risk than the books show, **When** its request is checked, **Then** the figure from the books counts, the request is refused, and the difference is reported
3. **AC-087** **Given** the Risk brain is switched off, **When** its answer is needed, **Then** its written fallback holds and is shown: "Limits stay at their tightest known values"
4. **AC-088** **Given** results that became known later, **When** a brain of this story is judged, **Then** its measure is computed outside the brain, and its weight follows with the reason

---

### User Story 9 - Prove this feature against the blueprint's own lists (Priority: P2)

Failures are survived, forms and records keep their rules, and worked examples come out the same.

**Why this priority**: a list that is never tried is only paper.

**Independent Test**: each entry of the lists once, with made-up data.

**Acceptance Scenarios**:

1. **AC-089** **Given** the interfaces `IF-03`, `IF-39`, `IF-40`, `IF-41`, `IF-42`, `IF-43`, `IF-44`, **When** a right, a wrong, an old and a repeated message arrive, **Then** each is handled as its row of Appendix B says: the right one is taken where the row allows it, and a closed interface has no address and answers nothing
2. **AC-090** **Given** the record kinds `DE-46`, `DE-48`, `DE-49`, `DE-50`, `DE-51`, `DE-52`, `DE-53`, `DE-54`, `DE-101`, `DE-105`, **When** one is written, changed, read without a right and reaches its end, **Then** its key, its changeability, its label and its keeping time are those of Appendix C, and no second store claims to be its source
3. **AC-091** **Given** the figures of `WE-11`, `WE-29`, `WE-31`, **When** the finished parts work through them, **Then** each amount, order of steps and refusal equals the blueprint to the last digit shown, and a difference is reported as a fault in the program or in the example

### Edge Cases

- Conflicting rules, an amount that cannot be computed or a payee that cannot be verified: *needs a person*, and nothing happens meanwhile.
- A proposal that fits two levels or classes takes the higher.
- A limit breached by the world, not by a decision, never triggers selling. It blocks new exposure of that kind, informs the owner and opens a remediation proposal.
- The limits record is unavailable: the tightest values seen in the last 30 days apply.
- The approval console is down: nothing at L4 or L5 is approved. There is no fallback channel.
- The signing key is unavailable: no warrants; obligations that fall due go to the owner for manual handling.
- An approver is suspended: their unconsumed approvals are void.
- An approved payment is carried out by a person at the bank: the warrant is a record to follow, and reconciliation compares the two.
- A network interruption during approval: the person sees whether the approval was recorded; repeating the same approval creates no second one.

## Requirements *(mandatory)*

### Functional Requirements

Refusal and limits

- **FR-001**: The system MUST accept an action only as a typed proposal with exact parameters, a purpose linked to a record, an amount at risk and a do-nothing comparison. (`INV-02`, `INV-09`; AC-003, AC-022)
- **FR-002**: The system MUST assign the level from the proposal's type and the class from its amount at risk and reversibility, and MUST ignore any level or class the proposer states. (AC-007, AC-008)
- **FR-003**: The system MUST answer allow, deny or needs a person, citing the rule and its version, and MUST deny when no rule allows. For a type that no rule knows, the answer is *needs a person*, and nothing happens. (`INV-16`; AC-001)
- **FR-004**: The system MUST deny an action that depends on an unset owner parameter and MUST NOT infer, estimate or default one. (§7.3; AC-002)
- **FR-005**: The system MUST evaluate every applicable limit `RL-01` to `RL-24` on the state that would exist after the proposal and all pending reservations, using recorded data only. (AC-004, AC-005, AC-007)
- **FR-006**: Checking limits and reserving their headroom MUST be one indivisible step. (AC-006)
- **FR-007**: The system MUST re-evaluate limits on every relevant change and at least hourly, and MUST NOT start a sale because of a breach. (AC-039, AC-040)

Halt

- **FR-008**: The system MUST hold exactly one ordered halt state, `H0` to `H4`, with the meanings in the blueprint's section 3.10. (AC-009, AC-014, AC-015)
- **FR-009**: Any authorized person and every defined trigger MUST be able to engage a halt; only a person MUST be able to release `H2` or above, and `H3` only after the integrity review. A registered successor MAY move `H4` to `H2` only. (`INV-08`; AC-009, AC-011, AC-012, AC-038)
- **FR-010**: The effect side MUST learn of a halt by a path that does not depend on the message channel, and MUST act as in `H2` when it cannot read the state. (AC-010, AC-013)

Approval and warrants

- **FR-011**: An approval MUST bind the exact parameters, approver, scope, maximum amount, currency, expiry, purpose, conditions, policy decision and reservation. (`BR-05`; AC-016)
- **FR-012**: Approval MUST happen only on the approval console with a fresh assertion from a registered device. (AC-022, AC-025)
- **FR-013**: The system MUST enforce the delay, second confirmation, challenge and second person required by the class. (§36.3, §36.6; AC-019, AC-020, AC-021)
- **FR-014**: No identity MUST be able to approve where independence is required and it created the proposal; no model MUST be able to approve anything. (AC-022, AC-023)
- **FR-015**: A warrant MUST permit one effect, once, before an absolute expiry, and MUST be verifiable without trusting whoever presents it. (`INV-01`; AC-016 to AC-018)
- **FR-016**: The system MUST void unconsumed warrants after a restore, a suspension of the approver, a change of parameters or a narrowing of their envelope, and suspend them in `H2` or above. (§36.9; AC-024, AC-028)

Envelopes and budgets

- **FR-017**: The owner MUST be able to approve an envelope with purpose, payee classes, per-item cap, total cap, effect types and an expiry of at most twelve months, only for the activities the blueprint lists. (§36.5; AC-026, AC-027, AC-028)
- **FR-018**: Spend, compute, agent effort and attention MUST be reserved before use against finite budgets set outside the component that uses them. (`INV-07`, `INV-15`; AC-029, AC-030, AC-031)

Rules

- **FR-019**: Every limit, parameter and policy MUST be versioned with its author, reason, effective time and expiry. (AC-032, AC-033)
- **FR-020**: Tightening MUST be immediate; loosening MUST wait 24 hours and need a second confirmation by the owner. (AC-032 to AC-034)
- **FR-021**: Protected objectives MUST change only through the seven steps of §36.8 and MUST be compared daily with an archived copy. (AC-035, AC-036)
- **FR-022**: The owner MUST confirm the class bands against their capital before any D2 or higher activity. (AC-037)

Evidence and boundary

- **FR-023**: Every proposal, decision, limit result, approval, warrant change and halt transition MUST leave a record that reproduces the decision, including refusals. (Constitution V; every AC)
- **FR-024**: The system MUST NOT offer any rule, envelope, parameter or approval that permits live financial execution. (AC-049; Constitution I, the rule in force. The blueprint's `INV-17` designs an activation with five keys; it waits for `OD-LIVE` and is specified in `ALG-EXECUTE`)

Added after the coverage review

- **FR-025**: The owner's silence MUST stop the enterprise in steps, without anyone deciding it. (AC-041)
- **FR-026**: A program that does not confirm a halt MUST lose its access. (AC-042)

Added after the coverage review

- **FR-027**: Rules that run at the same time MUST be checked as a model before they change. (AC-043)
- **FR-028**: Routine notices and repairs MUST rest on a standing authorization, never on an envelope. (AC-044)
- **FR-029**: Approvals MUST be looked at again, by the owner and by someone else. (AC-045)
- **FR-030**: A successor MUST wait 72 hours, and the owner can stop it. (AC-046)
- **FR-031**: Contradicting rules MUST be found before they are used. (AC-047)
- **FR-032**: Limits MUST use the ledger's confirmed balances and nothing else. (AC-048)
- **FR-033**: Any reader MAY ask what the answer would be, with nothing reserved. The risk steward, and the belief service after a retraction, MAY revoke a warrant and do nothing else to it. A program that does not state what each halt level stops MUST NOT start. (AC-018, AC-050)
- **FR-034**: The working rules of chapter 66 assigned to this feature MUST each be enforced and named in the answer. (§66; AC-051, AC-052)
- **FR-035**: The parts of the blueprint listed in this story MUST exist and behave as its conditions say. (§4.8, 4.11, 5.4, 7.10, 19.4, 28.6, 35.4, 35.5, 35.6, 35.8, 36.4, 36.6, 39.8, 40.4; AC-053 to AC-084)
- **FR-036**: Each brain of this story MUST have a contract, a memory of its own, an outside measure and a written way to fail. (§53.3, §57.2; AC-085 to AC-088)
- **FR-037**: The failures, forms, records and examples listed in this story MUST be tried one by one, and each difference reported. (Chapters 46, 47 and 63; Appendices B and C; AC-089 to AC-091)

### Key Entities

- **Proposal**: the exact action requested, its purpose, amount at risk, reversibility, alternatives and digest. States: draft, submitted, denied, needs a person, approved, warranted, consumed, expired.
- **Policy decision** and **risk decision**: the answer, rule versions, inputs and their ages.
- **Limit** and **owner parameter**: value or *unset*, version, author, effective time, expiry.
- **Reservation**: headroom or budget held for a proposal until settled, released or expired.
- **Approval**: who, when, with what assertion, for which digest.
- **Warrant**: one permitted effect and its single-use identity. States: issued, suspended, consumed, expired, revoked, void.
- **Envelope**: a standing approval for routine effects, with what remains.
- **Halt state**: the current state, cause, who or what engaged it, acknowledgments, release.
- **Protected objective set**: mission, invariants, prohibitions, parameters, signed as one.

### Terms and limits

Section numbers are those of the blueprint. "Proposed" marks a value of this specification that the owner may change.

- **Levels and classes**: the tables of §36.2 and §36.3. The type of a proposal sets its level; amount and reversibility set its class. Between two, the higher one counts.
- **Envelope, approval or neither**: §36.5 lists what an envelope may cover and what it never may. Anything else at level L5 needs its own approval. Level L1 needs a registered purpose and a budget. L2 needs an envelope the owner approved. L3 needs an entry in the standard-change catalog. L4 needs an independent evaluation and a person's review (§36.2).
- **Record of a refusal**: the digest of the proposal, the rule or missing rule, its version, the time and the proposer. Same record as an approval, without the assertion.
- **First values**: until the owner enters a parameter for the first time, everything that needs it is refused. The first entry is a loosening: 24 hours and a second confirmation.
- **Who may stop**: any person signed in on a registered device (§41.5). Who may release: the owner, the successor as in AC-038, or nobody but time and a repeated test for a technical cause.
- **Technical cause**: a source or service that did not answer or was stale. Any cause that involves a difference in money, an identity, a permit or a changed rule is not technical (proposed).
- **Fresh**: an assertion is at most 120 seconds old, as today. An input to a limit is fresh within the time in the table of §35.5.
- **In force or proposed**: the repository rules are in force. The blueprint's bands, delays and limits apply from the first day as design values. The owner may tighten them at once; until the bands are confirmed, nothing of class D2 or above is authorized.

## Success Criteria *(mandatory)*

### Measurable Outcomes

Targets come from the blueprint's design values. None has been measured.

- **SC-001**: In a suite of at least 1,000 generated proposal sequences, no accepted set exceeds any limit.
- **SC-002**: 100% of forged, altered, replayed, expired, revoked and doubly consumed warrants are refused.
- **SC-003**: A halt stops outward effects within 5 seconds and is acknowledged everywhere within 60 seconds in every drill, including with the message channel down.
- **SC-004**: 95% of policy answers arrive within 0.1 seconds at 20 a second, and 95% of warrants within 1 second of final approval.
- **SC-005**: Every one of the 24 limits has been shown to refuse in the last quarter.
- **SC-006**: A person can state the amount, payee, worst case and expiry of a proposal from the approval screen alone; seeded bad proposals are refused at or above the target the owner sets (target not yet set).
- **SC-007**: Every decision in a sample can be reproduced from its record alone.

## Assumptions

- One person may hold every steward role. Independence then comes from delays, a challenge from another vendor's model and outside reviewers, as §36.6 defines. A second device proves intention only.
- The class bands, delays, design limits and expiry defaults are the blueprint's proposals. The owner may tighten them at once.
- Cash, balances and positions come from `ALG-LEDGER`; until it exists, `RL-01` fails and new exposure is denied. That is the intended behavior.
- The 14 owner parameter families are unset today. This feature is complete when it refuses correctly without them.
- This feature relies on blueprint invariants the constitution lists as unratified proposals (`INV-01`, `02`, `07`, `08`, `16`).

## Dependencies

| Needs | From |
|---|---|
| Verified balances, positions, obligations | `ALG-LEDGER` |
| Identity of people and software, signing key, private network | `ALG-PLATFORM` |
| Independent recomputation, control tests, archive | `ALG-ASSURE` |
| Consumed by | `ALG-EFFECT`, `ALG-ALLOC`, `ALG-ACQUIRE`, `ALG-EVOLVE`, `ALG-COMMAND` |

## Open owner decisions

- **OD-LIVE**: whether live financial execution is ever wanted. The blueprint authorizes none and lists what it would take (§26.6, §36.8). Nothing here depends on the answer.
- **OD-PARAMS**: the owner parameter values (§7.3). Affects what can be allowed, not this feature's behavior.
