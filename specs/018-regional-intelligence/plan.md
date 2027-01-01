# Implementation Plan: Regional and Local Intelligence

**Branch**: none (package `018-regional-intelligence`) | **Date**: 2027-01-01 | **Spec**: [spec.md](./spec.md)

## Summary

Much of this runs already on simulated venues: a regional cell that works alone, signed envelopes, a degradation rule for each input, a peer protocol, sequence numbers and fencing. This plan adds the register of brains, one shared aging rule, the proof that all reservations together stay inside the limit, typed beliefs with an end, traffic order and time with its error.

## Technical Context

**Language/Version**: Rust 2024, toolchain 1.94.1

**Primary Dependencies**: workspace crates only. No new package

**Storage**: store port with a local implementation first (`SD-03`); the deployed store is open (`OD-STORE`)

**Testing**: `cargo test`; two simulated regions; random message orders; planted clock changes

**Target Platform**: Linux container

**Project Type**: libraries in the existing edge node and central programs

**Performance Goals**: 46 brains, 11 regions, one envelope per region every few minutes. Targets, not measured

**Constraints**: no venue order; the cell still has no constructor above paper trading; no cloud resource

**Scale/Scope**: two regions in tests; eleven by configuration

## Constitution Check

| Principle | Before design | After design |
|---|---|---|
| I. No live order | Pass | Pass. The cell's paper-only type is unchanged; envelopes for anything real carry zero |
| II. Evidence | Pass | Pass. Shadow results are labelled as shadow |
| III. Refuse, fail closed | Pass | Pass. No valid envelope, no new risk; no direct halt answer, stop |
| IV. Determinism | Pass | Pass. Aging is a table on a monotonic clock, not a judgment |
| V. Reproducible | Pass | Pass. Each decision names envelope, brain versions and weights |
| VI. Boundaries | Pass | Pass. The register is a service module; protocol types stay in libraries |
| VII. Tests that can fail | Pass | Pass. Each task names the break that must make its test fail |
| VIII. Secrets, rights, privacy | Pass | Pass. Synthetic data only; no secret in a record or log |

**Unratified proposals relied on**: `INV-18` to `INV-20`, proposals of the blueprint.

**Conflicts**: None.

## Project Structure

### Documentation (this feature)

```text
specs/018-regional-intelligence/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md, tasks.md
├── contracts/regions.md
└── checklists/
```

### Source Code (repository root)

```text
backend/crates/services/qip-mesh/src/brains.rs        # new, register of brains
backend/crates/edge/qip-edge/src/envelope.rs          # aging
backend/crates/services/qip-capital/src/envelope.rs   # issuing and the sum
backend/crates/libs/qip-peer/src/                     # beliefs and priorities
backend/crates/edge/qip-sequencing/src/clock.rs       # error of time
backend/crates/tests/qip-acceptance/tests/regional_journeys.rs   # new
```

**Structure Decision**: the cell is the regional node. Nothing is renamed. Local nodes are cells with one venue.

## What is reused, and how it changes

| Existing | Use here | Change |
|---|---|---|
| `qip-edge` cell with verified envelopes | The regional and local node | One aging table for all limits |
| `degradation.rs` | Work with missing inputs | Joined to the age of the envelope |
| `qip-capital/src/envelope.rs` | Issuing grants | Reserve the whole loss budget first; silence counts as used |
| `qip-peer`, `qip-peer-link` | Talking between regions | Typed beliefs and lessons; order of traffic |
| `clock.rs`, `tracker.rs`, `fencing.rs` | Time, order and single acting copy | Error on each time; *unknown order* |
| `qip-agents/src/registries.rs` | Registries of agents | The pattern for the register of brains |

## Integration order

1. Register of brains (story 1) and time (story 5) at once.
2. Envelopes (story 2), then the sum (story 3).
3. Exchange (story 4), then recovery (story 6).

## Observability

Age of each envelope, step of narrowing, reserved loss by region and in total, silent regions, refused envelopes, beliefs by age, halts and their delay, clock error, fence changes. Alerts: total above 90% of the limit, a region past 4 hours, two copies, a clock outside its bound.

## Migration, rollout and rollback

- **Off → shadow**: cells compute the new narrowing and record where it would differ from today.
- **Shadow → enforce**: the stricter of the two rules applies first; then the new one alone.
- **Rollback**: back to today's rule. Reservations are never lowered by a rollback.

## Complexity Tracking

| Added complexity | Why needed | Simpler alternative rejected because |
|---|---|---|
| None | - | - |
