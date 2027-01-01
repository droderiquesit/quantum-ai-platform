# Implementation Plan: Environments and Independent Execution Control

**Branch**: none (package `022-execution-control`) | **Date**: 2027-01-01 | **Spec**: [spec.md](./spec.md)

## Summary

The code already has simulated venues, an adapter contract, an order manager, a risk gate inside the cell, independent trade records, settlement terms, legal eligibility as its own dimension and three layers that refuse live trading. This plan adds one environment label with walls, the five-key decision that always answers no today, a risk check in a separate program for simulated orders, an order life that survives silence, and four compared views of positions.

## Technical Context

**Language/Version**: Rust 2024, toolchain 1.94.1

**Primary Dependencies**: workspace crates only. No new package

**Storage**: store port with a local implementation first (`SD-03`); the deployed store is open (`OD-STORE`)

**Testing**: `cargo test`; simulated venues that stay silent, repeat and lie; a million random failure sequences; every combination of keys

**Target Platform**: Linux container

**Project Type**: libraries and one new program for the simulated environments

**Performance Goals**: 1 ms for a check on the millisecond path. Target, not measured

**Constraints**: **no real venue, bank or custodian in any form**; the order-entry adapter keeps its present refusals; no file that holds a real address or credential

**Scale/Scope**: a handful of simulated venues

## Constitution Check

| Principle | Before design | After design |
|---|---|---|
| I. No live order | Pass | Pass. No task adds a route, identity, credential or constructor for a real order. The three layers are unchanged, and their tests are part of every proof here |
| II. Evidence | Pass | Pass. Shadow results are labelled as shadow |
| III. Refuse, fail closed | Pass | Pass. Missing key, limit, price, place or label: refused |
| IV. Determinism | Pass | Pass. Fourteen fixed checks; no model is asked |
| V. Reproducible | Pass | Pass. Journal, permits and views rebuild each order |
| VI. Boundaries | Pass | Pass. The check is its own program; strategies cannot link it |
| VII. Tests that can fail | Pass | Pass. Each task names the break that must make its test fail |
| VIII. Secrets, rights, privacy | Pass | Pass. Synthetic data only; no secret in a record or log |

**Unratified proposals relied on**: `INV-04`, `INV-17`, `INV-21`, proposals of the blueprint. The rule in force is ADR 0003: no live order.

**Conflicts**: the blueprint now designs real execution; ADR 0003 and the constitution forbid building it. This plan follows the rule in force. The design stays a design until `OD-LIVE` and a new decision record.

## Project Structure

### Documentation (this feature)

```text
specs/022-execution-control/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md, tasks.md
├── contracts/control.md
└── checklists/
```

### Source Code (repository root)

```text
backend/crates/libs/qip-contracts/src/environment.rs    # new, the label
backend/crates/services/qip-risk-engine/src/keys.rs     # new, the five-key decision
backend/crates/apps/qip-riskd/                          # new, the separate check for simulated orders
backend/crates/services/qip-execution-engine/src/oms.rs # life of an order
backend/crates/services/qip-capital/src/ledger/views.rs # new, four views
backend/crates/tests/qip-acceptance/tests/execution_control_journeys.rs   # new
```

**Structure Decision**: prove all controls where nothing can be lost. The five-key decision has no way to record an activation, so its answer is no by construction.

## What is reused, and how it changes

| Existing | Use here | Change |
|---|---|---|
| Three layers that refuse live trading | The boundary | None. Their tests run with every task |
| `qip-edge/src/risk_gate.rs`, `pretrade.rs` | Rules of the check | The same rules computed again in a separate program from its own data |
| `oms.rs`, `dropcopy.rs` | Orders and independent records | The state *unknown*; one number for life |
| `qip-brokers` simulated exchange and adapter contract | Venues for tests | One conformance suite with every kind of error |
| `settlement.rs` in the edge and fabric crates | When money is usable | Feeds the four views |
| `qip-compliance/src/eligibility.rs`, `derivative_permissions.rs` | Legal answers | End date, adviser and place; default no |

## Integration order

1. Labels (story 1) and the key decision (story 2).
2. The separate check (story 3), then order life (story 4).
3. Positions (story 5) and law (story 6) beside them.

## Observability

Orders by state, *unknown* and their age, refusals by check, permits unused, differences by age, answers near their end, records refused for their environment. Alerts: an *unknown* over 60 seconds, a difference over a business day, any activation record (there must be none).

## Migration, rollout and rollback

- **Off → shadow**: labels are added and the separate check answers beside today's gate; differences are reported.
- **Shadow → enforce**: simulated orders need its permit as well as today's gate. Nothing is replaced.
- **Rollback**: the separate check returns to reporting. Today's gate never left. This way back exists only while no activity is activated; afterwards a fault in the check means no orders.

## Complexity Tracking

| Added complexity | Why needed | Simpler alternative rejected because |
|---|---|---|
| A separate program for the risk check | A strategy's program must not be able to change its judge | A module in the same program shares memory and release with what it judges |
