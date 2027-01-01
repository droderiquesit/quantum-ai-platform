# Implementation Plan: Learning from Real Outcomes

**Branch**: none (package `027-outcome-learning`) | **Date**: 2027-01-01 | **Spec**: [spec.md](./spec.md)

## Summary

Attribution, feedback, a self-model, a tournament, agent manifests, budgets and registries exist. This plan joins each decision with its outcome as known then, adds minimum samples and a count of tries, makes lessons candidates instead of changes, bounds the few values that adapt at once, and completes the contract and life of agents for 21 families.

## Technical Context

**Language/Version**: Rust 2024, toolchain 1.94.1

**Primary Dependencies**: workspace crates only. No new package

**Storage**: store port with a local implementation first (`SD-03`); the deployed store is open (`OD-STORE`)

**Testing**: `cargo test`; 300 closed decisions; planted random winners; planted instructions; one contract for each family

**Target Platform**: Linux container

**Project Type**: libraries in the central program

**Performance Goals**: daily loop, minutes. Targets, not measured

**Constraints**: no change without a gate; no paid outside model; no training run started by this feature

**Scale/Scope**: thousands of decisions a month, tens of agents a day

## Constitution Check

| Principle | Before design | After design |
|---|---|---|
| I. No live order | Pass | Pass. Outcomes are read; nothing here can be an order |
| II. Evidence | Pass | Pass. Shadow results are labelled as shadow |
| III. Refuse, fail closed | Pass | Pass. No contract, no run; no sample, no lesson |
| IV. Determinism | Pass | Pass. Attribution and samples are arithmetic; a model may only word the lesson |
| V. Reproducible | Pass | Pass. Outcome, lesson and gate records rebuild each change |
| VI. Boundaries | Pass | Pass. Extends learning and agent crates |
| VII. Tests that can fail | Pass | Pass. Each task names the break that must make its test fail |
| VIII. Secrets, rights, privacy | Pass | Pass. Synthetic data only; no secret in a record or log |

**Unratified proposals relied on**: `INV-08`, `INV-16`, proposals of the blueprint.

**Conflicts**: None.

## Project Structure

### Documentation (this feature)

```text
specs/027-outcome-learning/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md, tasks.md
├── contracts/learning.md
└── checklists/
```

### Source Code (repository root)

```text
backend/crates/services/qip-learning-engine/src/outcomes.rs    # new
backend/crates/services/qip-learning-engine/src/lessons.rs     # new
backend/crates/libs/qip-agents/src/                            # contracts and life
backend/crates/agents/qip-investment-agents/src/               # families that exist
frontend/portal/src/apps/learning/                             # new view
backend/crates/tests/qip-acceptance/tests/learning_journeys.rs # new
```

**Structure Decision**: one table of outcomes for all kinds of decision. A lesson is a proposal to `ALG-EVOLVE`, so there is one way to change behavior.

## What is reused, and how it changes

| Existing | Use here | Change |
|---|---|---|
| `attribution.rs`, `keyed_attribution.rs` | Explaining results | Chance as its own part; exact sum for all kinds |
| `feedback.rs` | What is fed back today | Ends in a lesson or a bounded value |
| `self_model.rs` | Known weaknesses | Reads accepted and refused lessons |
| `manifest.rs`, `budget.rs`, `runtime.rs`, `governance.rs` | Agents under contract | Helper limits, loop detection, 21 families |
| `cell_refusal_learning` tests | Learning from refusals | Error range and mark |

## Integration order

1. Outcomes (story 1), then causes (story 2), then lessons (story 3).
2. Agents (story 4) at any time.
3. The view (story 5) last.

## Observability

Open share, lessons by state, tries by idea, values at a bound, changes that kept their promise, agent cost by accepted result, ended runs, planted instructions caught. Alerts: a change without a gate record, a value at its bound, an agent at its budget three times.

## Migration, rollout and rollback

- **Off → shadow**: outcomes and lessons are written; today's feedback goes on and is compared.
- **Shadow → enforce**: feedback without bounds ends; it needs a signed bound or a gate.
- **Rollback**: adapted values return to their start. Records stay.

## Complexity Tracking

| Added complexity | Why needed | Simpler alternative rejected because |
|---|---|---|
| None | - | - |
