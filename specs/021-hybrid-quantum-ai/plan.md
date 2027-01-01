# Implementation Plan: One Laboratory for AI and Quantum Methods

**Branch**: none (package `021-hybrid-quantum-ai`) | **Date**: 2027-01-01 | **Spec**: [spec.md](./spec.md)

## Summary

A provider port, a gateway that never waits, a register of solvers, a circuit simulator, an optimizer, rules for benchmarks and a list of machine-learning experiments exist in the repository. This plan gives all methods one problem file, adds the four labels everywhere, adds strong baselines and independent repeats, prepares an isolated image for Google's tools behind `OD-LANGS`, and learns which method suits which problem.

## Technical Context

**Language/Version**: Rust 2024, toolchain 1.94.1; Python in one laboratory image only if `OD-LANGS` allows it

**Primary Dependencies**: workspace crates. Cirq 1.8.0, qsimcirq 0.22.1 and OpenFermion would live in the laboratory image, pinned, behind `OD-LANGS`; TensorFlow Quantum 0.7.6 needs its own image, because it pins Cirq 1.5.0

**Storage**: store port with a local implementation first (`SD-03`); the deployed store is open (`OD-STORE`)

**Testing**: `cargo test`; small problems with known best answers; planted weak baseline, missing label, failed step

**Target Platform**: Linux container

**Project Type**: libraries and a laboratory job

**Performance Goals**: tens of jobs a day, small instances. Targets, not measured

**Constraints**: no hardware job, no spending, no secret or customer data

**Scale/Scope**: a few kinds of problem: allocation, sampling, kernels, small chemistry

## Constitution Check

| Principle | Before design | After design |
|---|---|---|
| I. No live order | Pass | Pass. Laboratory only; no result can be an order |
| II. Evidence | Pass | Pass. Shadow results are labelled as shadow |
| III. Refuse, fail closed | Pass | Pass. No label, no record; no access, no hardware |
| IV. Determinism | Pass | Pass. Verdict rules are fixed before the runs |
| V. Reproducible | Pass | Pass. Problem digest, versions and seed repeat each run |
| VI. Boundaries | Pass | Pass. Extends the quantum crates; the kernel reads only classical answers unless `OD-QUANTUM` keeps today's path |
| VII. Tests that can fail | Pass | Pass. Each task names the break that must make its test fail |
| VIII. Secrets, rights, privacy | Pass | Pass. Synthetic data only; no secret in a record or log |

**Unratified proposals relied on**: `INV-14`, `INV-19`, proposals of the blueprint. ADR 0006 (always a classical baseline) is in force.

**Conflicts**: Python beside Rust departs from ADR 0001 and waits for `OD-LANGS`.

## Project Structure

### Documentation (this feature)

```text
specs/021-hybrid-quantum-ai/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md, tasks.md
├── contracts/hybrid.md
└── checklists/
```

### Source Code (repository root)

```text
backend/crates/libs/qip-quantum/src/                 # problem, label, solvers
backend/crates/services/qip-quantum-profit/src/      # verdicts, method records
backend/images/quantum-lab/                          # new, only after OD-LANGS
backend/crates/tests/qip-acceptance/tests/quantum_lab_journeys.rs   # new
```

**Structure Decision**: the orchestrator is a module of `qip-quantum-profit` that calls solvers through the existing gateway. Google's tools sit behind a file exchange, so the core never links Python.

## What is reused, and how it changes

| Existing | Use here | Change |
|---|---|---|
| `gateway.rs`, `registry.rs`, `solver.rs` | Running methods with a fallback | One problem digest; deadline returns the classical answer |
| `benchmark.rs` in both crates | Honest comparison | Equal total cost, tuned baseline, repeat by another |
| `statevector.rs`, `qaoa.rs` | Simulation in tree | The label *quantum simulation* |
| `foundry.rs`, `qml.rs` | Kinds of problem and experiments | Each has a baseline and a place for results |
| `provider.rs` | Port to an outside quantum service | Google's service as a refused provider until access |

## Integration order

1. Problem and labels (stories 1 and 2).
2. Comparison (story 3), then learning (story 4).
3. The isolation test (story 5) at any time. The image waits for `OD-LANGS`.

## Observability

Jobs by label, unfinished quantum steps, cost by method, verdicts, repeats that failed, refused hardware requests. Alerts: a result without a label, a path outside the laboratory that calls a quantum part.

## Migration, rollout and rollback

- **Off → shadow**: existing runs get labels; missing conditions are reported.
- **Shadow → enforce**: unlabelled results are refused.
- **Rollback**: labels stay; only the refusal is turned off.

## Complexity Tracking

| Added complexity | Why needed | Simpler alternative rejected because |
|---|---|---|
| A second language in one image | Google's quantum tools exist only there | Rewriting them in Rust would be slower to build and harder to trust |
