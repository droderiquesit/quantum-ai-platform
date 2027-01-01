# Implementation Plan: Venture Studio

**Branch**: none (package `013-venture-studio`) | **Date**: 2027-01-01 | **Spec**: [spec.md](./spec.md)

## Summary

Nothing of this exists, and no venture runs. The feature is small: a record with stages, rules fixed beforehand, a model of unit economics and a daily check. It reuses locks from the laboratory and limited approvals from authority, and adds no way to spend or to contact anyone.

## Technical Context

**Language/Version**: Rust 2024, toolchain 1.94.1

**Primary Dependencies**: workspace crates only. No new package

**Storage**: store port with a local implementation first (`SD-03`); the deployed store is open (`OD-STORE`)

**Testing**: `cargo test`; the published venture as a fixture; a synthetic venture driven past each rule

**Target Platform**: Linux container

**Project Type**: a library in existing programs

**Performance Goals**: the daily check within a minute. Target, not measured

**Constraints**: no campaign, payment or message; exact decimals for money

**Scale/Scope**: a few ventures at a time

## Constitution Check

| Principle | Before design | After design |
|---|---|---|
| I. No live order | Pass | Pass. No order, payment or message path |
| II. Evidence | Pass | Pass. Shadow results are labelled as shadow |
| III. Refuse, fail closed | Pass | Pass. No rules, no money; a check that did not run stops releases |
| IV. Determinism | Pass | Pass. Rules and economics are arithmetic |
| V. Reproducible | Pass | Pass. Every stop can be shown from the records of that day |
| VI. Boundaries | Pass | Pass. One new service crate |
| VII. Tests that can fail | Pass | Pass. Each task names the break that must make its test fail |
| VIII. Secrets, rights, privacy | Pass | Pass. No card numbers; customers appear as references |

**Unratified proposals relied on**: none directly. `BR-09` on data rights applies.

**Conflicts**: none

## Project Structure

### Documentation (this feature)

```text
specs/013-venture-studio/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md, tasks.md
├── contracts/venture.md
└── checklists/
```

### Source Code (repository root)

```text
backend/crates/services/qip-venture/                 # new: venture, evidence, rules, economics, routes
backend/crates/tests/qip-acceptance/tests/venture_journeys.rs   # new
```

**Structure Decision**: one new crate. The studio has its own life cycle, and no existing service holds products or customers. Stop rules use the laboratory's lock, so that a rule and an experiment are fixed by the same act.

## What is reused, and how it changes

| Existing | Use here | Change |
|---|---|---|
| Lock of the experiment register (`ALG-LAB`) | Fixing rules before money | Used as it is |
| Envelopes (`ALG-AUTH`) | Tranches | One envelope for each tranche |
| Net value and comparison (`ALG-ALLOC`) | Six routes | Routes entered as opportunities |
| Calculation record (`ALG-INQUIRY`) | Unit economics | Each figure has its record |
| Delivery stops of the engineering engine | Pattern for a daily check that stops work | Idea only |

## Integration order

1. Record, rules and the daily stop (story 1).
2. Evidence and stages (story 2), economics (story 3).
3. Tranches (story 4) after envelopes exist; routes (story 5) after allocation.

## Observability

Ventures by stage, days since the last check, rules close to firing, spending after a stop, tranches open and used, demand evidence by rank. Alerts: a check that did not run, any spending more than a day after a stop.

## Migration, rollout and rollback

- None. The studio starts empty and with the switch off. The first real venture needs the owner's experimental bucket.
- **Rollback**: releases of money stop; records remain.

## Complexity Tracking

| Added complexity | Why needed | Simpler alternative rejected because |
|---|---|---|
| A new service crate | No existing service has products, customers and stages | The opportunity record ends where a venture begins |
