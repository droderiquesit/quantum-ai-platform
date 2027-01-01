# Implementation Plan: Company Acquisition

**Branch**: none (package `011-company-acquisition`) | **Date**: 2027-01-01 | **Spec**: [spec.md](./spec.md)

## Summary

A working deal calculator exists: verified earnings, lending rules with expiry dates, one refusal for each broken rule, and a command to run it. This plan widens it to an earnings bridge with evidence, ceilings for several structures, and stresses, and adds what is absent: the deal record, a sealed document room, parties with screening, and the search.

## Technical Context

**Language/Version**: Rust 2024, toolchain 1.94.1

**Primary Dependencies**: workspace crates only. No new package

**Storage**: store port with a local implementation first (`SD-03`); the deployed store is open (`OD-STORE`)

**Testing**: `cargo test`; the published deal as a fixture; synthetic documents and listings; property tests that sources equal uses

**Target Platform**: Linux container

**Project Type**: libraries, and commands in the existing CLI

**Performance Goals**: one valuation with all structures within seconds; a room of thousands of documents. Targets, not measured

**Constraints**: exact decimals; no real company's data; no listing site read automatically; nothing sent

**Scale/Scope**: hundreds of listings a week, tens of deals, thousands of documents for each

## Constitution Check

| Principle | Before design | After design |
|---|---|---|
| I. No live order | Pass | Pass. No signing, paying or sending exists here |
| II. Evidence | Pass | Pass. Shadow results are labelled as shadow |
| III. Refuse, fail closed | Pass | Pass. No document, no add-back; no evidence, no stage; two results that differ show none |
| IV. Determinism | Pass | Pass. Value, structures and stresses are arithmetic; a model may only point to a passage |
| V. Reproducible | Pass | Pass. Each valuation is stored with its evidence version and recomputed from it |
| VI. Boundaries | Pass | Pass. One new service crate for deals; value stays in `qip-private-markets` |
| VII. Tests that can fail | Pass | Pass. Each task names the break that must make its test fail |
| VIII. Secrets, rights, privacy | Pass | Pass. Each deal has its own key and access list; no model outside reads documents before `OD-MODELS` |

**Unratified proposals relied on**: `INV-12` is applied to deals. The owner ratifies it under `OD-CONSTITUTION`.

**Conflicts**: none. The blueprint's loan program figures date from December 2026 and are treated as expiring data.

## Project Structure

### Documentation (this feature)

```text
specs/011-company-acquisition/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md, tasks.md
├── contracts/deal.md
└── checklists/
```

### Source Code (repository root)

```text
backend/crates/services/qip-private-markets/src/     # earnings bridge, ceilings, structures, stresses
backend/crates/services/qip-deals/                   # new: deal, stages, search, room, findings, parties, brief
backend/crates/apps/qip-cli/src/deal.rs              # the existing command, extended
backend/crates/tests/qip-acceptance/tests/acquisition_journeys.rs   # new
```

**Structure Decision**: arithmetic and cases stay apart. `qip-private-markets` knows numbers and no documents; `qip-deals` knows documents, people and stages and no formula. The command joins them today, the kernel later.

## What is reused, and how it changes

| Existing | Use here | Change |
|---|---|---|
| `Deal::screen`, `verified_earnings`, `LendingRules`, `Policy` | Ceiling for two limits, loan rules with dates | Evidence for each line, every limit, several structures |
| `monthly_payment` | Debt schedules | Seller notes, standby, balloons |
| `qip deal` command | A person can run it today | Output adds binding limit, stresses and guarantees |
| Monte Carlo of `qip-simulation-engine` | The published simulation | Called with the deal's model and a recorded start |
| Source rights and quarantine (`ALG-EVIDENCE`) | Documents and listings | One compartment for each deal |
| Entity matching in `qip-entity-resolution` | Merging listings and parties | Financial fingerprint |

## Integration order

1. Earnings and ceiling (story 1), then structures and stresses (story 2).
2. Deals and search (story 3) beside it.
3. The sealed room (story 4) once deletion and rights exist; parties (story 5) beside it.
4. The brief (story 6) last.

## Observability

Deals by stage and age, refusals by reason, share of qualified candidates the owner found useful, findings by severity and state, refused reads across deals, stale listings, screenings due. Alerts: a read across deals, an offer above the ceiling, a loan rule past its date.

## Migration, rollout and rollback

- **Extension**: the existing command keeps its inputs and results; new output is added. Its fixtures pass unchanged.
- **Off → on**: the search and room start with synthetic deals. A real deal needs the owner's mandate and decisions on models and outreach.
- **Rollback**: the command returns to its present form; deal records remain readable.

## Complexity Tracking

| Added complexity | Why needed | Simpler alternative rejected because |
|---|---|---|
| A new service crate | No existing service handles documents, stages or parties | Putting them in `qip-private-markets` would mix confidential files with pure arithmetic |
| Two calculations of the ceiling | An error here costs millions | One calculation with more tests repeats its author's mistake |
