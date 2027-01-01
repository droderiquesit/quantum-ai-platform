# Implementation Plan: Institutional Memory

**Branch**: none (package `005-institutional-memory`) | **Date**: 2027-01-01 | **Spec**: [spec.md](./spec.md)

## Summary

First repair the store that forgets what was known before a correction. Then put one question, "as of when, and for what?", in front of every read. Lineage, dataset versions, reversible identity and span search extend existing parts; three separate memories become one with fifteen policies.

## Technical Context

**Language/Version**: Rust 2024, toolchain 1.94.1

**Primary Dependencies**: workspace crates only. No new package

**Storage**: store port with a local implementation first (`SD-03`); the deployed store is open (`OD-STORE`)

**Testing**: `cargo test`; property tests; a planted-leak suite; fixed benchmarks for matching and search

**Target Platform**: Linux container

**Project Type**: libraries in existing programs

**Performance Goals**: `NFR-04`: 95% of as-of questions within 3 s, hot values within 10 ms. Targets, not measured

**Constraints**: the caller never sets the joining time; filters run before ranking

**Scale/Scope**: under a million relations; thousands of documents

## Constitution Check

| Principle | Before design | After design |
|---|---|---|
| I. No live order | Pass | Pass. Memory holds no means to act |
| II. Evidence | Pass | Pass. Shadow results are labelled as shadow |
| III. Refuse, fail closed | Pass | Pass. No time, no purpose, no history and no lineage each refuse |
| IV. Determinism | Pass | Pass. Joining, filtering and matching are rules; a model may only suggest a match or a memory |
| V. Reproducible | Pass | Pass. This feature is where the principle is enforced |
| VI. Boundaries | Pass | Pass. No new crate; the three memories merge into one existing library |
| VII. Tests that can fail | Pass | Pass. Each task names the break that must make its test fail |
| VIII. Secrets, rights, privacy | Pass | Pass. Rights and company are applied before anything is ranked or counted |

**Unratified proposals relied on**: `INV-05`, `INV-12`. They tighten existing rules. The owner ratifies them under `OD-CONSTITUTION`.

**Conflicts**: an existing test, `a_restatement_replaces_the_value_for_the_same_instant`, expects the behavior this feature must end. It encodes the defect, so the repair replaces it with the three questions of section 13.3 and the review must agree to that change.

## Project Structure

### Documentation (this feature)

```text
specs/005-institutional-memory/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md, tasks.md
├── contracts/memory.md
└── checklists/
```

### Source Code (repository root)

```text
backend/crates/services/qip-world-model/src/features.rs     # repaired: keeps every version
backend/crates/services/qip-world-model/src/graph.rs        # dated, sourced relations
backend/crates/services/qip-mesh/src/ports.rs, catalog.rs   # as-of reads, lineage, dataset versions
backend/crates/services/qip-entity-resolution/src/          # thresholds, undo, consequences
backend/crates/libs/qip-ai/src/memory/                      # the one memory
backend/crates/libs/qip-ai/src/retrieval.rs                 # spans, filters, fusion
backend/crates/tests/qip-acceptance/tests/memory_journeys.rs   # new
```

**Structure Decision**: everything needed exists in part. The work is to make one rule of time govern all of it, so it extends the crates that hold the data.

## What is reused, and how it changes

| Existing | Use here | Change |
|---|---|---|
| As-of ports in `qip-mesh` | Every historical read | A stated purpose; a refusal outside kept history |
| Feature store rule that refuses values not yet available | Study inputs | Keeps earlier versions instead of replacing them |
| Entity resolution: conflicting identifiers block a merge | Identity | Numeric thresholds; undo with consequences |
| Research, model and agency memories | One memory | Merged into `qip-ai`; promotion from repeated outcomes and bounded size are kept |
| Catalog and impact analysis | Lineage, dataset versions | A build without lineage fails |
| Evidence removal | Forgetting in memories and search | Extended |

## Integration order

1. The repair of the feature store (story 1). Nothing else may rely on history before it.
2. Joining time and definitions for study (story 2), lineage (story 3).
3. Identity (story 4), then memory (story 5) and search (story 6).

## Observability

Questions by purpose and refusal, time to answer, share answered from the full record, leaks caught, jobs refused for missing lineage, merges and undos, memories written, refused and weakened, search recall by kind of question, results withheld by company. Alerts: an as-of answer that changed, a planted leak not caught, any result across companies.

## Migration, rollout and rollback

- **Repair first**: the store starts keeping versions. Values replaced before that day cannot be recovered from it; where the event record still has them, they are rebuilt, and the rest are marked *history incomplete*.
- **Off → shadow → enforce** for each reader: both answers are computed and differences listed. A difference caused by the old defect is expected and named.
- **Rollback**: readers return to the old path. Versions already kept stay.
- The three memories are copied with their sources. An entry without one is not carried over, and is counted.

## Complexity Tracking

| Added complexity | Why needed | Simpler alternative rejected because |
|---|---|---|
| Keeping every version in the working store | An earlier answer must stay true after a correction | A limit on history loses exactly the contested values; old versions move to the full record instead |
| Definitions as versioned data | A changed formula must not change old results | A code change alone rewrites the past |
