# Implementation Plan: Independent Assurance

**Branch**: none (package `015-independent-assurance`) | **Date**: 2027-01-01 | **Spec**: [spec.md](./spec.md)

## Summary

The repository already has strong parts: a hash-chained log that names the exact position of tampering, signing keys for each class, query budgets for private data, a restore that refuses a mismatch and game days without real effects. They all run inside the processes they would judge. The plan moves the judgment into one separate program with its own identity and store, and adds hidden cases, a register of control tests and a watch on settings.

## Technical Context

**Language/Version**: Rust 2024, toolchain 1.94.1

**Primary Dependencies**: workspace crates only. No new package

**Storage**: store port with a local implementation first (`SD-03`); the deployed store is open (`OD-STORE`)

**Testing**: `cargo test`; seeded failures for every check; a local restore of a synthetic system; no live account

**Target Platform**: Linux container

**Project Type**: one new service crate and one new program

**Performance Goals**: a daily seal within a minute; a comparison of settings every 5 minutes; full recovery rehearsed within its targets. Targets, not measured

**Constraints**: synthetic data only; no right to write anywhere outside its own store; nothing applied

**Scale/Scope**: about 74 controls, 24 forbidden paths, a few judgments a week

## Constitution Check

| Principle | Before design | After design |
|---|---|---|
| I. No live order | Pass | Pass. The paper boundary is itself a tested control |
| II. Evidence | Pass | Pass. Shadow results are labelled as shadow |
| III. Refuse, fail closed | Pass | Pass. An overdue test, a missing seal and a silent watch all count as failures |
| IV. Determinism | Pass | Pass. Verdicts are computed; no model decides |
| V. Reproducible | Pass | Pass. Every judgment is rebuilt from its set, candidate and seed |
| VI. Boundaries | Pass | Pass. A separate program with no dependency on producers |
| VII. Tests that can fail | Pass | Pass. Each task names the break that must make its test fail |
| VIII. Secrets, rights, privacy | Pass | Pass. Hidden cases and keys have their own store and identity |

**Unratified proposals relied on**: `INV-03` (append-only record) and `INV-06` (hidden evaluation), with `BR-12` and `BR-13`.

**Conflicts**: none

## Project Structure

### Documentation (this feature)

```text
specs/015-independent-assurance/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md, tasks.md
├── contracts/assurance.md
└── checklists/
```

### Source Code (repository root)

```text
backend/crates/services/qip-assurance/               # new: vault, judge, attest, controls, seals, watch
backend/crates/apps/qip-assured/                     # new: the separate program
backend/crates/services/qip-release-assurance/src/{game_day,restore}.rs
backend/crates/libs/qip-storage/src/chain.rs
backend/crates/libs/qip-contracts/src/trust.rs
backend/crates/tests/qip-acceptance/tests/assurance_journeys.rs   # new
```

**Structure Decision**: a separate program, because a judge inside the judged process can be changed by it. It links the shared libraries and no producer crate, and a test refuses such a link. It may read, sign and ask for a halt. It has no operation that repairs, releases or spends.

## What is reused, and how it changes

| Existing | Use here | Change |
|---|---|---|
| Chain in `qip-storage/src/chain.rs` and `qip-events/src/log.rs` | Record that shows tampering | Extend: daily seal, second signature, witness |
| Budget and release rules in `qip-confidential/src/{budget,release}.rs` | Bounded answers from hidden cases | Used for totals and counts |
| `ArtefactSignature` and `TrustBundle` in `qip-contracts/src/trust.rs` | Signatures on results | Extend: purpose, expiry, stored result |
| Evaluator in `qip-lifecycle/src/evaluator.rs` | Judging without naming a trainer | Used inside the new program |
| Game days and restore in `qip-release-assurance` | Control tests and rehearsals | Extend: schedule, seeded failures, content checks |

## Integration order

1. The register of controls and its runner (story 3) give value before anything else is built, and need no other feature.
2. Seals (story 4) next, then hidden cases and judgment (stories 1 and 2).
3. Recovery (story 5) and the watch (story 6) last.

## Observability

Controls by state and age, forbidden paths tried, seeded failures found, sets by exposures and runs left, judgments by result, age of the last seal, witness gaps, recovery times, integrity findings. Alerts: a forbidden path that opens, a missed seeded failure, a broken chain, an overdue seal, silence.

## Migration, rollout and rollback

- The register starts with the 74 controls of the blueprint. Those without a test show as failed from the first day, which is the truth.
- Seals begin with the present log; earlier history is marked as not witnessed.
- **Rollback**: the program stops, promotion stops with it, and daily work continues.

## Complexity Tracking

| Added complexity | Why needed | Simpler alternative rejected because |
|---|---|---|
| A second program | The judge must not share a process, identity or store with what it judges | A module in the main program could be changed by the code it judges |

## Added after the coverage review

A second, independent risk check.

- `backend/crates/services/qip-assurance/src/second_check.rs`: shares inputs with `qip-risk`, and no code

The constitution check above still holds: no live path, no new outside service, no new dependency.
