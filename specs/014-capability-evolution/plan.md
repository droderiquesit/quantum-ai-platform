# Implementation Plan: Capability Evolution

**Branch**: none (package `014-capability-evolution`) | **Date**: 2027-01-01 | **Spec**: [spec.md](./spec.md)

## Summary

Much of this exists in parts: a promotion ladder that skips no step, a desk that finds gaps, a curriculum, a model registry, a training gate, and an engineering engine whose author cannot approve its own work. The parts do not share one candidate record, one rule for promotion or one list of capabilities with users. The plan adds those, repairs the weak structural tests, and leaves the engine paused.

## Technical Context

**Language/Version**: Rust 2024, toolchain 1.94.1

**Primary Dependencies**: workspace crates only. No new package

**Storage**: store port with a local implementation first (`SD-03`); the deployed store is open (`OD-STORE`)

**Testing**: `cargo test`; Python tests of the engine; planted violations for each structural rule; the published promotion example as a fixture

**Target Platform**: Linux container

**Project Type**: extensions of existing crates, one new service crate, and the engine's own checks

**Performance Goals**: classification and promotion decisions within a second; return to the previous version within 5 minutes in a drill. Targets, not measured

**Constraints**: no training on rented machines, no deployment, no start of the engine

**Scale/Scope**: tens of capabilities, a few candidates a week

## Constitution Check

| Principle | Before design | After design |
|---|---|---|
| I. No live order | Pass | Pass. A change that touches the paper boundary is classed as protected and refused |
| II. Evidence | Pass | Pass. Shadow results are labelled as shadow |
| III. Refuse, fail closed | Pass | Pass. No judgment means no promotion; an unclassified change goes to a person |
| IV. Determinism | Pass | Pass. Class, rule and triggers are arithmetic on records, never a model's opinion |
| V. Reproducible | Pass | Pass. Each promotion can be rebuilt from its candidate record |
| VI. Boundaries | Pass | Pass. One new service crate; the judge lives elsewhere (`ALG-ASSURE`) |
| VII. Tests that can fail | Pass | Pass. Each task names the break that must make its test fail |
| VIII. Secrets, rights, privacy | Pass | Pass. Rights are checked twice before training |

**Unratified proposals relied on**: `INV-07` (no self-promotion), with `BR-09` and `BR-12`.

**Conflicts**: The blueprint names the model registry `EL-05` in §35.5 and `EL-07` in Appendix A. This plan uses Appendix A.

## Project Structure

### Documentation (this feature)

```text
specs/014-capability-evolution/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md, tasks.md
├── contracts/improvement.md
└── checklists/
```

### Source Code (repository root)

```text
backend/crates/services/qip-improvement/             # new: candidates, classes, capabilities, items, radar
backend/crates/services/qip-evolution/src/promotion.rs
backend/crates/services/qip-expansion/src/{desk,curriculum,promotion}.rs
backend/crates/libs/qip-ai/src/registry.rs
backend/crates/services/qip-training/src/{job,campaign,dataset}.rs
scripts/eng/engctl/{verify,cycle,states}.py
backend/crates/tests/qip-acceptance/tests/structure_rules.rs      # new: replaces weak source-text checks
backend/crates/tests/qip-acceptance/tests/evolution_journeys.rs   # new
```

**Structure Decision**: one new crate holds the records that today's crates lack; each existing crate keeps its work and hands over its candidates. The engine stays the only builder of software. Old structural tests are replaced one rule at a time, and none is deleted before its replacement has failed on a planted violation.

## What is reused, and how it changes

| Existing | Use here | Change |
|---|---|---|
| Promotion ladder in `qip-evolution/src/promotion.rs` and `qip-lifecycle/src/ledger.rs` | Ordered path without skipped steps | Extend: judgment bound to contents, lineage |
| Gap desk and curriculum in `qip-expansion` | Improvement items | Extend: measure fixed first, alternatives, attempts |
| Model registry in `qip-ai/src/registry.rs` | Registered models | Extend: terms, retirement date, successor, bought models |
| Training gate in `qip-training/src/job.rs` | Reason for each training run | Extend: six cheaper steps, rights, overlap |
| Engine in `scripts/eng/engctl` | Building software, separate reviewer, spending caps | Extend: proof that a repair's test failed before |
| Structural suites `arch_001` to `arch_075` | Rules of the code | Repair: most read source text, and several pass when a file is missing |

## Integration order

1. Candidate record, classes and promotion (story 1) first: everything else hands over to them.
2. Capabilities (story 2), items and radar (story 3).
3. Software gates and structural rules (story 4) can run beside all others.
4. Models and training (story 5) last.

## Observability

Candidates by stage, refused promotions by reason, returns to a previous version, capabilities without users, items by attempt, realized against promised value, minutes of review for each change, standard-change failures. Alerts: a promotion without a judgment, a return that takes over 5 minutes.

## Migration, rollout and rollback

- Existing capabilities and models are registered as they are, marked unproven until they have evidence. Rules run in report mode first, and then refuse.
- **Rollback**: switch to report mode; the existing ladders still refuse skipped steps.

## Complexity Tracking

| Added complexity | Why needed | Simpler alternative rejected because |
|---|---|---|
| A new service crate | No record joins code, models, prompts and settings as candidates | Each crate has its own ladder, so the same rule would be written four times |
