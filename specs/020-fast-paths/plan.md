# Implementation Plan: Fast Paths and Compiled Knowledge

**Branch**: none (package `020-fast-paths`) | **Date**: 2027-01-01 | **Spec**: [spec.md](./spec.md)

## Summary

The repository has protocol decoders, full-depth books with replay, a typed strategy language whose compiler refuses what it cannot cost, a runtime, distillation into bounded models and a quoting budget. This plan adds dated instrument terms, a pack with range and end date around each artifact, a check that no fast path can wait, quoting with toxicity and calendar limits, and honest speed records.

## Technical Context

**Language/Version**: Rust 2024, toolchain 1.94.1

**Primary Dependencies**: workspace crates only. No new package

**Storage**: store port with a local implementation first (`SD-03`); the deployed store is open (`OD-STORE`)

**Testing**: `cargo test`; recorded and synthetic days; planted gaps and out-of-range inputs; benchmarks on a named machine

**Target Platform**: Linux container

**Project Type**: libraries in the edge node; compiler in the laboratory program

**Performance Goals**: 100,000 messages a second per region; `EP-1` p99 50 µs; `EP-2` p99 50 ms. Design targets, not measured

**Constraints**: no network call on the fast path; no live feed; no order leaves the simulator

**Scale/Scope**: hundreds of packs, tens of instruments at first

## Constitution Check

| Principle | Before design | After design |
|---|---|---|
| I. No live order | Pass | Pass. Quotes and orders go to simulated venues only; the venue refusals are unchanged |
| II. Evidence | Pass | Pass. Shadow results are labelled as shadow |
| III. Refuse, fail closed | Pass | Pass. No signature, range or end date, no run; a gap silences the book |
| IV. Determinism | Pass | Pass. Packs are fixed arithmetic, never a model call |
| V. Reproducible | Pass | Pass. Books, packs and inputs replay to the same decisions |
| VI. Boundaries | Pass | Pass. Stays inside the edge crates and `qip-training` |
| VII. Tests that can fail | Pass | Pass. Each task names the break that must make its test fail |
| VIII. Secrets, rights, privacy | Pass | Pass. Synthetic data only; no secret in a record or log |

**Unratified proposals relied on**: `INV-19`, a proposal of the blueprint.

**Conflicts**: None.

## Project Structure

### Documentation (this feature)

```text
specs/020-fast-paths/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md, tasks.md
├── contracts/packs.md
└── checklists/
```

### Source Code (repository root)

```text
backend/crates/edge/qip-orderbook/src/              # exact books
backend/crates/libs/qip-financial/src/instrument_versions.rs   # new, dated terms
backend/crates/edge/qip-strategy/src/pack.rs        # new, the pack
backend/crates/services/qip-training/src/distill.rs # student against teacher
backend/crates/services/qip-execution-engine/src/quoting.rs    # quotes
backend/crates/tests/qip-acceptance/tests/fast_path_journeys.rs  # new
```

**Structure Decision**: a pack wraps what the compiler already emits. No second runtime. The speed test is a program that writes a record, not a number in a document.

## What is reused, and how it changes

| Existing | Use here | Change |
|---|---|---|
| `book.rs`, `l3.rs`, `replay.rs`, `tracker.rs` | Exact books and gaps | Silence reaches every reader |
| `compile.rs`, `ir.rs`, `runtime.rs` | Strategies with a stated cost | Wrapped in a pack with range and end |
| `distill.rs`, `distillation.rs` | Small models from large ones | Share of value kept on unseen data; longest time |
| `quoting.rs` in the execution and edge crates | Two-sided quotes and message budget | Toxicity and calendar limits |
| `conduct.rs` | Refusing place-and-cancel patterns | Used unchanged |
| `qip-feature-dag` | Features on the fast path | Used unchanged |

## Integration order

1. Books and terms (story 1) at once.
2. Packs (story 2), then the no-wait check (story 3).
3. Quotes (story 4) and speed records (story 5) after packs.

## Observability

Gaps and silent time by feed, packs loaded, refused and expired, out-of-range inputs, missed budgets, p50, p99 and p99.9 by path, stock and toxicity by quote, drift. Alerts: a book silent over a bound, a pack near its end, p99 above budget.

## Migration, rollout and rollback

- **Off → shadow**: each running artifact gets a pack; what would be refused is reported.
- **Shadow → enforce**: only signed packs load, first in tests, then in the paper environment.
- **Rollback**: the last signed pack. The unsigned path is not reopened.

## Complexity Tracking

| Added complexity | Why needed | Simpler alternative rejected because |
|---|---|---|
| None | - | - |
