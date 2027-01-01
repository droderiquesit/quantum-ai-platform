# Implementation Plan: Opportunities with Many Legs

**Branch**: none (package `023-multi-leg-opportunities`) | **Date**: 2027-01-01 | **Spec**: [spec.md](./spec.md)

## Summary

Much exists: a graph by instrument and venue, search in log space confirmed in exact arithmetic, nine cost deductions, plans, legs, a multi-leg order type and a peer saga with reserve, fire, fill and unwind. This plan adds age and proofs on edges, value over all partial states with dependence, a stored action for each of them, and money that must already be in place.

## Technical Context

**Language/Version**: Rust 2024, toolchain 1.94.1

**Primary Dependencies**: workspace crates only. No new package

**Storage**: store port with a local implementation first (`SD-03`); the deployed store is open (`OD-STORE`)

**Testing**: `cargo test`; an eight-leg plan by enumeration; a million random courses; a link cut at each step

**Target Platform**: Linux container

**Project Type**: libraries in the edge node and execution service

**Performance Goals**: 5 ms for a search in a region. Target, not measured

**Constraints**: simulated venues only; no transfer of money

**Scale/Scope**: thousands of edges, plans of 2 to 20 legs

## Constitution Check

| Principle | Before design | After design |
|---|---|---|
| I. No live order | Pass | Pass. Plans end in simulated orders that need a permit of `ALG-EXECUTE` |
| II. Evidence | Pass | Pass. Shadow results are labelled as shadow |
| III. Refuse, fail closed | Pass | Pass. Stale edge, missing proof or missing exit: no plan |
| IV. Determinism | Pass | Pass. Value and exits are exact arithmetic on stated probabilities |
| V. Reproducible | Pass | Pass. Graph snapshot, plan and messages replay the course |
| VI. Boundaries | Pass | Pass. Extends the arbitrage and edge crates and the peer protocol |
| VII. Tests that can fail | Pass | Pass. Each task names the break that must make its test fail |
| VIII. Secrets, rights, privacy | Pass | Pass. Synthetic data only; no secret in a record or log |

**Unratified proposals relied on**: `INV-18`, a proposal of the blueprint.

**Conflicts**: None.

## Project Structure

### Documentation (this feature)

```text
specs/023-multi-leg-opportunities/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md, tasks.md
├── contracts/plans.md
└── checklists/
```

### Source Code (repository root)

```text
backend/crates/edge/qip-arbitrage/src/              # graph, search, value, plan
backend/crates/services/qip-execution-engine/src/multileg.rs   # stored actions
backend/crates/edge/qip-peer-link/src/saga.rs       # two regions
backend/crates/services/qip-treasury/src/funding.rs # money in place
backend/crates/tests/qip-acceptance/tests/plan_journeys.rs     # new
```

**Structure Decision**: one plan type for all kinds of opportunity. The leader's region computes the exits; each region stores the ones it may need.

## What is reused, and how it changes

| Existing | Use here | Change |
|---|---|---|
| `graph.rs`, `search.rs` | Finding cycles and paths | Age limit, proof of equality, paths that do not return to the start |
| `netedge.rs`, `pricing.rs` | Costs | Probabilities and dependence between legs |
| `plan.rs`, `legs.rs` | Order of legs | Action and bound by partial state |
| `multileg.rs` | Legs that belong together | Completes, unwinds, hedges or holds as stored |
| `saga.rs`, `qip-peer` | Two regions | Value and exits travel with the plan |
| `funding.rs`, `collateral.rs` | Money and collateral | Only what is in place counts |

## Integration order

1. Graph (story 1), then value (story 2), then exits (story 3).
2. Regions (story 4) after exits. Learning (story 5) last.

## Observability

Edges by age, paths found and refused by reason, plans by legs, fills by leg, exits used by kind, loss against reserve, expected against realized by part. Alerts: loss above reserve, a partial state without an action, a plan kept open past its deadline.

## Migration, rollout and rollback

- **Off → shadow**: plans are computed beside today's two-sided ones, and differences are recorded.
- **Shadow → enforce**: simulated plans need exits for all states. Larger numbers of legs are opened step by step.
- **Rollback**: today's plans. Open plans finish by their stored actions.

## Complexity Tracking

| Added complexity | Why needed | Simpler alternative rejected because |
|---|---|---|
| None | - | - |
