# Implementation Plan: Authority and Halt

**Branch**: none (package `001-authority-and-halt`) | **Date**: 2027-01-01 | **Spec**: [spec.md](./spec.md)

## Summary

Turn "may this happen, and can it be stopped?" into one place that answers. A new pure library holds the proposal, approval and warrant types and their digest. A new service applies rules, limits, reservations, halt states and delays. It reuses the risk limits, the passkey check, the loosening delay and the reservation ledger that already exist and are tested. It starts in shadow beside today's controls and replaces none of them until it has agreed with them.

## Technical Context

**Language/Version**: Rust 2024, toolchain 1.94.1; TypeScript for the approval console

**Primary Dependencies**: workspace crates only; `serde`, `serde_json`, `ring` (already allowed). No new package

**Storage**: store port with a local implementation first (`SD-03`). The deployed store is open (`OD-STORE`) and blocks only the deployment task

**Testing**: `cargo test`, property tests in the style of `qip-treasury/tests`, Playwright for the console

**Target Platform**: Linux container; the console on a phone browser

**Project Type**: library, service, program and a small web application

**Performance Goals**: `NFR-04`: 100 ms policy answers, 20 ms reservations, 1 s to a warrant. Targets, not measured

**Constraints**: no model in any decision path; effects stop within 5 s of a halt (`NFR-05`); exactly one winner under concurrency (`NFR-06`)

**Scale/Scope**: 20 decisions a second; 24 limits; one owner, up to seven stewards, one successor

## Constitution Check

| Principle | Before design | After design |
|---|---|---|
| I. No live order | Pass. No effect type for it exists | Pass. The type list is closed, and a test asserts no live value parses. All three existing layers are untouched |
| II. Evidence | Pass | Pass. Shadow results are labelled as shadow |
| III. Refuse, fail closed | Pass | Pass. Unset, stale and unreadable all deny |
| IV. Determinism | Pass | Pass. The crates cannot depend on a model crate; a dependency test holds it |
| V. Reproducible | Pass | Pass. Each answer stores its rule versions and inputs |
| VI. Boundaries | Pass, with two new crates and one program justified below | Pass. Types in `libs`, rules in `services`, environment read only in the program |
| VII. Tests that can fail | Pass | Pass. Each task names the break that must make its test fail |
| VIII. Secrets, privacy | Pass | Pass. Signing keys stay in the key service; the local key is refused outside a workstation |

**Unratified proposals relied on**: `INV-01`, `INV-02`, `INV-07`, `INV-08`, `INV-16`. They tighten existing rules and relax none. The owner ratifies them under `OD-CONSTITUTION`.

**Conflicts**: none. New decision records have no agreed place (`OD-ADR`); decisions are in [research.md](./research.md) until one exists.

## Project Structure

### Documentation (this feature)

```text
specs/001-authority-and-halt/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md, tasks.md
├── contracts/decisions.md     # propose, decide, reserve, approve, warrant
├── contracts/halt.md          # engage, release, read, acknowledge
└── checklists/
```

### Source Code (repository root)

```text
backend/crates/libs/qip-warrant/             # new: proposal, approval, warrant, digest, verification
backend/crates/services/qip-authority/       # new: rules, limits, reservations, envelopes, halt, objectives
backend/crates/apps/qip-authorityd/          # new: the program; store, clock, signing, HTTP
frontend/approvals/                          # new: the approval console, its own origin
backend/crates/tests/qip-acceptance/tests/authority_journeys.rs   # new: cross-crate journeys

reused unchanged:
backend/crates/libs/qip-risk/src/limits.rs, tolerance.rs
backend/crates/libs/qip-compliance/src/attestation.rs
backend/crates/libs/qip-contracts/src/trust.rs
patterns followed:
backend/crates/services/qip-capital/src/reservation.rs
backend/crates/services/qip-capital-fabric/src/corridor.rs
backend/crates/apps/qip-ledgerd/src/backend.rs, store.rs
```

**Structure Decision**: types are separate from rules because the effect side must verify a warrant without depending on the service that issued it. The program is separate because it holds the signing right (`SD-02`).

## What is reused, and how it changes

| Existing | Use here | Change |
|---|---|---|
| 24 trading limits with pass and veto fixtures | Feed `RL-03` to `RL-08` and `RL-11` to `RL-14` for the paper book | None. Enterprise limits are new beside them. The equal count is a coincidence: these are not the blueprint's 24 |
| Passkey check bound to request content | Approvals | New purpose label. Spent nonces move from memory to the store |
| Loosening delay on capital corridors | Every limit and parameter | The rule is rewritten generally; corridors keep theirs |
| Capital reservation ledger | Shape of limit and budget reservations | None |
| Kill switch and incident log | Stay in force during shadow | After enforcement they become callers of the one halt state |
| Autonomy levels | Stay as the paper boundary | None |

## Integration order

1. Types and digest, then rules and limits answering in shadow (story 1).
2. Halt state with a direct reader for the effect side (story 2).
3. Approval, warrant and console (story 3); `ALG-EFFECT` can then start.
4. Envelopes and budgets (story 4), then rule changes and protected objectives (story 5).

The halt rules need only the types, so they can be built beside story 1. Serving them uses the program from step 1.

## Observability

Counts of answers by outcome and rule; reservations held, settled and expired; halt level, sequence and acknowledgment time by component; warrants by state; age of the oldest limit input. Each refusal is a record, not only a log line. Alerts: halt unreadable, acknowledgment missed, signing unavailable, objectives differ.

## Migration, rollout and rollback

- **Off → shadow**: today's gates decide; the new answers are recorded and compared. Nothing changes for a user.
- **Shadow → enforce**, one action type at a time, when a week of paper activity shows no unexplained disagreement. Both must then agree to allow.
- **Rollback**: switch the type back to shadow. Records stay. A halt engaged during enforcement is never cleared by rolling back.
- Existing approvals and envelopes are not converted. They run out.

## Complexity Tracking

| Added complexity | Why needed | Simpler alternative rejected because |
|---|---|---|
| A separate types crate | The effect side must check a warrant on its own | Putting it in the service would make the checker depend on the issuer |
| A separate program | It alone may sign | Inside `qip-api`, a fault in the public API would hold the signing right |
| A separate web application | Approvals need their own origin (`FR-012`) | A page in the portal shares its scripts and session |
| A second set of limits | The blueprint's limits cover the enterprise, the existing ones a trading book | Changing tested trading limits would weaken what is proven |

## Added after the coverage review

Standing authorizations, ledger balances as an input to limits, and a model of the concurrent rules.

- `backend/crates/services/qip-authority/src/standing.rs`: authorizations for notices, returns and standard changes, kept apart from envelopes so that money can never pass through one
- `backend/crates/apps/qip-authorityd/src/balances.rs`: reads confirmed balances from `qip-ledgerd`; without them every limit that needs them denies
- `backend/crates/services/qip-authority/tests/protocol_model.rs`: an exhaustive search over small cases in plain Rust. A model checker as a dependency would need its own approval

The constitution check above still holds: no live path, no new outside service, no new dependency.
