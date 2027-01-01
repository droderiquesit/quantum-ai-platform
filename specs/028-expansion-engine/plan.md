# Implementation Plan: Expansion Engine and Mandate

**Branch**: none (package `028-expansion-engine`) | **Date**: 2027-01-01 | **Spec**: [spec.md](./spec.md)

## Summary

Detectors, nine kinds of gap, a ranked queue, a daily hunt and profit-center books exist, and stop at research. This plan joins them, adds the open register of ways to earn, tickets on hold, the mandate check, the growth rule and earned freedom for each kind of change, and one page. The engine holds no right to build, judge or pay.

## Technical Context

**Language/Version**: Rust 2024, toolchain 1.94.1

**Primary Dependencies**: workspace crates only. No new package

**Storage**: store port with a local implementation first (`SD-03`); the deployed store is open (`OD-STORE`)

**Testing**: `cargo test`; planted signs; 1,000 random sequences of acts; the worked example; a planted instruction

**Target Platform**: Linux container

**Project Type**: libraries in the central program, one adapter of the engineering system, one view

**Performance Goals**: one daily run in minutes. Targets, not measured

**Constraints**: nothing acts without a mandate; no real money; no message to a real person in tests

**Scale/Scope**: tens of items a week, at most 10 open rounds at first

## Constitution Check

| Principle | Before design | After design |
|---|---|---|
| I. No live order | Pass | Pass. No act of this feature can be an order; a mandate that lists one is refused |
| II. Evidence | Pass | Pass. Shadow results are labelled as shadow |
| III. Refuse, fail closed | Pass | Pass. No mandate, no act; an empty field refuses the ticket |
| IV. Determinism | Pass | Pass. Triggers, ranks, caps and growth are arithmetic; a model may only word a ticket |
| V. Reproducible | Pass | Pass. Items, mandates and verdicts rebuild each step |
| VI. Boundaries | Pass | Pass. The library decides, programs at the edge read and write |
| VII. Tests that can fail | Pass | Pass. Each task names the break that must make its test fail |
| VIII. Secrets, rights, privacy | Pass | Pass. Synthetic data only; no secret in a record or log |

**Unratified proposals relied on**: `INV-01`, `INV-07`, `INV-08`, `INV-16`, proposals of the blueprint.

**Conflicts**: The code keeps daily profit targets in `qip-daily-mandate`; here they stay information and start nothing. `OD-DIRECTION` decides whether they remain.

## Project Structure

### Documentation (this feature)

```text
specs/028-expansion-engine/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md, tasks.md
├── contracts/expansion.md
└── checklists/
```

### Source Code (repository root)

```text
backend/crates/services/qip-expansion/src/triggers.rs       # new, over the existing detectors
backend/crates/services/qip-expansion/src/ways.rs           # new, open register
backend/crates/services/qip-expansion/src/ticket.rs         # new
backend/crates/services/qip-expansion/src/mandate.rs        # new
backend/crates/services/qip-expansion/src/rounds.rs         # new
backend/crates/services/qip-daily-mandate/src/hunt.rs       # result for each way to earn
scripts/eng/engctl/expansion.py                             # new, tickets on hold
frontend/portal/src/apps/expansion/                         # new view
backend/crates/tests/qip-acceptance/tests/expansion_journeys.rs # new
```

**Structure Decision**: the existing crate `qip-expansion` grows instead of a second engine. The mandate is checked by the decision service of `ALG-AUTH`; the crate only asks.

## What is reused, and how it changes

| Existing | Use here | Change |
|---|---|---|
| `detectors.rs`, `gap.rs` | Triggers and nine kinds | Price gaps, repeated pain, new venues and own tools join |
| `curriculum.rs`, `desk.rs` | Ranked queue | One random pick in ten; search of earlier items |
| `promotion.rs` | Road from research to ability | Ends in a ticket, not in an act |
| `qip-daily-mandate` `hunt.rs` | Daily search | The open register instead of eight fixed centers |
| `scripts/eng/engctl/intake.py` | Work list | Tickets from items, always on hold |

## Integration order

1. Notice (story 1), then tickets (story 2).
2. Mandate (story 3) at any time after the decision service.
3. Growth (story 4) after both.
4. The view (story 5) last.

## Observability

Items by trigger and kind, tickets waiting, acts refused for lack of a mandate, rounds by result, spent against caps, clean runs, share from random picks. Alerts: an act without a mandate, a widened mandate, a round past its date.

## Migration, rollout and rollback

- **Off → shadow**: items and tickets are written to the private record only.
- **Shadow → ticket**: tickets reach the work list on hold.
- **Ticket → mandate**: only after the owner signs; the first mandate runs on synthetic results.
- **Rollback**: end the mandate; items and tickets stay.

## Complexity Tracking

| Added complexity | Why needed | Simpler alternative rejected because |
|---|---|---|
| None | - | - |
