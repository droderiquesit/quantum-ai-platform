# Implementation Plan: Belief and Calibration

**Branch**: none (package `007-belief-and-calibration`) | **Date**: 2027-01-01 | **Spec**: [spec.md](./spec.md)

## Summary

Grades, dependence discounts, withdrawal of dependants, calibration and scoring exist, but in five places that do not share a record. This plan adds one claim record and one forecast record, feeds them from the existing parts, and lets correction travel along the lineage that `ALG-MEMORY` keeps.

## Technical Context

**Language/Version**: Rust 2024, toolchain 1.94.1

**Primary Dependencies**: workspace crates only. No new package

**Storage**: store port with a local implementation first (`SD-03`); the deployed store is open (`OD-STORE`)

**Testing**: `cargo test`; property tests for dependence and cycles; a replayed year with known outcomes; simulated causal data

**Target Platform**: Linux container

**Project Type**: libraries in existing programs

**Performance Goals**: a retraction reaches every dependent within one minute; reading a claim about 50 ms. Targets, not measured

**Constraints**: append-only; a wrong belief is never removed; no confidence typed by hand

**Scale/Scope**: thousands of claims and open forecasts

## Constitution Check

| Principle | Before design | After design |
|---|---|---|
| I. No live order | Pass | Pass. A claim authorizes nothing |
| II. Evidence | Pass | Pass. Shadow results are labelled as shadow |
| III. Refuse, fail closed | Pass | Pass. Missing evidence, grade or record blocks |
| IV. Determinism | Pass | Pass. Grades, confidence and scores are arithmetic |
| V. Reproducible | Pass | Pass. Confidence is stored in parts and can be recomputed |
| VI. Boundaries | Pass | Pass. One new service crate; the kernel keeps composing it with the others |
| VII. Tests that can fail | Pass | Pass. Each task names the break that must make its test fail |
| VIII. Secrets, rights, privacy | Pass | Pass. Synthetic data only; no secret in a record or log |

**Unratified proposals relied on**: `INV-05` and `INV-10`. New rules. The owner ratifies them under `OD-CONSTITUTION`.

**Conflicts**: none

## Project Structure

### Documentation (this feature)

```text
specs/007-belief-and-calibration/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md, tasks.md
├── contracts/belief.md
└── checklists/
```

### Source Code (repository root)

```text
backend/crates/services/qip-belief/                  # new: claims, grades, confidence, forecasts, scores
backend/crates/libs/qip-evidence/src/fabric.rs       # dependence and reliability, reused
backend/crates/services/qip-reasoning-engine/src/contradiction.rs   # types of contradiction
backend/crates/services/qip-agency/src/causal.rs     # designs, intervals, refutations
backend/crates/runtime/qip-kernel/src/evidence_removal.rs   # correction downstream
backend/crates/tests/qip-acceptance/tests/belief_journeys.rs   # new
```

**Structure Decision**: one new crate, because none of the five existing places can own the record without reaching into another service. The existing parts keep their work and become callers. The market lattice keeps its own calibrator and sends finished forecasts and scores.

## What is reused, and how it changes

| Existing | Use here | Change |
|---|---|---|
| Evidence fabric and its removal | Dependence, reliability, withdrawal | Ten copies counted as one is proven there; results go to the record |
| `Calibrator`, conformal intervals | Calibration and intervals | By domain and author |
| Scoring in `qip-prediction` and `qip-learning-engine` | Forecast scores | One schedule, one dull alternative, one score each |
| Contradiction resolution | Typing | Five repairable types beside the real conflict |
| Two causal models | Effects | The agency version is kept as the base; the other calls it or stays as it is until its callers move |
| Chain code in `qip-storage/src/chain.rs` | The record | Unchanged |

## Integration order

1. The claim record with grades (story 1).
2. Confidence (story 2), then correction (story 3).
3. Forecasts and scores (story 4) after the record.
4. Contradictions (story 5) and causes (story 6), separately.

## Observability

Claims by state and grade, retractions and the time to reach the last dependent, forecasts open, due, scored and overdue, calibration error by domain with its sample size, contradictions open by age, effects recorded as unknown. Alerts: a dependent found after a minute, an overdue forecast, calibration error over 10 points.

## Migration, rollout and rollback

- **Off → shadow**: existing producers also write claims; nothing reads them for decisions.
- **Shadow → enforce**: proposals of class D2 and above need claims at the right grade, once a month of shadow shows which producers lack evidence.
- **Rollback**: the requirement is switched off; the record remains.
- Existing beliefs are imported with the grade their stored evidence supports, usually lower than hoped.

## Complexity Tracking

| Added complexity | Why needed | Simpler alternative rejected because |
|---|---|---|
| A single record beside five working parts | Correction must find everything that rested on a source | Links between five stores break whenever one changes |
