# Implementation Plan: Enterprise Ledger

**Branch**: none (package `003-enterprise-ledger`) | **Date**: 2027-01-01 | **Spec**: [spec.md](./spec.md)

## Summary

Extend the tested but unused double-entry engine in `qip-money-engine` to legal entities and hold its entries in `qip-ledgerd`, which already has one writer, a durable store and statement comparison. Add purpose buckets, obligations and the register of entities. The paper trading books stay as they are, in their own stream.

## Technical Context

**Language/Version**: Rust 2024, toolchain 1.94.1

**Primary Dependencies**: workspace crates only. No new package

**Storage**: store port with a local implementation first (`SD-03`); the deployed store is open (`OD-STORE`)

**Testing**: `cargo test`; property tests; one conformance suite for every store; real parallel writers

**Target Platform**: Linux container

**Project Type**: library, existing program

**Performance Goals**: `NFR-04`: 95% of postings and reservations within 50 ms at 5 a second. Target, not measured

**Constraints**: integer minor units; no model in the posting path; unreadable means nothing is available

**Scale/Scope**: a few entities, thousands of entries a month

## Constitution Check

| Principle | Before design | After design |
|---|---|---|
| I. No live order | Pass | Pass. The ledger records and compares; it cannot pay. The paper books stay marked simulated |
| II. Evidence | Pass | Pass. Shadow results are labelled as shadow |
| III. Refuse, fail closed | Pass | Pass. Unbalanced, unmatched, stale and unknown all refuse or count as unavailable |
| IV. Determinism | Pass | Pass. Posting rules are versioned data; the crates link no model |
| V. Reproducible | Pass | Pass. Entries are appended and chained for each entity; balances are derived |
| VI. Boundaries | Pass | Pass. Existing crates and program; no new program |
| VII. Tests that can fail | Pass | Pass. Each task names the break that must make its test fail |
| VIII. Secrets, rights, privacy | Pass | Pass. Synthetic data only; no secret in a record or log |

**Unratified proposals relied on**: `INV-03`, `INV-16`. They tighten existing rules. The owner ratifies them under `OD-CONSTITUTION`.

**Conflicts**: none. The blueprint expresses five ledger rules in PostgreSQL; here they are rules of the store port that every implementation must prove, until `OD-STORE` is decided.

## Project Structure

### Documentation (this feature)

```text
specs/003-enterprise-ledger/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md, tasks.md
├── contracts/ledger.md
└── checklists/
```

### Source Code (repository root)

```text
backend/crates/services/qip-money-engine/src/books.rs        # new: entities' accounts, entries, periods
backend/crates/services/qip-money-engine/src/buckets.rs      # new: purposes, availability, reservations
backend/crates/services/qip-money-engine/src/matching.rs     # new: statement lines, matches, breaks
backend/crates/services/qip-money-engine/src/obligations.rs  # new: duties, calendar, offline copy; its reminders keep running in every halt state
backend/crates/services/qip-money-engine/src/entities.rs     # new: interests, officers, look-through
backend/crates/apps/qip-ledgerd/src/                         # hosts the enterprise stream beside the paper one
backend/crates/tests/qip-acceptance/tests/ledger_journeys.rs # new
```

**Structure Decision**: the engine is already pure, double-entry and tested, but nothing uses it. Connecting it ends one disconnected crate instead of adding a second ledger.

## What is reused, and how it changes

| Existing | Use here | Change |
|---|---|---|
| `qip-money-engine` ledger and close | Entry and balance rules, close refusing any break | Extended from profit centres to legal entities, currencies and periods |
| `qip-ledgerd` single writer, store port, replay equality | Storage and serving | A second stream for enterprise books; the paper stream keeps its refusal of anything not simulated |
| Custody reconciliation | Comparison that reports and never adjusts | New line kinds: bank, card, invoice |
| `qip-treasury` floor and `qip-capital` reservation | Rule that refuses whole instead of reducing | None; the pattern is followed |
| `qip-entity-resolution` | Identity of counterparties | None |

## Integration order

1. Entries, periods and chain (story 1), proven on the local store.
2. Buckets and reservations (story 2), which limits in `ALG-AUTH` read.
3. Statements and breaks (story 3).
4. Obligations (story 4) and the register of entities (story 5), in either order.
5. Month close (story 6), when the others are in.

## Observability

Postings and refusals by reason, time to post, chain check result and age, open breaks by class and age, last matched statement for each account, available money by bucket, obligations due within the buffer, age of the offline copy. Alerts: chain failure, break older than three business days, statement overdue, offline copy older than a week.

## Migration, rollout and rollback

- **Off → shadow**: enterprise books run on synthetic entities. Nothing reads them for a decision.
- **Shadow → enforce**: `ALG-AUTH` reads availability only after a full month closes with no unexplained difference.
- **Rollback**: limits return to "no verified balance", which refuses new commitments. Entries stay.
- Opening balances are entered as signed adjustments from a statement, never as a stored balance.

## Complexity Tracking

| Added complexity | Why needed | Simpler alternative rejected because |
|---|---|---|
| Two kinds of books in one program | Paper results and enterprise money must never be added together by accident | One set with a flag would rely on every reader checking it |
| Per-entity chain beside the event log | An entity's books must be provable on their own after a sale | The global chain proves order, not one entity's completeness |

## Added after the coverage review

A daily cash projection.

- `backend/crates/services/qip-treasury/src/projection.rs`: the crate that already plans cash gets the 13-week and 24-month view, built from buckets and duties
- `backend/crates/services/qip-capital-fabric/src/global_wallet.rs` and `supply.rs`: the crate that already has a read-only wallet, places and a transfer gate gets the view of all money and the ranges. It gets no way to send

The constitution check above still holds: no live path, no new outside service, no new dependency.
