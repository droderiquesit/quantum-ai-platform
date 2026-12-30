# 19 — Identity Architecture

Who is acting (the owner, a service, an agent role, the challenger, the
judge) and how each proves it. What a principal may do is decided in
[86](86-Autonomy-Authorization.md); outside accounts are in
[17](17-Account-Management.md), their credentials in [20](20-Secrets-Management.md).

## 1. Verdict

- **The platform cannot yet tell a person from a token, and says so
  itself.** Every credential the existing API accepts is a standing bearer
  token minted per role; the type that would carry proof of presence has
  one variant, `Unattested` [V]. Class `CONSOLIDATE`, priority `P1`.
- **The server half of a per-person approval exists and is the part to
  keep.** A verifier checks a signature by a key on a person's device,
  bound to one act, single use, two minutes old at most [V]. No browser
  code produces one: a search of the portal found nothing [V]. `IMPROVE`.
- **Identity is scattered, not missing.** A search finds nine principal,
  identity and role types in eight crates and no registry [V]. The design
  is one list of principals inside `qip-authority`, not a new system.
- **An agent holds no credential and never will.** Its identity is its
  role, its manifest digest and its run, attached by the runtime. What is
  not held cannot be leaked, lent or escalated.
- **What should not be built:** an identity provider run by the platform
  (Keycloak is `HOLD`), per-agent keys, personas, staff directories for
  owned companies, or any path by which a session approves a protected act.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| Four roles on a standing bearer token | `backend/crates/apps/qip-api/src/auth.rs` | IMPLEMENTED, TESTED | `Monitor`, `Viewer`, `Analyst`, `Operator`; the token is stored as a hash and always expires; minted per role [V] |
| A freshness gate that refuses every such token | The same file, `Principal::authentication_instant`; ADR 0065 (Proposed) | IMPLEMENTED, TESTED | A token proves possession, not a person at the keyboard |
| Verification of a per-person key | `backend/crates/libs/qip-compliance/src/attestation.rs`; `backend/crates/apps/qip-api/src/presence.rs`; ADR 0120 (Accepted 2026-10-11) | IMPLEMENTED, TESTED | Enrolled keys are files with a ceiling; called from the capital routes only; spent challenges are held in memory, by the module's own account [V] |
| The browser half of that approval | `frontend/portal/src` | Absent | Search for `navigator.credentials` and `PublicKeyCredential`: no match [V]. ADR 0038 (accepted with conditions) makes passkeys the destination; the form still offers a password |
| Evidence that an operator authorised a change | `backend/crates/services/qip-risk-engine/src/autonomy.rs`, `OperatorIdentity` | IMPLEMENTED, TESTED | No `Default`; built only through `verified`; the durable-subject rule is a convention pinned by an acceptance test |
| Workload identity | `backend/crates/libs/qip-storage/src/gcp/auth.rs`, `gcp/workload_certificate.rs`; seven workflows request a federated token [V] | IMPLEMENTED | No key file in any path; a token lives about an hour by the module's account |
| A customer sign-in service and a proxy in front of the console | `infrastructure/terraform/modules/identity`, `modules/iap-run`; ADR 0019, ADR 0095 | Written as code | Not VERIFIED IN PRODUCTION |
| Agent identity | `backend/crates/libs/qip-agents/src/manifest.rs` | IMPLEMENTED, TESTED | An id, an owner, a review date; a lapsed manifest does not run |
| One list of every principal | — | Absent | Search for a principal registry or kind type: no match [V] |

Nothing is VERIFIED IN PRODUCTION. TESTED means a test exists; none was run here.

## 3. Design

### 3.1 Five kinds of principal, and what each can prove

The kinds are the authority kernel's ([86](86-Autonomy-Authorization.md),
section 3.3). `svc.id.principals` lives in `qip-authority`
([102](102-Service-Catalog.md)) and answers "who is acting", never "may it".

| Principal | Proves itself with | Lives for | Cannot |
|---|---|---|---|
| Owner, signed in | A passkey at an existing sign-in provider, behind an identity-aware proxy (ADR 0038, ADR 0095) | A session | Approve anything by being signed in |
| Owner, approving | A signature by a key on the owner's device over the hash of one request, with user verification | One request; two minutes [V] | Be produced by the platform |
| Service | The workload identity of the process: a short-lived token from the platform it runs on | About an hour [V] | Exist as a file or a variable |
| Agent role | Nothing it holds. The runtime attaches role, manifest digest and run id | One run | Hold a token, a key or a session |
| Challenger, judge | The same, under principal ids of their own | One run | Share a principal with the author (`BP4-D17`) |

```mermaid
flowchart LR
    subgraph PERSON["One person"]
        OS["Owner, signed in: passkey, provider, proxy"]
        OK["Approval key on the owner's device"]
    end
    subgraph PROCESS["The one process"]
        W["Workload identity"]
        AR["Agent role: manifest digest and run id"]
        CJ["Challenger and judge: their own principals"]
    end
    OS -->|"reads and drafts"| P["svc.id.principals"]
    AR --> P
    CJ --> P
    P -->|"who is acting"| POL["svc.sec.policy"]
    P -->|"who is acting"| AUTH["svc.sec.authority"]
    OK -->|"signature over one request hash"| AUTH
    W -->|"short-lived token"| OUT["Secret store, object store, database"]
    AUTH -->|"grant or refusal"| ACT["The act"]
```

Three rules follow from the table.

1. **Sign-in and approval are different proofs.** A session opens reads
   and drafts; only the signature moves a request to `Approved`. A stolen
   session can read and draft, and nothing more.
2. **The process authenticates; the runtime attributes.** Version A is one
   process, so a principal is a typed value, not a network identity. An
   agent cannot name another principal: it holds nothing that proves one.
3. **One legal person, one identity each.** No principal kind exists for
   a persona, an alias of the owner or a role account shared by people.

### 3.2 Delegated access to outside accounts

Where a provider supports it, access to an account the owner already has
is delegated by OAuth: scoped, revocable, consented to by the owner on the
provider's own page at L5 and recorded by attestation. The token is a
credential held only by `svc.id.secrets` ([20](20-Secrets-Management.md)).
OpenID Connect already federates the build pipeline to the cloud [V]; the
owner's sign-in uses the same standard through the existing provider.

### 3.3 By version

| | Version A | Version B | Version C |
|---|---|---|---|
| People | The owner | An accountant or counsel, read-only or by export (`Q-149`) | Several, only if a contract requires it |
| Sign-in | Existing provider and proxy; no public listener | The same | An identity provider is reconsidered; `HOLD` until then |
| Approval | One key on the owner's device, a second kept offline (`Q-15`) | The same | A two-person rule by two enrolled keys, as ADR 0120 decides; it needs a second person first |
| Services | In-process principals; one workload identity | One workload identity per process | The same |
| Agents | Roles of the capped roster ([27](27-Agent-Organization.md)) | The same | The same |

People who work in an owned company are not principals of this platform;
that company has its own accounts ([62](62-Portfolio-Company-Operations.md)).

## 4. Contracts

Tables are declared as designed; they exist only if the owner supersedes
the storage refusals (`OD-19`).

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.id.principal-changed.v1` | `svc.id.principals` | principal id, kind, change (registered, key enrolled, key revoked, suspended, reinstated, retired), key fingerprint where one applies, approval id | `svc.sec.authority`, `svc.sec.policy`, `svc.obs.audit` |
| `evt.id.authentication-refused.v1` | `svc.id.principals` | principal claimed, method, reason class, count in the window, origin class | `svc.obs.audit`, the approvals inbox |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/id/principals` | Every principal with kind, role, state and key fingerprints | L1 | kind and state filters |
| `PUT /v1/id/principals/{id}` | Request a registration, a key change, a suspension or a retirement | L5; a suspension is L3 | the change; returns 202 and the request id |
| `GET /v1/id/principals/{id}/activity` | What a principal did and when it last proved itself | L1 | period |
| `POST /v1/id/challenges` | Issue a one-time challenge bound to one request, for the owner's key | The owner's session | request id in; nonce, issue instant and digest out |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `id.principal` | id, kind, name, role, state, registered_approval_id, retired_at | `svc.id.principals` | internal |
| `id.principal_key` | principal_id, method, public_key, fingerprint, ceiling, enrolled_approval_id, enrolled_at, revoked_at | `svc.id.principals` | internal |
| `id.auth_record` | principal_id, method, at, outcome, reason, origin_class | `svc.id.principals` | internal; personal for a person's rows |
| `id.spent_challenge` | nonce, request_id, issued_at, spent_at | `svc.id.principals` | internal |

Only public halves of keys are stored. The approval record and the decision
path belong to [86](86-Autonomy-Authorization.md) and are not redeclared.

## 5. Brief coverage

The brief's directives for identity, in its words.

| The brief says | Decision |
|---|---|
| "Design a centralized Account and Identity Management Engine." | Accepted as four services in two crates, not one engine: `svc.id.principals` and `svc.id.secrets` in `qip-authority`; `svc.id.accounts` and `svc.id.mail` in `qip-registry` |
| "Support authorized automated provisioning through organization-controlled identities and provider-supported registration interfaces." | The identity half: organization-controlled identities are workload identities and service accounts created by a reviewed infrastructure plan at L4. Registration with an outside provider is in [17](17-Account-Management.md) |
| "Financial onboarding, identity verification, contractual commitments and material changes to financial permissions require appropriate owner authorization." | L5, each time. Identity verification is the owner's own act: the platform holds no identity document and completes no verification step |
| "Never fabricate identities, bypass verification or evade service restrictions." | Structural: no principal kind for a persona; the existing registration record cannot be built without a named operator [V] ([17](17-Account-Management.md)); a provider's check on automation is obeyed, not defeated |
| "Use scoped, short-lived access wherever supported." | Hour-long workload tokens, two-minute approvals, scoped delegated access; credentials in [20](20-Secrets-Management.md) |

Four of the nine "Evaluate" items, verdicts of [100](100-Technology-Selection.md)
unchanged; the five secret stores are in [20](20-Secrets-Management.md).

| The brief's item | Verdict | Used in | Why, for this platform | What is used instead |
|---|---|---|---|---|
| Keycloak | HOLD | C | An identity provider for many people. There is one owner | Sign-in through an existing provider and an identity-aware proxy |
| Workload identity | KEEP | A B C | In place: federation only, no downloaded keys (`.claude/rules/01-security-and-safety.md`) | — |
| OAuth | ADOPT | A B C | Delegated, scoped, revocable access to accounts the owner already has (mail, accounting) | — |
| OpenID Connect | KEEP | A B C | In place for CI federation; the owner's sign-in uses the same standard | — |

Three "Include" items are decided here; the list is in [17](17-Account-Management.md).

| The brief's item | Decision |
|---|---|
| Service-specific identities | `KEEP`: one workload identity per process, one service account per purpose, never the project default. No identity per agent |
| Access reviews | `ADD`: every principal and every grant is listed for the owner each quarter [A]; an unreviewed principal is suspended, as a lapsed manifest is today |
| Security notifications | `ADD`: a refused authentication, a new key and a suspension each raise an event the owner sees the same day |

## 6. Controls and authorization

| Act | Level | Note |
|---|---|---|
| Read principals and their activity | L1 | — |
| Suspend a principal; reinstate one | L3; L5 | Suspension only narrows and any principal may ask; restarting is the owner's, as with the stop |
| Register a principal, change its role, add an agent role | L5 | "Agent permission changes" and "Security policy changes" are protected |
| Enrol or revoke an approval key | L5, signed by an existing key | With no key left, the recovery path of `Q-60`; nothing protected happens meanwhile |
| Create a service account or a workload binding | L4 | A plan shown, approved, applied by the pipeline |
| Consent to delegated access at a provider | L5 | The owner's act on the provider's page, then attested |

- **Financial controls:** identity moves no money and holds no limit.
- **Classification:** the principal list is internal; a person's sign-in
  record is personal ([24](24-Data-Governance.md)). No private key and no
  token is ever a row.
- **Failure:** fail closed. A request with no resolved principal has no
  author and is refused; with the sign-in provider down the owner cannot
  draft or approve, and nothing protected happens.

## 7. Cost and value

| | |
|---|---|
| Cost drivers | One module inside `qip-authority`, which has a line budget ([102](102-Service-Catalog.md)); a browser call for the approval signature; the owner's time in a quarterly review. No identity server to run. The provider and proxy are services of the existing cloud project; their price for one user was not read here [U] |
| Unit | Owner-minutes per approval; principals per review page |
| Value hypothesis | Every record in the log names a principal that the thing it describes could not have forged |
| Stop condition | If a second person needs to approve or to write, stop and settle the two-person question (ADR 0076, Proposed; ADR 0120) before adding a role. If the principal list outgrows one review page, roles are being minted: see [27](27-Agent-Organization.md) |

## 8. Validation

Kept (they exist; this review ran none): in
`backend/crates/apps/qip-api/tests/api.rs`,
`an_authenticated_principal_carries_no_authentication_instant_whatever_the_clock_says`;
in `backend/crates/libs/qip-compliance/tests/attested_approval.rs`,
`user_verification_is_required_not_just_presence` and
`a_stale_challenge_and_a_replayed_nonce_are_both_refused`.

To add: `an_agent_run_holds_no_credential_and_cannot_name_another_principal`,
`a_request_without_a_resolved_principal_is_refused`,
`a_signed_in_session_alone_cannot_approve_a_protected_request`,
`a_spent_challenge_is_still_refused_after_a_restart`,
`no_principal_kind_exists_for_a_persona_or_a_second_identity_of_a_person`,
`a_suspended_principal_is_refused_until_the_owner_reinstates_it`,
`the_new_root_accepts_no_standing_bearer_token`.

| Measure | Threshold |
|---|---|
| Standing bearer tokens accepted by the new root | 0 |
| Requests refused for an unresolved principal | 0 in a normal week; one is an incident |
| Oldest principal without a review | 90 days [A], the manifest review interval already in code [V] |
| Approvals signed by anything but an enrolled key | 0 |

Mutations: let the resolver trust a caller-supplied principal id (the first
test must fail); skip the write of a spent challenge (the restart test must fail).

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| The owner's approval device is lost (`F47`) | No protected act can proceed | A second key kept offline; the intended failure is waiting |
| The owner approves without reading (`F58`) | A signature that proves presence and nothing else | The device shows the request and its worst case; no bulk approval ([86](86-Autonomy-Authorization.md)) |
| An agent attempts an act above its authority (`F53`) or weakens a control (`F60`) | Escalation | It holds no credential; a change to principals or keys is a protected class |
| The role tokens of the existing API stay in use beside the new list | Two answers to "who did this" | `Q-147`; the measure in section 8 |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-147 | Does the new root accept any standing bearer token, or only a signed-in owner session and in-process principals? The four role tokens cannot show that a person is present (ADR 0065). The proposal is none | Owner, in the ADR for `qip-authority` | Phase 2 |
| Q-148 | Is the approval key the same passkey that signs in, or a separate key used for nothing else? The proposal is separate, so that a phished session cannot approve | Owner, with `Q-15` | Phase 2 |
| Q-149 | When an accountant or counsel needs access, are they a read-only principal, or do they receive exports only? The proposal is exports only in Version A | Owner | Phase 2 for the principal kinds; Phase 25 for a second person |
| Q-150 | Does key enrolment stay a reviewed file in the image, as ADR 0120 has it, or become a row written by the kernel on the owner's signature? A file cannot be altered by a running agent; a row can be rotated without a release | The ADR for `qip-authority` | Phase 2 |
