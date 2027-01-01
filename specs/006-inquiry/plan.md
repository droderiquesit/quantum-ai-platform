# Implementation Plan: Inquiry

**Branch**: none (package `006-inquiry`) | **Date**: 2027-01-01 | **Spec**: [spec.md](./spec.md)

## Summary

Budgets that refuse the next call, grants that never widen, a router that never sends deterministic work to a model, and a complete but unused model gateway already exist in separate crates. This plan puts the working provider adapter behind that gateway, closes the two other ways to a model, adds a record to every calculation, and composes one research run from the existing parts.

## Technical Context

**Language/Version**: Rust 2024, toolchain 1.94.1

**Primary Dependencies**: workspace crates only. No new package

**Storage**: store port with a local implementation first (`SD-03`); the deployed store is open (`OD-STORE`)

**Testing**: `cargo test`; property tests with 10,000 random cases; a stand-in provider; a fixed corpus of hostile documents

**Target Platform**: Linux container

**Project Type**: libraries in existing programs; the gateway becomes its own process with the platform's first deployment

**Performance Goals**: gateway overhead under 150 ms, tool checks under 100 ms, calculation about 50 ms. Targets, not measured

**Constraints**: no real model is called in tests; money in exact decimals; no paid route without a set budget

**Scale/Scope**: 5 to 20 admitted questions a day, 20 runs at once

## Constitution Check

| Principle | Before design | After design |
|---|---|---|
| I. No live order | Pass | Pass. No tool for agents has an outside effect |
| II. Evidence | Pass | Pass. Shadow results are labelled as shadow |
| III. Refuse, fail closed | Pass | Pass. No budget, label, route or record means no call |
| IV. Determinism | Pass | Pass. Calculation never uses a model; the existing type that forbids it is kept |
| V. Reproducible | Pass | Pass. Calculation records and plans can be rerun; model answers are stored by digest and never recomputed as if equal |
| VI. Boundaries | Pass | Pass. One new library crate without input or output; composition happens in the kernel |
| VII. Tests that can fail | Pass | Pass. Each task names the break that must make its test fail |
| VIII. Secrets, rights, privacy | Pass | Pass. Labels and secrets are checked before sending |

**Unratified proposals relied on**: `INV-11`. It tightens existing rules on secrets. The owner ratifies it under `OD-CONSTITUTION`.

**Conflicts**: none. The blueprint names several outside models; whether any may receive private data is the owner's (`OD-MODELS`).

## Project Structure

### Documentation (this feature)

```text
specs/006-inquiry/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md, tasks.md
├── contracts/inquiry.md
└── checklists/
```

### Source Code (repository root)

```text
backend/crates/libs/qip-calculation/                  # new: record, finance functions, second implementations
backend/crates/services/qip-frontier-ai/src/          # the gateway; gains its first callers
backend/crates/services/qip-language-providers/src/   # the adapter behind it
backend/crates/services/qip-expansion/src/curriculum.rs   # questions
backend/crates/libs/qip-agents/src/                   # budgets, tokens, tools
backend/crates/runtime/qip-kernel/src/inquiry.rs      # new: one research run
backend/crates/tests/qip-acceptance/tests/inquiry_journeys.rs   # new
```

**Structure Decision**: a run is composed in the kernel, because rules here let only the kernel join services. The gateway stays a library until programs are deployed separately; its callers already use the port that will become a network call.

## What is reused, and how it changes

| Existing | Use here | Change |
|---|---|---|
| `ModelGateway` with failover, caps and usage (no users today) | The one door | Labels, secret search, budget reservation, pinned versions |
| The provider adapter used by the deep brain | First route | Moves behind the gateway |
| `BudgetLedger` and agent host in `qip-agents` | Limits for a run | Steps, time and money beside tokens; resume |
| `CapabilitySet` and tools | Tokens | One run, one hour, argument classes |
| Cost router and its `Determinism` type | Choice of the cheapest method | Becomes the method step of a plan |
| `ResearchQueue` | Ranking and daily limit | Nine origins, duplicates, retirement, kept rejections |
| `qip-numerics`, exact decimal | Calculation | Wrapped in a record; not rewritten |

## Integration order

1. Calculation (story 1) and the gateway (story 2), in either order.
2. Tools (story 4), then a complete run (story 5).
3. Questions (story 3) at any time; they are useful only once runs exist.

## Observability

Calls, cost and time by route and task; refusals by reason; fallbacks; secrets caught; budget reserved and used; runs by ending; questions by origin and whether the answer changed something; disagreements between two calculations. Alerts: a model reached by another way, a secret found in a request, two calculations that disagree.

## Migration, rollout and rollback

- **Off → shadow**: the gateway records what it would decide beside the deep brain's present direct call.
- **Shadow → enforce**: direct calls are removed, one caller at a time. The last step removes the other outbound addresses.
- **Rollback**: a caller returns to its adapter by switch while the old address is still open. After the last step, rollback means no model, which existing code already handles.
- Existing numbers get records only when they are next computed.

## Complexity Tracking

| Added complexity | Why needed | Simpler alternative rejected because |
|---|---|---|
| Two implementations of money functions | One wrong formula reaches every decision | More tests of one implementation repeat its author's misunderstanding |
| A new library crate | Two programs and several services need the same record | Adding it to `qip-numerics` would tie statistics to money types |
