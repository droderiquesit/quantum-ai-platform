# 86 — Autonomy and Authorization

Who may do what without asking, and how the answer is held so that nothing
inside the platform can change it. Identity is in
[19](19-Identity-Architecture.md); the challenge step is in
[85](85-Independent-Challenge.md); the security design around it is in
[89](89-Security-Architecture.md).

## 1. Verdict

- **Three vocabularies for authority exist and none is the whole answer.**
  The code has six trading postures. Blueprint v14.0 has a ladder per
  ability, four doors and five locks. The brief has five levels by kind of
  act. They measure different things and all three are kept, with the
  brief's five levels as the one vocabulary every request is stated in
  (`BP4-D03`, `OD-16`).
- **The protected list is a closed list in code, not a policy.** Nineteen
  kinds of act always need the owner, each time, whatever any ladder says.
  Class `ADD`, priority `P0`: this is the first thing built.
- **In Version A the platform does not perform a protected act at all.** It
  prepares, the owner decides, the owner acts outside the platform, and the
  platform records what the owner says was done. There is no outbound path
  to a bank, a lender, a counterparty or a venue to protect, because none
  exists.
- **Approval must be something the platform cannot forge.** A button in a
  web page that the platform serves is not that. The owner's approval is a
  signature made by a key on the owner's own device over the exact request.
- **v14.0 section 45.1 removes per-action approval. For the nineteen
  protected acts this review does not follow it**, and v14.0's own test in
  section 45.2 is the reason: a mistake that cannot be repaired afterwards is
  a lock.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| Six postures and a controller that only an authenticated operator can raise | `backend/crates/services/qip-risk-engine/src/autonomy.rs` | IMPLEMENTED, TESTED | "Nothing escalates itself"; the stop switch trips without authority and clears only with an operator |
| A live posture stops the process at start-up | The composition roots of the API and both brains | IMPLEMENTED, TESTED | Layer 2 of the paper boundary |
| A live posture is refused at plan time | `infrastructure/terraform/variables.tf` | IMPLEMENTED, TESTED | Layer 1 |
| A cell cannot be constructed above paper | `backend/crates/edge/qip-edge` | IMPLEMENTED, TESTED | Layer 3 |
| Agent manifests: whoever proposes cannot approve; no agent raises its own level | `backend/crates/libs/qip-agents`, `backend/crates/agents/qip-investment-agents/src/manifests.rs` | IMPLEMENTED, TESTED | Scoped to the investment agents |
| A guard on dangerous commands in agent sessions | `.claude/hooks/` | Operating | Scoped to development sessions |
| An owner-switch register | `backend/crates/services/qip-release-assurance` | IMPLEMENTED, TESTED | Paper only |
| One authority that every plane must pass | — | Absent | v14.0's kernel of under 5,000 lines is not built |
| A list of protected acts beyond live trading | — | Absent | |
| An approval the platform cannot forge | — | Absent | |

## 3. Design

### 3.1 Three dimensions, one decision

| Dimension | Question it answers | Source | Values |
|---|---|---|---|
| Level of the act | How much authorization does this kind of act need? | The brief | L1 to L5 |
| Rung of the ability | How much evidence has this ability earned? | v14.0 section 67 | A0 Watch to A5 Own budget |
| Door of the domain | Has the owner opened real-world effect for this domain at all? | v14.0 section 59 | Closed or open, per door |

An act proceeds only if all three allow it. The level is fixed by the kind of
act. The rung is earned and is lost on an incident. The door is the owner's.
The existing trading posture is the door for trading, and its three live
values stay refused.

| Level | Brief's name | Who authorizes | Rung needed | Reversible? |
|---|---|---|---|---|
| L1 | Observation | Nobody: it has no effect | A0 | Nothing to reverse |
| L2 | Experimentation | A budget granted in advance | A1 or A2 | Isolated; discarded |
| L3 | Low-risk automation | A pre-approved class, validated independently | A3 | Yes, by design |
| L4 | Controlled production changes | An independent authorizer: the judge and the challenge record, with the owner notified | A4 | Yes, with a stated way back |
| L5 | Protected activities | The owner, explicitly, each time | None suffices | No, or not without a third party |

### 3.2 The life of a request

```mermaid
stateDiagram-v2
    [*] --> Drafted: an agent or service prepares a request
    Drafted --> Refused: class unknown, grant missing or door closed
    Drafted --> Challenged: L4 and L5 only
    Drafted --> Executed: L1 to L3 within a grant
    Challenged --> Withdrawn: the author accepts the challenge
    Challenged --> Judged: L4
    Challenged --> PendingOwner: L5
    Judged --> Executed: passes tests the author cannot edit
    Judged --> Refused
    PendingOwner --> Approved: owner signs the exact request
    PendingOwner --> Rejected
    PendingOwner --> Expired: no decision before the deadline
    Approved --> Attested: the owner acts outside and records it
    Executed --> Recorded
    Attested --> Recorded
    Refused --> Recorded
    Rejected --> Recorded
    Expired --> Recorded
    Withdrawn --> Recorded
    Recorded --> [*]
```

Every terminal state is a record on the hash chain. A request that expires
is not retried by the platform. `Attested` exists because in Version A the
platform has no hands for protected acts: the owner signs the letter, sends
the message or moves the money, and then records that it was done.

**A night in between.** A purchase, a guarantee, a letter of intent, a binding
agreement or a transfer above the owner's limit cannot be signed on the day it
is first shown. The request holds the first moment it may be signed. No good
purchase is lost in twelve hours, and most regret is made in the evening on a
phone, as the first review puts it. Stopping, revoking and refusing never wait.

### 3.3 The authority kernel

`svc.sec.authority` is the library `qip-authority`. It is small on purpose.

| Part | What it is | Why |
|---|---|---|
| Action classes | A closed enumeration; every act the platform can take belongs to exactly one class, and each class has one level | An act with no class cannot be requested. Adding a class is a code change in a file only the owner may approve |
| Principals | The owner; each agent role; each service; the challenger; the judge | Author, challenger and authorizer must be three different principals (`BP4-D17`) |
| Grants | Data: principal, class, resource scope, budget, expiry | A grant is written only by the kernel, on the owner's signature. No other code path writes the table |
| Approval | A signature by a key on the owner's device over the hash of the request: class, parameters, amount, counterparty, deadline | The platform serves the page but cannot produce the signature. Changing one field invalidates it |
| The stop | Any principal can engage it. Only the owner can release it, and a restart does not | Stopping is easy and starting again is not. The existing controller holds the first half only: today a restart of the process lifts a halt a person set, and records nobody who decided it [V, `docs/ops/RUNBOOK.md` section 4.2] |
| The record | Every request, challenge, decision and grant change, appended to the chain | Reproducible from the log alone |

Rules the kernel enforces, each of which becomes a named test:

1. **Agents cannot increase their own authority.** A request to change a
   grant, a class, a limit, a budget ceiling or the kernel itself is a
   protected act. No rung, however high, reaches it.
2. **No approval is reusable.** One signature, one request, one use, a short
   life.
3. **Approval of one act is not approval of the next**, even an identical
   one. This is the repository's existing rule for production actions.
4. **Fail closed.** If the kernel is unreachable, everything above L1 stops.
5. **Delegation depth is one.** A principal cannot pass on a grant.
6. **The kernel never reads free text from outside.** Its inputs are typed
   requests from inside the platform and signatures from the owner.

### 3.4 The protected list

The brief's nineteen, in its words. `Prepares` is what the platform may do at
L2. `Also needs` is who besides the owner the act requires in practice.

| Protected activity | Why it cannot be repaired afterwards | Prepares | Also needs |
|---|---|---|---|
| Live financial execution | A fill is final | An advisory ticket, only after `OD-08` | A broker; Door 3, which is closed |
| Increased financial exposure | Loss scales with it | The case and the risk view | — |
| Financial account creation | An account is a legal relationship and an attack surface | A comparison and a checklist | The provider's own verification of the owner |
| Financial transfers | Money that leaves may not return | A payment instruction for the owner to enter | The bank |
| Loan applications | A credit inquiry and a representation of fact | A complete package for review | A lender; the owner's own signature |
| Investment solicitation | Securities law attaches personal liability | Research and drafts marked not for distribution | Counsel (`OD-14`) |
| Investor commitments | A promise to other people's money | A term comparison | Counsel |
| Business acquisitions | Ownership, debt and people change hands | The full analysis | Counsel, an accountant, a lender |
| Business sales | The same, in reverse | A valuation and a buyer list | Counsel, an adviser |
| Letters of intent | They bind on confidentiality and exclusivity, and set a price anchor | A draft with every assumption listed | Counsel |
| Binding agreements | They bind | A summary of obligations and a redline of concerns | Counsel |
| Financial guarantee obligations | Personal assets are at stake (`OD-02`) | The worst case in dollars | Counsel; the owner's household |
| Material employment decisions | A person's livelihood; employment law | Analysis only | Counsel or a qualified adviser |
| New spending authority | It creates every later cost | The budget case | — |
| Security policy changes | They decide what every other control is worth | A change request with its threat analysis | — |
| Agent permission changes | An agent with more permission can take more | The grant change request | — |
| Changes to governing objectives | They redefine success | An ADR draft | — |
| Changes to independent evaluation controls | The judge and the challenger are what make results true | A change request | — |
| Removal of emergency shutdown mechanisms | Without the stop nothing else can be trusted | Nothing: there is no request class for removing the stop | — |

Two more acts sit at the same level, because the brief says elsewhere that
they "require appropriate human authorization": payroll changes and
regulatory submissions in an owned company ([62](62-Portfolio-Company-Operations.md)).

### 3.5 What the lower levels contain

| Level | The brief's content | Classes in Version A |
|---|---|---|
| L1 | Autonomous monitoring, discovery, research and analysis | Reading licensed sources, screening, scoring forecasts, writing digests |
| L2 | Isolated development, simulations, prototypes and model evaluation within approved resource budgets | Sandbox runs, deal models, valuations, drafts, simulated orders |
| L3 | Documentation; Additional tests; Approved software maintenance; Nonfinancial bug fixes; Preapproved data feed repairs; Routine infrastructure recovery; Approved account maintenance | Each is a named class with a validator and a way back ([83](83-Self-Healing.md)) |
| L4 | Material production changes, significant functionality and external integrations | A release through the judge, and by the owner's own tap until that judge exists ([84](84-Autonomous-SDLC.md) section 3.5); a new outbound integration; a schema migration |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.gov.action-requested.v1` | `svc.sec.authority` | request id, class, level, author, parameters hash, amount, deadline | `svc.risk.challenge`, the approvals inbox |
| `evt.gov.action-decided.v1` | `svc.sec.authority` | request id, outcome, authorizer, approval id, reason | The author, `svc.obs.audit` |
| `evt.gov.action-attested.v1` | `svc.sec.authority` | request id, what the owner did, when, evidence document hash | `svc.acct.ledger`, `svc.obs.audit` |
| `evt.gov.grant-changed.v1` | `svc.sec.authority` | principal, class, scope, budget, expiry, approval id | Every service that caches grants |
| `evt.gov.stop-engaged.v1` | `svc.sec.authority` | who, why, scope | Every service |
| `evt.gov.stop-released.v1` | `svc.sec.authority` | approval id, scope | Every service |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `POST /v1/gov/requests` | Draft a request | The level of its class | class, parameters, evidence links |
| `GET /v1/gov/requests` | The approvals inbox | L1 | filters; requests with their challenge records |
| `POST /v1/gov/requests/{id}/decision` | Approve or reject | L5: the owner's signature | outcome, signature over the request hash |
| `POST /v1/gov/requests/{id}/attestation` | Record what the owner did outside | L5: the owner | what, when, evidence document |
| `GET /v1/gov/grants` | Who may do what | L1 | principal or class filter |
| `PUT /v1/gov/grants/{id}` | Change a grant | L5 | grant, signature |
| `POST /v1/gov/stop` | Engage the stop | Any principal | scope, reason |
| `DELETE /v1/gov/stop` | Release the stop | L5 | signature |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `gov.action_request` | id, class, level, author, parameters_hash, state, not_before, deadline | `svc.sec.authority` | internal |
| `gov.approval` | id, request_id, signer, signature, signed_hash, used_at | `svc.sec.authority` | internal |
| `gov.grant` | id, principal, class, scope, budget, expires_at, approval_id | `svc.sec.authority` | internal |
| `gov.stop_state` | scope, engaged_by, engaged_at, released_by | `svc.sec.authority` | internal |

## 5. Brief coverage

The five levels are section 3.1 and 3.5, in the brief's names: LEVEL 1 —
OBSERVATION, LEVEL 2 — EXPERIMENTATION, LEVEL 3 — LOW-RISK AUTOMATION,
LEVEL 4 — CONTROLLED PRODUCTION CHANGES and LEVEL 5 — PROTECTED ACTIVITIES.
The nineteen protected activities are section 3.4. "Agents cannot increase
their own authority" is rule 1 of section 3.3.

Mapping to what exists, so that nothing is renamed without a decision:

| This design | v14.0 | Code today |
|---|---|---|
| L1 | A0 Watch, A1 Shadow | Posture `Observation` |
| L2 | A2 Draft | Posture `Advisory` |
| L3 | A3 Small | Posture `PaperTrading` for simulated orders |
| L4 | A4 Normal, through the judge of Lock 5 | — |
| L5 | The five locks and the four doors | `AutonomyController::request_change` with an operator identity; the three live postures refused |
| The stop | Lock 3, the owner's switch | The stop switch in the same module |

## 6. Controls and authorization

The kernel is the control, so its own protection matters most.

| Threat | Control |
|---|---|
| An agent edits the kernel | The crate is owner-only in the code-owners file; a change to it is a protected class; the judge's tests for it are outside the author's reach |
| An agent is talked into requesting something harmful | It can only draft. The challenge record and the owner's reading stand between a draft and an act |
| The approvals page is altered to show one thing and sign another | The device signs the hash but its prompt names only the site [A], so three things stand in for a display: the page hashes the fields it shows and the kernel compares, nothing from outside runs on that page, and the kernel names each signed act by another road ([95](95-Mobile-Command-Center.md) section 3.3) |
| Approval fatigue | Requests are few by design in Version A; each shows its worst case in dollars first; bulk approval does not exist |
| The owner's device is lost | A second registered key kept offline; until it is used, every protected act simply waits |
| The owner is unavailable | Nothing protected happens. This is the intended failure |

## 7. Cost and value

Cost: one small library, four tables, and the owner's time to read requests.
Value: it is the precondition for every real-world effect this set
describes. Stop condition: if the owner approves more than a handful of
requests a week without reading the challenge record, the design has
failed and the number of request classes is cut.

## 8. Validation

Tests, named for the property, each mutation-verified as the rules require:

- `an_act_with_no_class_cannot_be_requested`
- `an_agent_cannot_change_its_own_grant_at_any_rung`
- `an_approval_signature_over_a_different_amount_is_refused`
- `an_approval_cannot_be_used_twice`
- `an_act_that_cannot_be_undone_is_not_signable_on_the_day_it_is_first_shown`
- `author_challenger_and_authorizer_are_three_principals`
- `everything_above_observation_stops_when_the_kernel_is_unreachable`
- `any_principal_can_engage_the_stop_and_only_the_owner_can_release_it`
- `there_is_no_request_class_that_removes_the_stop`
- `a_protected_act_in_version_a_ends_in_attested_never_in_executed`

The class enumeration and its transition table are small enough to check
exhaustively; document 100 lists model checking for it as `ASSESS`.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| The kernel grows past the size a person can read | It stops being a trust anchor | A line budget enforced in CI, as v14.0 specifies |
| Levels are assigned too low to keep work moving | A protected act slips into L3 | The class table is owner-only; the challenge function reviews it each quarter |
| The three vocabularies drift apart | Two answers to "may it do this" | Section 5's mapping is a test: every posture and rung maps to exactly one level |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-15 | Which device and key type holds the owner's approval key, and where is the offline second key kept? | Owner | Phase 2 |
| Q-16 | For L4, is the owner only notified, or is there a waiting period in which the owner can veto before a release proceeds? | Owner (`OD-16`) | Phase 2 |
| Q-17 | Is an advisory trade ticket ever produced (`OD-08`), and if so does it print "PAPER" until Door 2 has real books? | Owner | Phase 12 |
