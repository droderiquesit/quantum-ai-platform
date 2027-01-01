# Implementation Plan: Research Laboratory

**Branch**: none (package `008-research-laboratory`) | **Date**: 2027-01-01 | **Spec**: [spec.md](./spec.md)

## Summary

The repository already refuses data known before a hypothesis, limits trials, reruns simulations byte for byte and computes a classical baseline beside every quantum one. Missing are the lock on a registration, a durable place for failures, an isolated place to run, a blind challenger from another provider, labels on simulations and an honest cost comparison. This plan adds those.

## Technical Context

**Language/Version**: Rust 2024, toolchain 1.94.1

**Primary Dependencies**: workspace crates only. No new package

**Storage**: store port with a local implementation first (`SD-03`); the deployed store is open (`OD-STORE`)

**Testing**: `cargo test`; planted flaws and planted early looks; closed-form cases; the published example of 792 choices

**Target Platform**: Linux container

**Project Type**: libraries and jobs in existing programs

**Performance Goals**: a challenge within 10 minutes; 100,000 paths in seconds to minutes. Targets, not measured

**Constraints**: no network or secrets in an experiment; seeds recorded; no quantum hardware

**Scale/Scope**: 1 to 20 experiments at once; a few quantum studies a month

## Constitution Check

| Principle | Before design | After design |
|---|---|---|
| I. No live order | Pass | Pass. The laboratory has no path to an order |
| II. Evidence | Pass | Pass. Shadow results are labelled as shadow |
| III. Refuse, fail closed | Pass | Pass. No lock, no data; no challenger, no decision |
| IV. Determinism | Pass | Pass. Statistics, locks and labels are rules; only the challenger's argument comes from a model |
| V. Reproducible | Pass | Pass. Every experiment and simulation is rerun from its record |
| VI. Boundaries | Pass | Pass. One new service crate for the register |
| VII. Tests that can fail | Pass | Pass. Each task names the break that must make its test fail |
| VIII. Secrets, rights, privacy | Pass | Pass. Synthetic data only; no secret in a record or log |

**Unratified proposals relied on**: `INV-14`. A new rule. The owner ratifies it under `OD-CONSTITUTION`.

**Conflicts**: the blueprint keeps quantum methods out of running decisions; today's cycle runs one beside a classical baseline (ADR 0006). Both agree that the classical result must exist. Moving it is the owner's (`OD-QUANTUM`).

## Project Structure

### Documentation (this feature)

```text
specs/008-research-laboratory/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md, tasks.md
├── contracts/laboratory.md
└── checklists/
```

### Source Code (repository root)

```text
backend/crates/services/qip-laboratory/              # new: register, lock, results, replications, proposals
backend/crates/services/qip-reasoning-engine/src/redteam.rs   # challenge
backend/crates/services/qip-simulation-engine/src/   # labels, thresholds, ranked inputs
backend/crates/libs/qip-quantum/src/                 # noise, cost, verdict
backend/crates/services/qip-expansion/src/           # capability proposals
backend/crates/runtime/qip-kernel/src/compute_routing.rs   # classical answer governs
backend/crates/tests/qip-acceptance/tests/laboratory_journeys.rs   # new
```

**Structure Decision**: the register is a new crate, because strategy trials, falsification and evolution each keep a partial one and none may depend on the others. Those keep their counters and register through it.

## What is reused, and how it changes

| Existing | Use here | Change |
|---|---|---|
| `Falsifier`, `HeldOut` and trial ledger | Refusing data known too early; budgets for trials | Become the unlock check of the register |
| Deterministic red-team checks | First layer of challenge | Stop deciding; record severity and what would vindicate them |
| Monte Carlo, conditions and harness | Simulation runs | Labels, thresholds, ranked inputs, closed-form checks |
| `SolverBenchmark` and state vector | Quantum comparison | Noise, equal cost, 20 instances, fixed kinds of verdict |
| `ExpansionDesk` and capability packs | Proposals | Decision gaps as input; a proposal for removal after two quarters |
| `qip-quantum-profit` benchmark (no production users) | Cost and sampling criteria | Its rules move to `qip-quantum`; what stays unused is listed in the audit |

## Integration order

1. The register (story 1), then the isolated runner.
2. Challenge (story 2) at any time after the model gateway.
3. Simulation labels (story 3).
4. Quantum (story 4) and discovery (story 5), separately.

## Observability

Experiments by state, locks and refused changes, early data requests, null results as a share, replications due, challenges and the share that changed something, planted flaws found, simulations by label, quantum verdicts. Alerts: an attempt to delete a result, a challenge older than an hour, a year in which more than half succeed.

## Migration, rollout and rollback

- **Off → shadow**: experiments and strategy trials also register; locks are checked and only reported.
- **Shadow → enforce**: no data without a lock. The challenger's objections replace the red team's veto only when a decision of class D2 or above requires a recorded answer to each, so nothing that is stopped today passes unanswered.
- **Rollback**: the lock returns to reporting; the red team's veto returns.

## Complexity Tracking

| Added complexity | Why needed | Simpler alternative rejected because |
|---|---|---|
| The challenger is another provider | Errors shared by author and reviewer are invisible to both | A second call to the same model |
| Isolated runner | Code written by a model may do anything | Reading the code first |
