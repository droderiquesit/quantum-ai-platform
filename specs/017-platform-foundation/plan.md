# Implementation Plan: Platform Foundation

**Branch**: none (package `017-platform-foundation`) | **Date**: 2027-01-01 | **Spec**: [spec.md](./spec.md)

## Summary

The repository describes a careful cloud layout in Terraform, with zones, private access, backups and secrets as files, and it has a log, a broker, traces and objectives in code. Nobody has confirmed what is live. Two parts do not exist: long-running workflows and a register of accounts. The plan builds those two, joins state and message, treats silence as failure, and checks the written layout with planted mistakes. Nothing is applied.

## Technical Context

**Language/Version**: Rust; Terraform 1.9.8 for the written layout

**Primary Dependencies**: workspace crates only. No new package

**Storage**: store port with a local implementation first (`SD-03`); the deployed store is open (`OD-STORE`)

**Testing**: `cargo test`; a crash at each step; `terraform fmt -check` and `terraform validate`; layout tests that refuse a mistake and accept the correct form

**Target Platform**: Linux container

**Project Type**: two new service crates, extensions of libraries, and written infrastructure

**Performance Goals**: a workflow step resumes within a minute of a restart; control messages within 2 s for 95 of 100. Targets, not measured

**Constraints**: nothing applied, bought or opened; no agent identity created in the cloud; no key files

**Scale/Scope**: 40 workflow definitions, tens of accounts, hundreds of messages a second

## Constitution Check

| Principle | Before design | After design |
|---|---|---|
| I. No live order | Pass | Pass. The written layout has no path to a broker, and a test says so |
| II. Evidence | Pass | Pass. Shadow results are labelled as shadow |
| III. Refuse, fail closed | Pass | Pass. Silence, an unknown form and an unregistered account are all failures |
| IV. Determinism | Pass | Pass. No model takes part |
| V. Reproducible | Pass | Pass. Runs, messages and findings are records |
| VI. Boundaries | Pass | Pass. Workflows live in a service and not in a library; the record stays the event log |
| VII. Tests that can fail | Pass | Pass. Each task names the break that must make its test fail |
| VIII. Secrets, rights, privacy | Pass | Pass. The register never holds a secret, and redaction happens at the source |

**Unratified proposals relied on**: `INV-07`, `INV-11` (secrets) and `INV-15` (no agent makes identities or quotas).

**Conflicts**: The blueprint picks a managed message service, six projects and eight programs. The repository has its own broker, other zones and a different set of programs. The differences are recorded for `OD-ADR` and are not settled here.

## Project Structure

### Documentation (this feature)

```text
specs/017-platform-foundation/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md, tasks.md
├── contracts/platform.md
└── checklists/
```

### Source Code (repository root)

```text
backend/crates/services/qip-workflow/                # new: definitions, runs, timers, compensation
backend/crates/services/qip-accounts/                # new: register, census, recovery graph
backend/crates/libs/qip-events/src/{outbox,dead_letter}.rs          # new
backend/crates/libs/qip-observability/src/{redact,silence}.rs       # new
infrastructure/terraform/modules/{egress-proxy,identity,backup,observability,trust-zones}/
backend/crates/tests/qip-acceptance/tests/platform_journeys.rs      # new
```

**Structure Decision**: workflows are stored records driven by a small engine in the existing workspace. They hold the state of work, and the event log stays the record of facts. Infrastructure changes stop at the reviewed file: each comes with a test that refuses a planted mistake and accepts the correct form, and applying it is a separate approval.

## What is reused, and how it changes

| Existing | Use here | Change |
|---|---|---|
| Saga and resume code in `qip-kernel/src/saga_outcomes.rs` and `qip-agency/src/journal.rs` | Resumable steps | Pattern for one general engine |
| Scheduler in `scripts/eng/engctl/scheduler.py` | Leases and retries | Idea only |
| Envelope and schema codes in `qip-events/src/event_fabric` | Messages with a known form | Used; the broker stays until `OD-ADR` |
| Spool in `qip-transport/src/spool.rs` and `qip-agency/src/outbox.rs` | State and message together | Extend to one shared outbox |
| Secrets as files in `qip-core/src/secret.rs` | One reader for each secret | Extend: overlap, canaries |
| Traces, logs and objectives in `qip-observability` | One trail | Extend: redaction at the source, silence |
| Terraform modules for zones, identity, egress, backup and budgets | The written layout | Extend; nothing applied |

## Integration order

1. Workflows (story 1) and messages (story 2) first, because they need nothing and the rest of this feature uses them.
2. Accounts and secrets (story 3), then visibility (story 4).
3. Layout, door, drift (story 5) and copies (story 6) last. They are files and tests only.

## Observability

Runs by state and age, late steps, compensations, dead letters by owner and age, accounts near renewal, unregistered charges, canary findings, time since the last telemetry of each part, objectives and their budgets, drift, age of copies. Alerts: silence, a canary found, a late copy, a money workflow that is late.

## Migration, rollout and rollback

- Existing job loops stay until their definitions exist, and then move one at a time, with both running in comparison first.
- Accounts are entered by the owner from a list of bills; the register starts empty and says so.
- **Rollback**: each job loop can be turned back on; files are returned by a reviewed change.

## Complexity Tracking

| Added complexity | Why needed | Simpler alternative rejected because |
|---|---|---|
| Two new service crates | Long work and outside accounts have no home today | Adding them to the kernel would join them to the trading cycle |

## Added after the coverage review

Emergency access and raised rights.

- `backend/crates/services/qip-accounts/src/elevation.rs` and `infrastructure/terraform/modules/identity`: written and tested on synthetic identities. Nothing is applied

The constitution check above still holds: no live path, no new outside service, no new dependency.
