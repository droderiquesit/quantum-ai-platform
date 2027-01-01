# Implementation Plan: Markets, Hedging and Goods

**Branch**: none (package `024-markets-and-hedging`) | **Date**: 2027-01-01 | **Spec**: [spec.md](./spec.md)

## Summary

The repository has event-market pricing and resolution, a hedge search, resale of goods, derivative permissions and simulated market creation. This plan adds one record per market with its state, refusal of unclear event rules, personal limits that only tighten, exposure of the whole enterprise, and honest lots.

## Technical Context

**Language/Version**: Rust 2024, toolchain 1.94.1

**Primary Dependencies**: workspace crates only. No new package

**Storage**: store port with a local implementation first (`SD-03`); the deployed store is open (`OD-STORE`)

**Testing**: `cargo test`; 50 settled contracts; one planted risk in three places; a lot computed by hand

**Target Platform**: Linux container

**Project Type**: libraries in central programs

**Performance Goals**: daily exposure; seconds for a valuation. Targets, not measured

**Constraints**: no real order, purchase, listing or offer; sports studied only

**Scale/Scope**: tens of markets, hundreds of contracts and lots

## Constitution Check

| Principle | Before design | After design |
|---|---|---|
| I. No live order | Pass | Pass. Proposals and simulations only |
| II. Evidence | Pass | Pass. Shadow results are labelled as shadow |
| III. Refuse, fail closed | Pass | Pass. Missing fact or legal answer: study only |
| IV. Determinism | Pass | Pass. Values are exact sums on stated outcomes |
| V. Reproducible | Pass | Pass. Text, prices and exposures used are kept with each result |
| VI. Boundaries | Pass | Pass. Extends existing services; nothing new under `apps` |
| VII. Tests that can fail | Pass | Pass. Each task names the break that must make its test fail |
| VIII. Secrets, rights, privacy | Pass | Pass. Synthetic data only; no secret in a record or log |

**Unratified proposals relied on**: None beyond those in force.

**Conflicts**: None.

## Project Structure

### Documentation (this feature)

```text
specs/024-markets-and-hedging/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md, tasks.md
├── contracts/markets.md
└── checklists/
```

### Source Code (repository root)

```text
backend/crates/services/qip-prediction/src/          # events
backend/crates/services/qip-portfolio-engine/src/exposure.rs  # new, whole enterprise
backend/crates/libs/qip-risk/src/hedge_search.rs     # protection
backend/crates/libs/qip-financial/src/               # market records, goods
backend/crates/services/qip-execution-engine/src/market_creation.rs  # designs
backend/crates/tests/qip-acceptance/tests/market_journeys.rs  # new
```

**Structure Decision**: five small extensions instead of a new engine. The hedge function reads exposures and writes proposals, so it can be tested apart from strategies.

## What is reused, and how it changes

| Existing | Use here | Change |
|---|---|---|
| `asset_class.rs`, `catalogue.rs`, `derivative_permissions.rs` | Classes and permissions | One record with state and missing facts |
| `resolution.rs`, `oracle.rs`, `cross.rs`, `belief.rs` | Event contracts | Unclear text refuses; one position for each event |
| `hedge_search.rs`, `hedge.rs` | Finding protection | Exposure of everything; stress cost; effectiveness |
| `commerce_resale.rs`, `inventory.rs`, `physical.rs` | Goods | Days, returns, write-down date |
| `market_creation.rs` | New markets, simulated venue only | Hostile traders and a legal answer |

## Integration order

1. Market records (story 1) first.
2. Events (story 2), exposure and hedges (story 3), goods (story 4) side by side.
3. Creation (story 5) last.

## Observability

Markets by state and missing fact, contracts refused for their text, largest shared exposures, hedge cost and effectiveness, lots by age, requests to raise a limit. Alerts: a hedge below the agreed share, a lot past its date.

## Migration, rollout and rollback

- **Off → shadow**: records are built for markets in use today; missing facts are listed.
- **Shadow → enforce**: a market without a complete record stops at study.
- **Rollback**: records stay; only the refusal is turned off.

## Complexity Tracking

| Added complexity | Why needed | Simpler alternative rejected because |
|---|---|---|
| None | - | - |
