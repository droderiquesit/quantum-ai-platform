# 92 — Disaster Recovery

What can be lost, how much of it, and how the platform comes back. Detection is
in [91](91-Observability-SRE.md), small repairs in [83](83-Self-Healing.md),
releases undone in [84](84-Autonomous-SDLC.md), the machine in
[87](87-Cloud-Infrastructure.md). The scenarios are rows of
[97](97-Failure-Scenarios.md).

## 1. Verdict

- **The disaster already happened, and it was not in the plan.** In November
  2026 the cloud project lost its billing account. The storage that holds the
  infrastructure's state now refuses reads and the image registry refuses
  writes ([02](02-Existing-Architecture-Audit.md), section 2.1). The recovery
  page plans for a broken disk, node or zone. What went was the account, with
  everything in it at once.
- **So the second copy lives outside the account.** Another region of the same
  cloud does not count. Class `ADD`, priority `P0`, Phase 1.
- **Version A: at most a day of work lost, and back within a day.** Nothing in
  it is urgent, and a tighter promise would cost money and be untested.
- **No restore, no backup.** A light check every night and a full restore on a
  fresh machine every month. Nobody has ever restored anything here; the
  repository says so itself [V].
- **Keep one rule from the existing page: positions are reconciled and never
  restored.** It is right for simulated and for real holdings. `KEEP`.
- **Do not build** a standby, replication or failover before someone has been
  promised hours.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| A recovery page | `docs/operations/disaster-recovery.md` | DOCUMENTED | Honest: "Nobody has restored from any of this. An untested restore is a belief." It is wrong that the runtime was never applied; development ran it [V] |
| A daily snapshot schedule for node disks, kept 90 days | `modules/backup` | IMPLEMENTED | Covers nothing until a person attaches it to each disk (`NOT-COVERED.md`) [V] |
| Backups that cannot be read | The same page | — | When the cluster was retired, an apply removed the backup service's right to decrypt and left the backups in place [V] |
| A locked, versioned evidence store | `modules/evidence` | IMPLEMENTED | Its key cannot be destroyed by accident |
| The central services keep everything in memory | `infrastructure/gitops/envs/dev/` | Development, now down | Nothing durable was lost in November, because nothing durable was ever kept [V]. Since pull request 370 the deep brain refuses this unless memory is named on purpose [V] |
| Backup manifests with digests; a missing store is refused | `qip-release-assurance`, `restore.rs` | TESTED | The command line links the crate since 2026-12-30, but this part compares values handed to it. It has read no real backup [V] |
| A second copy of the repository | — | Absent: no mention found in the runbooks [V] | A session's clone is shallow. This one begins on 2026-12-06 |

## 3. Design

### 3.1 Three copies and two keys

```mermaid
flowchart TB
    DB[("PostgreSQL on the machine")] -->|"every night"| DUMP["Dump, checked in a scratch database"]
    RAW[("Raw files")] -->|"every night, new files"| ENC
    DUMP --> ENC["Encrypted to the owner's public key"]
    ENC --> C2[("Copy 2: same cloud, another region, cannot be overwritten")]
    C2 -->|"every week"| C3[("Copy 3: outside the account")]
    CODE["Code host"] -->|"every week, full history"| C3
    KEY["Private key: two copies, offline"] -.-> FRESH["Fresh machine, once a month"]
    C3 -->|"restore test"| FRESH
    CHAIN["Head of the event chain"] -->|"in every weekly digest"| MAIL["Owner's mailbox"]
```

1. **The machine can write a backup and cannot read an old one.** It holds only
   the public key. A thief on the machine gets today's data and no history.
2. **The keys are not where the backups are.** Two copies of the private key,
   offline, in two places. A lost key means a lost backup, as section 2 shows.
3. **The chain has a witness outside.** Each weekly digest carries the hash of
   the last event. A rewritten history no longer matches last week's message.
4. **Secrets are not backed up.** The list of their names is. After a loss each
   is issued again ([20](20-Secrets-Management.md)), which is safer.
5. **The Terraform state is not precious in Version A.** With 25 resources it is
   cheaper to build a new project than to mourn the old one.

### 3.2 Recovery point and recovery time

The point is how much may be lost. The time is how long until the owner can work.

| Data set | Version A: point, time | Version B | Version C |
|---|---|---|---|
| System of record: deals, books, approvals, the chain | 24 hours, one day | 5 minutes, 4 hours | 1 minute, 1 hour |
| Raw files | 24 hours, one day | 24 hours, 4 hours | One hour, 4 hours |
| Code and its history | 7 days, 3 days | 1 day, 1 day | The same |
| Released images | Rebuilt from the commit to the same bytes; the workflow builds each twice and compares [V] | Kept in two registries | The same |
| Secrets | Issued again within a day | The same | The same |
| The approval key | Nothing lost: the second key, one day | The same | Two people |
| Simulated positions | Recomputed from the chain, never restored | The same | Real holdings: from the institution's statement |

Figures are proposals [A]. A drill sets the real ones, and a figure no drill has
met is not shown as met. The first review asks for one hour on the event log.
Take it if the hourly copy costs no more than two dollars a month.

### 3.3 What may be lost

| Loss | What stops | Way back | Must exist before | Row |
|---|---|---|---|---|
| The machine | Everything | A new one from the image and one script, then last night's dump | The script; copy 2 | `F62` |
| The database is damaged | Writing, at once | Restore into a second database, verify the chain, switch. Read again the raw files that arrived since | Copy 2 | `F63`, `F66` |
| The file store | New documents | Copy 2 or 3 | Copy 3 | — |
| **The cloud account**: unpaid, suspended or taken | Machine, secrets, registry, copy 2 | A new account, copy 3, secrets issued again | Copy 3; a sign-in and a payment method that do not depend on the lost account | `F38`, `F39` |
| The code host | Changes. The machine keeps running | Push the bundle elsewhere, then set the build identity anew | The weekly bundle | `F65` |
| A model vendor | Reading and drafting | Wait. A second vendor only if the outage outlasts three days ([31](31-Model-Routing.md)) | A queue; questions kept as data | `F49` |
| The phone or a passkey | Approvals | The second key; the lost one is revoked first | Enrolment of two keys (`Q-15`) | `F47` |
| The mailbox | Alerts, and the recovery of other accounts | The provider's recovery | Alias names under a domain the owner controls (`Q-144`) | `F45` |
| The owner, for weeks | Every protected act | None needed. The platform idles safely ([91](91-Observability-SRE.md)) | For an owned company: a deputy (`Q-49`) | `F84` |

**The approval page cannot approve its own recovery.** Its tables are in the lost
database. A full restore is therefore done by the owner at the console with a
printed page, and it is recorded afterwards by attestation
([86](86-Autonomy-Authorization.md)). **A restored platform starts stopped**,
because last night's copy does not know of a stop engaged today.

### 3.4 Tests

| When | What | Passes when |
|---|---|---|
| Every night, by the machine | Load the dump into a scratch database | A known record reads back, the chain verifies, the books' totals agree |
| Every month, by the owner | Copy 3, with the offline key, on a machine that has never run the platform | One deal case and one of its documents open. The time is recorded (`RG-15`) |
| Every quarter | The main model vendor is switched off for 72 hours ([31](31-Model-Routing.md) section 8) | At least 80% of the work goes on, and the queue empties afterwards |
| Every year | The account drill: nothing from the old cloud account may be used. The second approval key is used | The platform works, and every secret was issued again |
| After each schema change | The nightly test, before the next release | As above |

This settles a difference inside this set: some documents say nightly, others
monthly. Both are right and they test different things. The monthly test is the
one that counts for [97](97-Failure-Scenarios.md) and
[110](110-Production-Readiness.md).

### 3.5 What November teaches

| What happened | What it would have done to Version A | What changes |
|---|---|---|
| The billing account went | The machine stops, and copy 2 with it [E] | Copy 3. Billing health is a renewal in the calendar, with two payment methods |
| No alert could reach anyone: none is switched on and nobody is listed [V] | Silence | The heartbeat is watched from outside ([91](91-Observability-SRE.md)) |
| The state could not be read, so nothing could be planned or torn down | The same tools would be blocked | A root small enough to build again |
| Nobody wrote down what the project held | Unknown data under unknown keys | One record for each environment ([87](87-Cloud-Infrastructure.md)); `OD-11` |

### 3.6 If the owner is not there

One sealed page, kept with the offline key and never in the repository. It says
what the platform is, that nothing needs to be done for it, how to stop it by
ending two payments, what must be paid this month, where the books are, and whom
to call. It carries the date it was last checked, which is the day of the
monthly restore. If a company is
owned it also names the bank, the payroll provider, the insurer, the landlord
and the deputy ([62](62-Portfolio-Company-Operations.md)). It holds no password.

### 3.7 By version

| Version | Added, and why |
|---|---|
| B | A managed database with recovery to a point in time; the restore test weekly; staging doubles as the place to restore |
| C | A second region that can take over within the hour, with a failover drill each quarter. Only for a signed promise to a customer or a dependent company |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.ops.backup-completed.v1` | `svc.eng.healing` | backup id, data set, bytes, digest, chain head, copy number, nightly check result | `svc.obs.slo`, `svc.obs.audit` |
| `evt.ops.restore-failed.v1` | `svc.eng.healing` | backup id, kind of test, step that failed, last good backup | the approvals inbox, `svc.obs.slo` |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/ops/backups` | Each copy, its age, its last test and how long that took | L1 | data set |
| `POST /v1/ops/backups` | Take one now | L3 | data set, reason |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `ops.backup_set` | id, data_set, taken_at, copy_no, digest, chain_head, key_fingerprint, image_digest, checked_at, restored_at, restore_seconds, expires_at | `svc.eng.healing` | internal |

A monthly or yearly test is a drill of `F64` or `F62` and is recorded through
`ops.drill` ([97](97-Failure-Scenarios.md)). There is no path that restores.

## 5. Brief coverage

| Item | Where |
|---|---|
| Backup protection | Sections 3.1 and 3.4: a store that cannot be overwritten, a copy outside the account, keys apart |
| Disaster recovery | Sections 3.2, 3.3 and 3.5 |
| Database recovery | Row two of section 3.3 |
| RTOs and RPOs | Section 3.2 |

## 6. Controls and authorization

| Act | Level |
|---|---|
| Take or test a backup | L3 |
| Delete a backup before its date, or shorten how long it is kept | L5 |
| Put a restored database into service | L5, at the console |
| Use the offline key | The owner in person |

Backups inherit the strictest class inside them. When a document must be
deleted ([90](90-Compliance-Governance.md)), its key is destroyed, so older
copies keep only bytes nobody can read. That needs one key for each case under
an agreement.

## 7. Cost and value

Nightly dumps are kept 14 days, weekly ones 8 weeks and monthly ones a year
[A]. Copy 2 is inside the 7 dollar line of [87](87-Cloud-Infrastructure.md).
Copy 3 is an encrypted drive the owner has or a second provider at an unknown
price [U] (`Q-368`). The monthly test is the real expense: the owner's time and
a rented hour. Value: the history is the only thing here that cannot be bought
again. Stop condition: two failed restores in a row stop all feature work, as
Phase 1 already says ([107](107-Implementation-Roadmap.md)).

## 8. Validation

Nothing in section 3 has been built and no restore has been run. The tests in
`qip-release-assurance/tests/restore.rs` exist and were read, not run. To add:

- `a_restore_on_a_fresh_machine_reproduces_the_books_and_the_chain`
- `the_machine_cannot_decrypt_last_weeks_backup`
- `a_backup_with_no_passing_check_is_reported_as_no_backup`
- `a_restored_platform_starts_stopped`
- `the_chain_head_in_last_weeks_digest_is_still_in_the_chain`
- `copy_three_can_be_restored_with_the_cloud_account_blocked`
- `a_deleted_case_cannot_be_read_from_an_older_backup`

Mutation: remove one table from the dump and see the nightly check fail.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| The offline key is lost | Every encrypted copy is waste | Two places; used every month, so a loss is found within one |
| The monthly test is skipped when life is busy | A belief again | Alert 5 of [91](91-Observability-SRE.md); no release without it |
| A faithful copy of damaged data | A good backup of a bad database | The nightly check verifies the chain and the totals, not only the file |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-368 | Where is copy 3: an encrypted drive at another address, or storage at a second provider? | Owner | Phase 1 |
| Q-369 | How long does the provider keep the data of a project with no billing, and has any deadline passed for what is still there? | Owner, from the console and the provider's terms | `OD-11` |
| Q-370 | On `Q-108`: is it enough to keep each released image for a year, and for the life of any loan or holding it helped to decide? | Owner | Phase 13 |
