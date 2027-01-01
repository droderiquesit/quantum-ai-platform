# Implementation Plan: Investment Research on Paper

**Branch**: none (package `009-investment-research`) | **Date**: 2027-01-01 | **Spec**: [spec.md](./spec.md)

## Summary

This is the strongest part of the repository: trial counts that survive restarts, deflated scores, refusal of leaks, pessimistic simulated fills and refusal of live venues all exist with tests. This plan adds registration before the data is opened, verdicts that become claims, corporate actions, comparison with real prices, a wall proven from outside the research code, and the record of private funds.

## Technical Context

**Language/Version**: Rust 2024, toolchain 1.94.1

**Primary Dependencies**: workspace crates only. No new package

**Storage**: store port with a local implementation first (`SD-03`); the deployed store is open (`OD-STORE`)

**Testing**: `cargo test`; planted leaks; a replayed day; the published deflation, waterfall and fund tables

**Target Platform**: Linux container

**Project Type**: libraries in existing programs

**Performance Goals**: tens of tests a week, thousands of paper orders a day. Targets, not measured

**Constraints**: no order-taking host; every paper record marked; money in exact decimals

**Scale/Scope**: eighteen strategy families; a handful of funds

## Constitution Check

| Principle | Before design | After design |
|---|---|---|
| I. No live order | Pass | Pass. The wall gets an outside proof; none of the three existing layers changes |
| II. Evidence | Pass | Pass. Shadow results are labelled as shadow |
| III. Refuse, fail closed | Pass | Pass. No registration, no run; no price, a frozen book |
| IV. Determinism | Pass | Pass. Verdicts are arithmetic on registered rules |
| V. Reproducible | Pass | Pass. A test is rerun from its registration, data versions and code version |
| VI. Boundaries | Pass | Pass. No new service for strategies; funds extend `qip-private-markets` |
| VII. Tests that can fail | Pass | Pass. Each task names the break that must make its test fail |
| VIII. Secrets, rights, privacy | Pass | Pass. Synthetic data only; no secret in a record or log |

**Unratified proposals relied on**: `INV-04` and `INV-17`. They keep research apart from any live venue. The rule in force goes further and refuses live orders everywhere.

**Conflicts**: the phase 2 request asks not to impose past paper-only limits. The blueprint designs real execution in chapter 58 and keeps it off (`INV-17`); its separation of research from money stays (§26.6). This feature is the research side, so it stays on paper in the design too. The rule in force, ADR 0003, refuses live orders everywhere. Changing it is `OD-LIVE`.

## Project Structure

### Documentation (this feature)

```text
specs/009-investment-research/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md, tasks.md
├── contracts/research.md
└── checklists/
```

### Source Code (repository root)

```text
backend/crates/services/qip-lifecycle/src/           # registration, trials, gates, verdicts
backend/crates/services/qip-simulation-engine/src/   # baselines, costs, paper venue
backend/crates/services/qip-execution-engine/src/broker.rs   # the paper label, kept
backend/crates/services/qip-private-markets/src/     # fund flows and measures
backend/crates/tests/qip-acceptance/tests/paper_boundary.rs  # the wall
backend/crates/tests/qip-acceptance/tests/investment_journeys.rs   # new
```

**Structure Decision**: everything extends working crates. The register of `ALG-LAB` holds the lock; the trial book here stays the only source of the trial count, because it is durable and tested.

## What is reused, and how it changes

| Existing | Use here | Change |
|---|---|---|
| `TrialBook` with lifetime and quarterly counts | Counting trials | A run without a registration is refused |
| Holdout, paper and shadow gates; deflated score | Stages of testing | The sealed period is answered by assurance, once |
| `baseline.rs`, `costs.rs`, leakage refusals | Tests against the past | Universe with failed companies; cost of the research itself |
| Simulated venue and paper mark on every fill | Paper trading | Corporate actions; comparison with real prices |
| `demotion.rs`, `band.rs` | Retiring faded strategies | Verdicts become claims |
| Paper-boundary suites and venue refusals | The wall | A probe from outside, added by `ALG-EFFECT` |
| Commitments in `horizon.rs` and the private markets feed | Fund commitments | Full record of calls, distributions and values |

## Integration order

1. Registration and counting (story 1), then tests (story 2).
2. Paper book (story 3) and the wall (story 4), separately.
3. Following and retiring (story 5) after both.
4. Funds (story 6) after duties and liquidity exist in `ALG-LEDGER`.

## Observability

Trials by family, results by verdict, leaks caught, queries of sealed periods, paper fills against later prices, frozen books, strategies retired and why, unfunded commitments against the limit. Alerts: a paper record without its mark, a probe that reaches a venue, a second query of a sealed period, a stressed call larger than liquidity.

## Migration, rollout and rollback

- **Off → shadow**: running strategies are registered with their known trials, marked *registered after the start*. Missing registrations are reported.
- **Shadow → enforce**: no run without a registration. Families registered late can only earn a verdict from later data.
- **Rollback**: registration returns to reporting. Trial counts never go back.

## Complexity Tracking

| Added complexity | Why needed | Simpler alternative rejected because |
|---|---|---|
| None | - | - |
