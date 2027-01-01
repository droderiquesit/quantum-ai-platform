# Implementation Plan: Effect Gateway

**Branch**: none (package `002-effect-gateway`) | **Date**: 2027-01-01 | **Spec**: [spec.md](./spec.md)

## Summary

One new program checks a warrant, records what it intends to do, does it through a narrow adapter and keeps the receipt. A read-only reconciler settles lost answers. All adapters start as stand-ins. The existing drafting adapter, the release rehearsal and the custody reconciliation are the tested parts it grows from.

## Technical Context

**Language/Version**: Rust 2024, toolchain 1.94.1

**Primary Dependencies**: workspace crates only. No new package

**Storage**: store port with a local implementation first (`SD-03`); the deployed store is open (`OD-STORE`)

**Testing**: `cargo test`; a stop-at-every-step harness; stand-in providers; `scripts/eng/tests` for deployment

**Target Platform**: Linux container

**Project Type**: library, service, program

**Performance Goals**: `NFR-04`: one effect a second; the halt is read directly before each effect. Targets, not measured

**Constraints**: effects stop within 5 s of a halt (`NFR-05`); one credential for each adapter; no retry on unknown

**Scale/Scope**: five kinds of effect; tens of messages a day

## Constitution Check

| Principle | Before design | After design |
|---|---|---|
| I. No live order | Pass | Pass. There is no such effect type, no adapter and no route; a daily probe and a planted-fault test hold it. The three existing layers are untouched |
| II. Evidence | Pass | Pass. Shadow results are labelled as shadow |
| III. Refuse, fail closed | Pass | Pass. Any failed or unreadable check refuses; unknown stays unknown |
| IV. Determinism | Pass | Pass. No model crate may be linked; a dependency test holds it |
| V. Reproducible | Pass | Pass. Intent, answer and receipt are appended with digests |
| VI. Boundaries | Pass | Pass, with one service and one program justified below |
| VII. Tests that can fail | Pass | Pass. Each task names the break that must make its test fail |
| VIII. Secrets, rights, privacy | Pass | Pass. Synthetic data only; no secret in a record or log |

**Unratified proposals relied on**: `INV-01`, `INV-04`, `INV-16`, `INV-17`. They tighten existing rules. The owner ratifies them under `OD-CONSTITUTION`.

**Conflicts**: ADR 0114 refuses outreach. The message adapter is built against a stand-in only, and a real mailbox waits for `OD-OUTREACH`. The owner alone can resolve it.

## Project Structure

### Documentation (this feature)

```text
specs/002-effect-gateway/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md, tasks.md
├── contracts/effects.md
└── checklists/
```

### Source Code (repository root)

```text
backend/crates/services/qip-effects/        # new: effect states, gate, adapters' port, reconciler, absence probe
backend/crates/apps/qip-effectd/            # new: the program; credentials, clock, store, HTTP
backend/crates/tests/qip-acceptance/tests/effect_journeys.rs   # new
backend/crates/services/qip-agency/src/engine.rs    # its one adapter call goes through the gate
scripts/eng/engctl/release.py               # takes a warrant; same stages and approvals
```

**Structure Decision**: the gateway is separate from authority because the part that may act must not be able to grant permission (`SD-02`). The reconciler is a module of the same service with read-only ports.

## What is reused, and how it changes

| Existing | Use here | Change |
|---|---|---|
| Single adapter call point and action guard in `qip-agency` | Becomes the first caller of the gate | The call moves; its checks and tests stay |
| Drafting adapter and outbox | The default message adapter: writes, sends nothing | None |
| Release rehearsal in `scripts/eng/engctl/release.py` | Deployment stages, approvals and return to the previous version | Takes a warrant as input |
| Custody reconciliation in `qip-ledgerd` | Pattern for comparing what was asked with what happened | None |
| Paper-boundary tests, autonomy ceiling, proxy refusal | Part of the absence proof | None; the probe adds deployed checks |

## Integration order

1. Effect states and store, then the gate with a stand-in provider (story 1).
2. The reconciler (story 2), before any adapter that reaches outside.
3. The absence probe (story 6), as soon as the program exists to run it daily.
4. Notices and messages (story 3), deployment (story 4), purchases (story 5).

## Observability

Effects by kind and state, age of the oldest unknown, warrants without an outcome, effects without a warrant, refusals by check, last probe and its findings, time to return to the previous version. Alerts: any unwarranted effect, unknown older than an hour, a missed probe, any probe finding.

## Migration, rollout and rollback

- **Off → shadow**: the gate evaluates every call the agency engine makes and records what it would have done. The engine's own gate still decides.
- **Shadow → enforce**: for each kind of effect, once a week of shadow shows no unexplained difference. Both gates must allow.
- **Rollback**: switch the kind back. Receipts stay. An intended but unfinished effect is settled by the reconciler, never dropped.
- Real providers come one at a time, each with its own approval.

## Complexity Tracking

| Added complexity | Why needed | Simpler alternative rejected because |
|---|---|---|
| A second separate program | The credential to act must not sit beside the power to permit | In `qip-authorityd`, one fault would grant and act |
| Intent recorded before acting | A crash between acting and recording would hide an effect | Recording afterwards loses exactly the cases that matter |
