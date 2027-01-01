# Implementation Plan: Opportunity and Allocation

**Branch**: none (package `010-opportunity-and-allocation`) | **Date**: 2027-01-01 | **Spec**: [spec.md](./spec.md)

## Summary

A ranking by value net of analysis cost, an exact solver with a classical baseline, and a cost ledger that bills what ran already exist, all for market decisions. This plan adds a record for any kind of opportunity, an allocator across real uses of money that lists its rivals, and attribution of bills to what they served.

## Technical Context

**Language/Version**: Rust 2024, toolchain 1.94.1

**Primary Dependencies**: workspace crates only. No new package

**Storage**: store port with a local implementation first (`SD-03`); the deployed store is open (`OD-STORE`)

**Testing**: `cargo test`; the published tables as fixtures; full listing against the solver on random small problems

**Target Platform**: Linux container

**Project Type**: libraries in existing programs

**Performance Goals**: twenty candidates solved within seconds; a month of bills attributed within minutes. Targets, not measured

**Constraints**: money in exact decimals; no owner setting guessed; no billing account connected in this phase

**Scale/Scope**: tens of opportunities a day; one allocation run a month and on demand

## Constitution Check

| Principle | Before design | After design |
|---|---|---|
| I. No live order | Pass | Pass. Proposals only; paper trading allocation is untouched |
| II. Evidence | Pass | Pass. Shadow results are labelled as shadow |
| III. Refuse, fail closed | Pass | Pass. A missing setting blocks what depends on it |
| IV. Determinism | Pass | Pass. Ranking, solving and attribution are arithmetic |
| V. Reproducible | Pass | Pass. Each run is stored with its inputs and can be solved again |
| VI. Boundaries | Pass | Pass. No new service; three existing crates are extended and the kernel joins them |
| VII. Tests that can fail | Pass | Pass. Each task names the break that must make its test fail |
| VIII. Secrets, rights, privacy | Pass | Pass. Synthetic data only; no secret in a record or log |

**Unratified proposals relied on**: `INV-13`. A new rule. The owner ratifies it under `OD-CONSTITUTION`.

**Conflicts**: the component text says thirty classes, the chapter forty. The later chapter explains the difference, and the specification follows it.

## Project Structure

### Documentation (this feature)

```text
specs/010-opportunity-and-allocation/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md, tasks.md
├── contracts/allocation.md
└── checklists/
```

### Source Code (repository root)

```text
backend/crates/services/qip-opportunity-engine/src/record.rs   # new: opportunity, criteria, classes, refusals
backend/crates/services/qip-capital/src/uses.rs                # new: allocation across uses, rivals, prices of limits
backend/crates/services/qip-money-engine/src/spend.rs          # new: cost owners, invoices, forecast, value
backend/crates/services/qip-cost-router/src/ledger.rs          # wider attribution keys
backend/crates/tests/qip-acceptance/tests/allocation_journeys.rs   # new
```

**Structure Decision**: the allocator for real uses sits beside the one for paper strategies in `qip-capital`, as a separate type that cannot take a strategy as input. Both solve under limits, but mixing paper and real money in one run would be a defect.

## What is reused, and how it changes

| Existing | Use here | Change |
|---|---|---|
| Net-value ranking with a visible count of what was suppressed | Ranking | Sixteen criteria, doing nothing, kept refusals |
| `CapitalAllocator` with joint limits | Pattern only | A separate allocator; the existing one is unchanged |
| Exact and heuristic solvers in `qip-optimization-engine` | Solving | Full listing for small problems; remaining gap reported |
| `ComputeLedger` and `CostReport` | Cost by decision and region | Question, capability, company, obligation |
| `CostMeasurement` in `qip-money-engine` | Measured, estimated or unknown cost | Used for every line |

## Integration order

1. The record (story 1), then allocation (story 3).
2. Cost owners (story 4) at any time.
3. Re-scoring (story 2) and the quarterly review (story 5) once records exist.

## Observability

Opportunities by state and reason, age of open ones, allocation runs with gap and near-ties, share of cost without an owner, forecast error, invoice differences, refusals due for re-scoring. Alerts: unattributed cost above 5%, forecast above the ceiling, an invoice difference above 2%.

## Migration, rollout and rollback

- **Off → shadow**: today's market opportunities are also written as records; rankings are compared and nothing changes.
- **Shadow → enforce**: proposals of class D2 and above need an allocation run, once the owner has set the parameters.
- **Rollback**: the requirement is switched off; records remain.

## Complexity Tracking

| Added complexity | Why needed | Simpler alternative rejected because |
|---|---|---|
| Two allocators in one crate | Paper strategies and real commitments have different units and owners | One general allocator would accept either by mistake |
