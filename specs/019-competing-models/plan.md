# Implementation Plan: Competing Models and Collective Judgment

**Branch**: none (package `019-competing-models`) | **Date**: 2027-01-01 | **Spec**: [spec.md](./spec.md)

## Summary

The repository has a model tournament with a scoreboard, an internal forecast market with synthetic money, a population of world models with arbitration, and redundancy control. This plan adds sealed answers, weights that count copies once, the spread as part of every answer, and the sealed test against the best single rival.

## Technical Context

**Language/Version**: Rust 2024, toolchain 1.94.1

**Primary Dependencies**: workspace crates only. No new package

**Storage**: store port with a local implementation first (`SD-03`); the deployed store is open (`OD-STORE`)

**Testing**: `cargo test`; 200 settled past questions; planted copies, early reader and weak corrector

**Target Platform**: Linux container

**Project Type**: libraries in the central program

**Performance Goals**: thousands of questions a day, up to 20 rivals each. Targets, not measured

**Constraints**: no sealed evaluation set is readable here; no new outside model

**Scale/Scope**: about 20 kinds of question at first

## Constitution Check

| Principle | Before design | After design |
|---|---|---|
| I. No live order | Pass | Pass. Beliefs only; nothing here can be an order |
| II. Evidence | Pass | Pass. Shadow results are labelled as shadow |
| III. Refuse, fail closed | Pass | Pass. No settlement rule, no round |
| IV. Determinism | Pass | Pass. Scores and weights are formulas on records |
| V. Reproducible | Pass | Pass. Sealed answers, digests and weights rebuild each result |
| VI. Boundaries | Pass | Pass. Extends one service; the kernel still composes |
| VII. Tests that can fail | Pass | Pass. Each task names the break that must make its test fail |
| VIII. Secrets, rights, privacy | Pass | Pass. Synthetic data only; no secret in a record or log |

**Unratified proposals relied on**: `INV-05`, `INV-06`, proposals of the blueprint.

**Conflicts**: None.

## Project Structure

### Documentation (this feature)

```text
specs/019-competing-models/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md, tasks.md
├── contracts/tournament.md
└── checklists/
```

### Source Code (repository root)

```text
backend/crates/services/qip-learning-engine/src/tournament.rs       # rounds, sealing, weights
backend/crates/services/qip-learning-engine/src/forecast_market.rs  # marginal contribution
backend/crates/services/qip-world-model/src/federation.rs           # competing world models
backend/crates/tests/qip-acceptance/tests/tournament_journeys.rs    # new
```

**Structure Decision**: one engine for all rounds. World models are rivals like the others. The forecast market stays one way to pay contribution and is compared with a direct leave-one-out.

## What is reused, and how it changes

| Existing | Use here | Change |
|---|---|---|
| `tournament.rs` scoreboard | Scores by rival and horizon | Sealing before reveal; corrected outcomes |
| `forecast_market.rs` | Paying contribution | Copies share one weight |
| `federation.rs`, `lattice.rs` | Competing world models and horizons | Spread and objection leave with the answer |
| `self_model.rs` | What the platform knows of its own reliability | Reads the new weights |

## Integration order

1. Sealing (story 1), then scores (story 2).
2. Weights (story 3), then spread and disputes (story 4).
3. The comparison (story 5) last.

## Observability

Rounds open and settled, late answers, effective opinions, weight by rival, spread against error, cost of a round, group against best member. Alerts: effective opinions near one where a challenge is required; a rival that sealed after a reveal.

## Migration, rollout and rollback

- **Off → shadow**: sealed rounds run beside today's scoreboard; differences are reported.
- **Shadow → enforce**: new weights are used for beliefs, then shown in decisions.
- **Rollback**: today's weights. Sealed answers stay.

## Complexity Tracking

| Added complexity | Why needed | Simpler alternative rejected because |
|---|---|---|
| None | - | - |
