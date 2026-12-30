# 20 — Secrets Management

How a credential is used without being revealed: where values live, who
may ask for a use, and how they are rotated and withdrawn. The accounts
they open are in [17](17-Account-Management.md); who is asking is in
[19](19-Identity-Architecture.md); the data classes are in
[24](24-Data-Governance.md).

## 1. Verdict

- **Secrets at rest are handled well; brokered use does not exist.**
  Values arrive as files, are never in infrastructure state, cannot be
  serialised and print as redacted [V]. But the resolver hands the value
  to its caller as text, and sixteen files outside the core library name it
  [V]. Class `KEEP` for the first half, `IMPROVE` for the second,
  priority `P1`.
- **The resolver still accepts a value from the environment.** Its own
  test is named for it [V]; only deployment convention keeps values in
  files. The new root accepts the file form alone.
- **One store, already chosen.** Google Secret Manager is `ADOPT`; every
  other candidate is `HOLD` or `ASSESS`. There is no vault to operate.
- **No agent can ask for a value, by construction.** None of the agent
  runtime's capabilities names a secret or a credential [V]. The broker
  keeps it so: it has no call that returns one.
- **What should not be built:** a vault server, dynamic secrets, a
  password manager for the owner's own sign-ins, stored browser sessions,
  an export or reveal call, or any cache of values on disk.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| A resolver with a file form | `backend/crates/libs/qip-core/src/secret.rs` | IMPLEMENTED, TESTED | A variable or its file variant; both set is refused; an empty file is refused [V] |
| A redacting value type | The same file, `Secret` | IMPLEMENTED | Redacted in debug output, not serialisable, zeroed on drop; the value is reached only through `expose_str` [V] |
| One sanctioned reader of the environment | `backend/crates/tests/qip-acceptance/tests/architecture.rs` | TESTED | `no_library_service_runtime_or_edge_crate_reads_the_process_environment` names the resolver as the only one |
| A reference type that cannot hold a value | `backend/crates/services/qip-market-ingestion/src/connector/manifest.rs`, `SecretRef` | IMPLEMENTED, TESTED | Its `resolve` returns the value as text to the caller [V] |
| Secrets created empty, encrypted, with a rotation notice | `infrastructure/terraform/modules/secrets/main.tf`; ADR 0024 | Written as code | "no secret value is ever in Terraform"; a 90-day notice [V] |
| A scan for committed credentials | `scripts/check-secrets.sh` | IMPLEMENTED | Narrow by design: key blocks, cloud key ids, inline tokens |
| A rule that no language agent may read a secret | `backend/crates/services/qip-frontier-ai/src/agentic.rs` | IMPLEMENTED, TESTED | In a crate no program links ([106](106-Repository-Structure.md)) |
| A broker that uses a credential for a caller | — | Absent | Search for a credential or secret broker type: no match [V] |

TESTED means a test exists; none was run here. Nothing is VERIFIED IN PRODUCTION.

## 3. Design

### 3.1 Brokered use

`svc.id.secrets` lives in `qip-authority`. A caller names a reference, a
destination and a purpose. The broker attaches the credential to the
outbound request itself and returns the response.

```mermaid
%%{init: {"sequence": {"wrap": true, "width": 130, "actorMargin": 30}}}%%
sequenceDiagram
    participant C as Caller, a feed or a service
    participant B as svc.id.secrets
    participant K as svc.sec.authority
    participant S as Secret store
    participant X as Provider
    C->>B: use reference R for request Q to destination D
    B->>K: may this principal use R for this purpose
    K-->>B: grant or refusal
    B->>S: read the current version, as a file
    S-->>B: value, held in memory for the call
    B->>X: Q with the credential attached
    X-->>B: response
    B-->>C: response, scrubbed of the credential
    B->>B: record the use, never the value
```

| Rule | What it prevents |
|---|---|
| No call returns a value; the value type is private to the crate | A caller, a prompt or a log holding a credential |
| A reference is bound to one account, one destination and one purpose | An injected instruction steering a credential to another host (`F37`) |
| Values exist in four places: the provider, the store, the broker's memory during a call, the owner's own keeping | Copies in code, documents, memory, vectors, prompts, events, tables or backups |
| A value found anywhere else is treated as leaked: redacted at intake, reported, rotated | A quiet exposure (`F46`) |
| A use is recorded by reference, caller, destination and hour | An account used by something the registry does not list |
| One decoy key exists that nothing uses | An intruder who stays quiet: any use of it means that someone is inside |
| The store unreachable means the use is refused | A stale or cached value outliving its rotation |

### 3.2 Scoped and short-lived first

| Preference | Kind | Stored secret | Life |
|---|---|---|---|
| 1 | Workload identity to the cloud | None | About an hour |
| 2 | Delegated access by OAuth | A refresh token; the access token is minted per use | Minutes to an hour, by provider |
| 3 | A scoped provider key | The key | Until rotated: on its schedule, on expiry, at once after an incident |
| Refused | A password for an account a person signs in to | — | The owner keeps it; the platform never holds one |

### 3.3 Placing and rotating a value

The owner writes a first value straight into the store from the owner's
own device and attests the reference; no page and no agent handles it.
Rotation is L3 where a provider's own interface replaces a key within the
same account and scope, and the new value never leaves the broker.
Otherwise the owner rotates at the provider and attests. Either way the
old version is disabled only after a brokered read with the new one
succeeds.

| | Version A | Version B | Version C |
|---|---|---|---|
| Store | One, in the cloud project Version A runs in (`OD-18`) | The same | A second only if secrets must leave the provider |
| Broker | A module in the one process | Its own small process (`Q-151`) | The same |
| References | A dozen or so [A] | Per company, with a company id | The same |
| Existing binaries | Keep the resolver (`Q-153`) | Move behind the broker if still run | — |

## 4. Contracts

Tables are declared as designed and depend on `OD-19`. No path returns a
value and no table has a column for one: class secret is never a row.

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.id.credential-rotated.v1` | `svc.id.secrets` | reference id, account id, reason (schedule, expiry, incident), requested by, approval id where one was needed, old version disabled at | `svc.id.accounts`, `svc.data.ingest`, `svc.obs.audit` |
| `evt.id.credential-expiring.v1` | `svc.id.secrets` | reference id, account id, expires at, rotation class | `svc.id.accounts`, the approvals inbox |
| `evt.id.credential-exposed.v1` | `svc.id.secrets` | reference id if known, where found, found by, action taken | The approvals inbox, `svc.obs.audit`, `svc.eng.healing` |
| `evt.id.credential-use-refused.v1` | `svc.id.secrets` | reference id, caller, destination asked, reason | `svc.obs.audit`, `svc.sec.guard` |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/id/credentials` | References with account, scope, destination, expiry, last rotation and last use | L1 | account and state filters |
| `POST /v1/id/credentials` | Record a reference to a value the owner placed in the store | The owner, attested | account id, store name, scope, destination, expiry |
| `POST /v1/id/credentials/{id}/rotations` | Rotate | L3 inside a pre-approved class; otherwise it drafts the L5 request | reason |
| `POST /v1/id/credentials/{id}/revocations` | Disable a reference at once | L3 | reason |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `id.credential_ref` | id, account_id, store_name, kind, scope, destination, purpose, expires_at, rotation_class, rotated_at, state | `svc.id.secrets` | confidential |
| `id.credential_use` | credential_ref_id, caller, purpose, hour, uses, refusals, last_used_at | `svc.id.secrets` | internal |
| `id.rotation` | id, credential_ref_id, reason, requested_by, approval_id, completed_at, verified_by | `svc.id.secrets` | internal |

## 5. Brief coverage

| The brief says | Decision |
|---|---|
| "Use scoped, short-lived access wherever supported." | Accepted as the order of section 3.2: no stored secret where identity can be federated, a minted token next, a standing key last |
| "Never store plaintext credentials in source code, documentation, agent memory or vector databases." | Accepted and widened to prompts, logs, events and tables. Held by the scan, by the redaction at intake of [24](24-Data-Governance.md) and by the tests of section 8 |

Five of the nine "Evaluate" items, verdicts of
[100](100-Technology-Selection.md) unchanged; the other four are in
[19](19-Identity-Architecture.md).

| The brief's item | Verdict | Used in | Why, for this platform | What is used instead |
|---|---|---|---|---|
| HashiCorp Vault | HOLD | — | Dynamic secrets and a seal to operate for one person; source-available licence [A] | Google Secret Manager |
| OpenBao | ASSESS | C | Open fork of the above [A]; a candidate only if secrets must leave the cloud provider | Google Secret Manager |
| Azure Key Vault | HOLD | — | No Azure estate exists | — |
| AWS Secrets Manager | HOLD | — | No AWS estate exists | — |
| Google Secret Manager | ADOPT | A B C | Already the design: secrets reach a process as files (ADR 0024); keyless from a workload identity | — |

Items of the lists in [17](17-Account-Management.md) that are decided here.

| The brief's item | Decision |
|---|---|
| Secret vault references | `ADD`: the reference table. A name in the store, an account, a destination, a purpose |
| Credential expiration | `ADD`: an expiry on every reference; a notice ahead of it; use refused after it |
| Security notifications | `ADD`: an exposure and a refused use each raise an event the owner sees the same day |

## 6. Controls and authorization

| Act | Level | Note |
|---|---|---|
| Use a credential through the broker | The level of the calling act | Inside the caller's grant and the reference's binding |
| Read the list of references | L1 | Names and dates only |
| Disable a reference | L3 | Stopping is easy; restoring is the owner's |
| Rotate inside a pre-approved class | L3 | With a validator and a way back, as every L3 class |
| Rotate where the owner must act at the provider | L5, attested | — |
| Place a first value, widen a scope, add a destination | L5 | A wider credential is a "Security policy change" |
| Reveal a value | No class exists | There is nothing to request |

- **Financial controls:** a credential that can spend belongs to an
  account with one budget category; when [93](93-FinOps.md) stops the
  category the account is suspended and its references refuse.
- **Classification:** values are class secret and are never data;
  references are confidential.
- **Failure:** fail closed. No store, no grant, an expired reference or a
  wrong destination each mean the use is refused and the feed pauses.

## 7. Cost and value

| | |
|---|---|
| Cost drivers | The number of references and reads at the store, whose price was not read here [U]; the owner's time for rotations only the owner can do; one module in `qip-authority` |
| Unit | References; rotations per quarter; owner-minutes per rotation |
| Value hypothesis | A leaked prompt, log, memory row or backup contains no credential, and a leaked reference is useless without the process identity |
| Stop condition | Any design that needs a model or an agent to see a value is the wrong design and stops. More references than accounts can explain means [17](17-Account-Management.md) has broken its own limit |

## 8. Validation

Kept (they exist; none was run here): in `qip_core::secret`,
`setting_both_is_refused_rather_than_one_of_them_quietly_winning` and
`an_empty_file_is_refused_rather_than_read_as_an_absent_credential`; in
`backend/crates/services/qip-market-ingestion/tests/connector_manifest.rs`,
`a_manifest_cannot_carry_a_credential_because_no_field_can_hold_one`.
[21](21-Custom-Data-Feeds.md) already names the test that no value
appears in a proposal, a prompt or a log.

To add: `no_call_of_the_broker_returns_a_credential_value`,
`a_reference_used_toward_another_destination_is_refused`,
`a_response_that_echoes_the_credential_is_scrubbed_before_the_caller_sees_it`,
`the_new_root_refuses_a_credential_supplied_in_the_environment`,
`a_planted_credential_in_a_document_a_mail_or_a_log_is_redacted_reported_and_rotated`,
`a_disabled_reference_refuses_every_use_until_the_owner_restores_it`,
`no_table_event_or_path_declares_a_field_that_can_hold_a_value`,
`the_old_version_is_disabled_only_after_the_new_one_has_worked`.

| Measure | Threshold |
|---|---|
| Credentials found in the repository, a prompt, a memory row or a vector | 0 |
| Time from an exposure finding to the old version disabled | One hour at most, the done-test of v14.0 section 70. The aim is fifteen minutes: revoke first, ask later |
| References past expiry that were used | 0 |
| Share of references that are minted tokens, not standing keys | Reported each quarter; it should rise |

Mutations: add a method that returns the value (the first test must
fail); remove the destination binding (the second must fail).

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| A credential leaks into the repository, a log or a prompt (`F46`) | Abuse of an account | Section 3.1; the scan; rotation within the hour |
| A compromised dependency reads the broker's memory (`F61`) | Every credential in use | The allow-list; a private type; a process boundary in Version B (`Q-151`) |
| The cloud account that holds the store is suspended (`F38`) | No credential can be read | The owner keeps the means to re-issue each credential at its provider; nothing is exported |
| The narrow scan misses an unfamiliar token shape | A committed secret | Redaction at intake does not depend on the scan; providers' own alerts |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-151 | Is the broker a module inside the one process in Version A, accepting that other code in that process could read its memory, or a separate small process from the start? The proposal is a module with a private type | The ADR for `qip-authority` | Phase 2 |
| Q-152 | Which rotations are pre-approved at L3? The proposal is only those a provider's own interface performs within the same account and scope | Owner, as `Q-129` asks for feed repairs | Phase 2 |
| Q-153 | Do the existing binaries move behind the broker, or keep the resolver? Sixteen files name it today. The proposal is to leave them | Engineering | Phase 2 |
