# Feature Specification: Effect Gateway

**Feature Key**: `ALG-EFFECT` (product outcome `PO-02`)

**Feature Branch**: none; the package lives in `specs/002-effect-gateway`

**Created**: 2027-01-01

**Status**: Draft

**Input**: "Exactly what was authorized happens, once, with a receipt." Governing source: `docs/blueprint-v4.md`, section 45.6 (gateway checks), section 45.8 (sealed execution contract), components `EF-01` to `EF-06`.

## Purpose, actors and scope

Every change the enterprise makes outside itself goes through one place. That place does only what a warrant says, does it once, and keeps the answer. When it does not know whether something happened, it says so and finds out. It never tries again to be safe.

| Actor | May | May not |
|---|---|---|
| Requesting component | Present a warrant and ask for its effect | Hold an outside credential, or call a provider directly |
| Owner | Carry out approved payments at the bank, resolve an unknown outcome with evidence | Ask the gateway for anything a warrant does not name |
| Platform steward | Approve deployments and roll them back | Deploy an image without proof of its origin |
| Model or agent | Draft a proposal | Reach the gateway without a warrant |

**In scope**: checking a warrant at the point of effect, sending approved messages, starting and cancelling subscriptions, deployment of software, records of what a person did by hand, receipts and their reconciliation, proof that live execution is absent until the owner activates it.

**Out of scope**: deciding what is allowed (`ALG-AUTH`), matching money to the bank (`ALG-LEDGER`), paper trading (`ALG-INVEST`), composing messages.

**Terms**: an *effect* is any change outside the enterprise's own records. A *receipt* records what was asked, what the provider answered and the final state. An outcome is *unknown* when a request may or may not have been carried out.

## Clarifications

### Session 2027-01-01

Answers come from the governing source, not from the owner.

- Q: What does the gateway do when it cannot read the halt state? → A: It behaves as in `H2` and performs nothing that creates exposure (§8.5, INV-16). Edge Cases and AC-005.
- Q: When may a request be made again after a lost answer? → A: Only after the reconciler has established that it did not happen, and with a warrant that is still valid (§45.6, `EF-06`). FR-004, AC-008.
- Q: How is a payment made by a person treated? → A: The approved payment list is the warrant, the bank line is the receipt. The ledger matches the line (`ALG-LEDGER`), and the reconciler joins that match to the warrant (walkthrough `WE-23`). FR-011.
- Q: May today's refusal of outreach be lifted by this feature? → A: No. It stands in ADR 0114 until the owner changes it. OD-OUTREACH.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Do only what the warrant says, once (Priority: P1)

A component hands over a warrant. The gateway checks it in a fixed order, records its intention, acts once and records the answer.

**Why this priority**: it turns permission into action. An error here is an unauthorized act.

**Independent Test**: use a stand-in provider that counts calls, and stop the gateway at every step between receiving a warrant and recording the receipt.

**Acceptance Scenarios**:

1. **AC-001** **Given** a valid warrant and its exact parameters, **When** the effect is requested, **Then** it happens once and a receipt names the warrant, the request and the provider's answer
2. **AC-002** **Given** no warrant, or one that is forged, altered, expired, revoked, suspended or already consumed, **When** an effect is requested, **Then** nothing is called and the refusal names the failed check
3. **AC-003** **Given** parameters that differ from the warrant by one character, **When** the effect is requested, **Then** it is refused, even when the change looks harmless
4. **AC-004** **Given** the gateway is stopped at any step, **When** it starts again, **Then** there is never a second effect, and never an effect without a record
5. **AC-005** **Given** a halt is engaged after the first check and before the warrant is consumed, **When** the gateway continues, **Then** the effect does not happen
6. **AC-006** **Given** the same request is repeated, **When** it arrives again, **Then** the first receipt is returned and the provider is not called again

---

### User Story 2 - Find out what really happened (Priority: P1)

Some answers never arrive. The reconciler asks the provider, using the request's own identifier, and settles the matter.

**Why this priority**: an unknown outcome that is guessed becomes a duplicate payment or a missed one.

**Independent Test**: give the stand-in provider late, lost, duplicated and contradictory answers.

**Acceptance Scenarios**:

1. **AC-007** **Given** a request whose answer was lost, **When** the provider confirms it was done, **Then** the receipt becomes done and nothing is repeated
2. **AC-008** **Given** a request whose answer was lost, **When** the provider has no record of it, **Then** the receipt becomes not done, and a new attempt needs a valid warrant
3. **AC-009** **Given** an outcome that stays unknown, **When** anything depends on it, **Then** that work is blocked and the owner sees it as unknown, not as done or failed
4. **AC-010** **Given** an effect with no warrant, or a warrant with no outcome after 24 hours, **When** the reconciler runs, **Then** an alert is raised every time

---

### User Story 3 - Send only what was approved (Priority: P2)

An approved message goes to the approved people, unchanged. A notice to the owner goes out under a standing authorization and carries nothing sensitive.

**Why this priority**: messages are the first useful effect and the easiest to get wrong in public.

**Independent Test**: use a stand-in mailbox and compare what arrived with what was approved.

**Acceptance Scenarios**:

1. **AC-011** **Given** an approved message, **When** it is sent, **Then** the delivered body has the approved digest and the recipients are exactly the approved ones
2. **AC-012** **Given** a request to add a recipient, change a word or send to many, **When** it is presented, **Then** it is refused
3. **AC-013** **Given** an outside person who was contacted before, or who asked not to be, **When** a message to them is requested, **Then** the contact history is part of the check and a request not to be contacted is final
4. **AC-014** **Given** a notice to the owner's device, **When** it is sent, **Then** it contains an identifier and a class of event, and no amount, name or content

---

### User Story 4 - Change what is running, and change it back (Priority: P2)

A proven version is put in service in steps, and returns to the previous one when a signal fails.

**Why this priority**: deployment is the effect with the most frequent use and a clear way back.

**Independent Test**: deploy two synthetic versions, make the second one unhealthy and watch.

**Acceptance Scenarios**:

1. **AC-015** **Given** a version without proof of its origin and of its evaluation, **When** deployment is requested, **Then** it is refused
2. **AC-016** **Given** a version in partial service whose stop signal fires, **When** the signal is read, **Then** the previous version serves everything within 5 minutes
3. **AC-017** **Given** a change to the gateway's own deployment, **When** it is requested, **Then** a second approval is required

---

### User Story 5 - Buy and cancel services inside a cap (Priority: P3)

Where a person has already opened an account, the gateway can start, change or cancel a service.

**Why this priority**: it saves effort only after the first paid service exists, and the owner can do it by hand.

**Independent Test**: use a stand-in provider that charges a different amount from the one asked.

**Acceptance Scenarios**:

1. **AC-018** **Given** a warrant for an amount, **When** the provider charges, **Then** the charged amount equals the warranted one, or the difference is raised as a break
2. **AC-019** **Given** a request that would accept a contract, enter a payment method or open an account, **When** it is presented, **Then** it is refused, because a person does those

---

### User Story 6 - Prove that live execution is not there (Priority: P1)

The place where live trading would connect is marked, empty and tested every day.

**Why this priority**: the paper-only boundary is only as good as the last time it was tested.

**Independent Test**: run the probes against an environment that has none of the five things, then against one where each is planted.

**Acceptance Scenarios**:

1. **AC-020** **Given** any environment, **When** the daily probe looks for an address, route, identity, secret or image for live financial execution, **Then** it finds none and records that it looked
2. **AC-021** **Given** any one of the five planted in a test environment, **When** the probe runs, **Then** it is found, `H2` is entered and the owner is told
3. **AC-022** **Given** a request for a live financial effect, in any form, **When** it reaches the gateway, **Then** there is no such type, and the request is refused as unknown

---

### User Story 7 - Keep the working rules of earlier designs (Priority: P2)

Small rules that older designs had worked out are built here and tested one by one.

**Why this priority**: each prevents a loss that somebody already thought of.

**Independent Test**: one made-up case for each rule.

**Acceptance Scenarios**:

1. **AC-023** **Given** the rules `RR-A15`, `RR-A19`, `RR-A21`, `RR-A22`, `RR-A26`, `RR-A27`, `RR-A28` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
2. **AC-024** **Given** a number in one of these rules, **When** it changes, **Then** the change has a date and its evidence, a looser one waits for the owner, and of two differing rules the stricter one holds

---

### User Story 8 - Close what a full reading found missing (Priority: P2)

Parts of the blueprint that no story above covers.

**Why this priority**: the blueprint asks for it and no task built it.

**Independent Test**: the made-up case named in each condition.

**Acceptance Scenarios**:

1. **AC-025** **Given** an event with a replay mark, **When** it reaches the effect gateway, **Then** nothing is sent and the refusal is recorded
2. **AC-026** **Given** a planted replay without its mark, **When** an already consumed warrant is used, **Then** it is refused as used

---

### User Story 9 - Prove this feature against the blueprint's own lists (Priority: P2)

Failures are survived, forms and records keep their rules, and worked examples come out the same.

**Why this priority**: a list that is never tried is only paper.

**Independent Test**: each entry of the lists once, with made-up data.

**Acceptance Scenarios**:

1. **AC-027** **Given** the interfaces `IF-45`, `IF-46`, **When** a right, a wrong, an old and a repeated message arrive, **Then** each is handled as its row of Appendix B says: the right one is taken where the row allows it, and a closed interface has no address and answers nothing
2. **AC-028** **Given** the record kinds `DE-55`, **When** one is written, changed, read without a right and reaches its end, **Then** its key, its changeability, its label and its keeping time are those of Appendix C, and no second store claims to be its source
3. **AC-029** **Given** the figures of `WE-30`, **When** the finished parts work through them, **Then** each amount, order of steps and refusal equals the blueprint to the last digit shown, and a difference is reported as a fault in the program or in the example

### Edge Cases

- The gateway cannot read the halt state: it behaves as in `H2`.
- The provider accepts a request and then reverses it: a second receipt is added and the first one stays.
- A person pays at the bank: the warrant is a record to follow, and the bank line is its receipt.
- The path that reports a failure is the one that failed: a second channel, independent of this feature, tells the owner.
- The provider's answer is valid but names another request: it is unknown, not done.

## Requirements *(mandatory)*

### Functional Requirements

Checking and acting

- **FR-001**: The gateway MUST be the only component that can use an outside credential able to change something. (AC-002, AC-022)
- **FR-002**: It MUST check in this fixed order: known kind, signature, halt state, expiry, parameters, use; then quota and contact history. It MUST check halt state and use again at the moment it consumes the warrant. (`INV-01`; AC-002, AC-003, AC-005)
- **FR-003**: It MUST consume a warrant in the same step that records the intended effect. (`BR-06`; AC-001, AC-004, AC-006)
- **FR-004**: It MUST NOT retry an effect whose outcome is unknown. (AC-004, AC-007, AC-008)

Receipts

- **FR-005**: Every effect MUST end in a receipt that is done, not done or unknown, and receipts MUST only be added. (AC-001, AC-009)
- **FR-006**: The reconciler MUST only read from providers and MUST alert on any effect without a warrant and any warrant without an outcome after 24 hours. (AC-007 to AC-010)

Kinds of effect

- **FR-007**: A message MUST be sent only when its body and recipients match the approval, within a quota that makes mass sending impossible. (AC-011, AC-012, AC-013)
- **FR-008**: A notice MUST carry no sensitive content. (AC-014)
- **FR-009**: A deployment MUST accept only a version with verified origin and evaluation, and MUST return to the previous version on a failed signal. (AC-015 to AC-017)
- **FR-010**: A purchase MUST be limited to services a person has already set up and to the warranted amount. (AC-018, AC-019)
- **FR-011**: An effect carried out by a person MUST be recorded with the same fields as any other. (AC-001, AC-010)

Absence

- **FR-012**: No deployment MUST contain an address, route, identity, secret or image for live financial execution, and a daily probe MUST prove it. (`INV-17`, `INV-04`, Constitution I; AC-020 to AC-022)
- **FR-013**: The working rules of chapter 66 assigned to this feature MUST each be enforced and named in the answer. (§66; AC-023, AC-024)
- **FR-014**: The parts of the blueprint listed in this story MUST exist and behave as its conditions say. (§12.9; AC-025, AC-026)
- **FR-015**: The failures, forms, records and examples listed in this story MUST be tried one by one, and each difference reported. (Chapters 46, 47 and 63; Appendices B and C; AC-027 to AC-029)

### Key Entities

- **Effect**: the intended change, its warrant, its parameters' digest, its identifier for the provider, its state.
- **Receipt**: what the provider said, when, and the resulting state. Only added.
- **Adapter**: one kind of effect and the one credential it may use.
- **Contact record**: who was contacted, when, why, and whether they refused further contact.
- **Probe result**: what was looked for, where, when, and what was found.

### Terms and limits

Section numbers are those of the blueprint. "Proposed" marks a value of this specification that the owner may change.

- **Five things the probe looks for** (AC-020): an address that takes orders, a network route to it, an identity with trading scope, a secret with trading scope, and an image that holds an order client.
- **Times**: the 24 hours of `SC-003` start when the effect was sent or the receipt arrived, whichever is first. The 5 minutes of `SC-004` start when the stop signal is read and end when the previous version serves everything and answers its health check.

## Success Criteria *(mandatory)*

### Measurable Outcomes

Targets come from the blueprint's design values. None has been measured.

- **SC-001**: In a test that stops the gateway at every step, there are no duplicated and no unrecorded effects.
- **SC-002**: Every invalid warrant in the test set is refused, and the daily seeded unwarranted effect never happens.
- **SC-003**: An unmatched effect is always reported, and reported within 24 hours.
- **SC-004**: A return to the previous version completes within 5 minutes in every monthly drill.
- **SC-005**: The absence probe runs every day, and a missed day counts as a failure.

## Assumptions

- Volume is small: about one effect a second at most, tens of messages a day, a few purchases a month.
- The first release uses stand-in providers only. Connecting a real mailbox, provider or environment is a separate approved step.
- The existing drafting adapter, which writes a message and sends nothing, stays the default.
- This feature relies on the unratified proposals `INV-01`, `INV-04`, `INV-16` and `INV-17`.

## Dependencies

| Needs | From |
|---|---|
| Warrants and halt state | `ALG-AUTH` |
| Identities, secrets, network and images | `ALG-PLATFORM` |
| Proof of origin and evaluation | `ALG-EVOLVE`, `ALG-ASSURE` |
| Consumed by | `ALG-LEDGER` (receipts), `ALG-COMMAND` (notices), `ALG-EVOLVE` (deployment) |

## Open owner decisions

- **OD-LIVE**: nothing in this feature provides live execution. If the owner wants it, chapter 58 of the blueprint describes the five keys and every control that must exist first. `ALG-EXECUTE` specifies those controls, on simulated venues only. `EF-03`, the gateway that would act, belongs to that feature; this one proves that it is not there.
- **OD-OUTREACH**: an existing decision record (ADR 0114) refuses publishing and outreach. Sending approved messages would need the owner to change it. Affects AC-011 to AC-013; drafts work without it.
