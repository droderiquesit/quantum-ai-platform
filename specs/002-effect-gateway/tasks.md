# Tasks: Effect Gateway

**Input**: Design documents from `specs/002-effect-gateway/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/, quickstart.md

**Tests**: Required. Each task carries its own tests. *Break* names the fault that must make those tests fail before the task is done.

**Organization**: One task is one reviewable change. Tasks are grouped by user story.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: may run at the same time as other open tasks, because files and contracts do not overlap
- **Key**: durable work key, also used by the issue. **Needs**: tasks or work keys that must be finished first

## Phase 1: Setup (Shared Infrastructure)

No separate setup. New code starts in the first task that needs it.

## Phase 2: Foundational (Blocking Prerequisites)

- [ ] T001 Define effects, receipts and their states behind a store port with a local implementation in `backend/crates/services/qip-effects/` (new)
  - Key: ALG-EFFECT-CORE-01
  - Covers: AC-009, AC-022
  - Fields: data-model.md `Effect.kind`, `Effect.state`, `Receipt.outcome`, `Receipt.supersedes`
  - Needs: ALG-AUTH-TYPES-01
  - Risk: High
  - Proof: `cargo test -p qip-effects store`; every allowed and refused state change, no kind parses for live finance, conformance test of the local store
  - Break: let a receipt overwrite the one before it

## Phase 3: User Story 1 - Do only what the warrant says, once (Priority: P1) 🎯 MVP

**Goal**: a warrant turns into exactly one recorded effect at a stand-in provider.

**Independent Test**: use a stand-in provider that counts calls, and stop the gateway at every step between receiving a warrant and recording the receipt.

- [ ] T002 [US1] Check a warrant in the fixed order, record intent and consumption together, and call a stand-in adapter in `backend/crates/services/qip-effects/src/gate.rs` (new)
  - Key: ALG-EFFECT-GATE-01
  - Covers: AC-001 to AC-006, AC-013
  - Fields: data-model.md `Effect.parameters_digest`, `Effect.provider_key`, `Adapter.credential_ref`
  - Needs: T001, ALG-AUTH-WARRANT-01, ALG-AUTH-HALTREAD-01
  - Risk: High
  - Proof: `cargo test -p qip-effects gate`; each invalid warrant, a stop at each step, a halt between check and consumption, parallel use of one warrant
  - Break: record the intent after the call
- [ ] T003 [US1] Serve the gateway from `backend/crates/apps/qip-effectd/` (new) in shadow beside the one adapter call in `backend/crates/services/qip-agency/src/engine.rs`, with a daily seeded call that has no warrant
  - Key: ALG-EFFECT-SERVICE-01
  - Covers: AC-001, AC-002
  - Needs: T002, ALG-AUTH-SERVICE-01
  - Risk: High
  - Proof: `cargo test -p qip-effectd` and the first journeys in `backend/crates/tests/qip-acceptance/tests/effect_journeys.rs` (new); existing `qip-agency` tests pass unchanged
  - Break: let the seeded call through

## Phase 4: User Story 2 - Find out what really happened (Priority: P1)

**Goal**: no outcome stays unknown without someone knowing.

**Independent Test**: give the stand-in provider late, lost, duplicated and contradictory answers.

- [ ] T004 [US2] Settle unknown outcomes by lookup, record what a person did, and alert on effects and warrants without a partner in `backend/crates/services/qip-effects/src/reconcile.rs` (new)
  - Key: ALG-EFFECT-RECON-01
  - Covers: AC-007 to AC-010
  - Fields: data-model.md `Receipt.provider_ref`, `Receipt.observed_at`, `Adapter.lookup`
  - Needs: T002, ALG-LEDGER-STATEMENT-01
  - Risk: High
  - Proof: `cargo test -p qip-effects reconcile`; late, lost, duplicate and contradictory answers; the port offers no way to act
  - Break: treat a missing answer as not done

## Phase 5: User Story 3 - Send only what was approved (Priority: P2)

**Goal**: only approved words reach only approved people.

**Independent Test**: use a stand-in mailbox and compare what arrived with what was approved.

- [ ] T005 [US3] Send an approved body to approved recipients through a stand-in mailbox, with contact history and a daily quota, in `backend/crates/services/qip-effects/src/message.rs` (new); drafts stay the default
  - Key: ALG-EFFECT-MESSAGE-01
  - Covers: AC-011, AC-012, AC-013
  - Fields: data-model.md `Contact record.do_not_contact`, `Adapter.mode`
  - Needs: T004
  - Risk: High
  - Proof: `cargo test -p qip-effects message`; a changed word, an added recipient, a mass send and a do-not-contact person are refused. A real mailbox needs `OD-OUTREACH`
  - Break: compare recipients by count instead of identity
- [ ] T006 [US3] Send the owner a content-free notice under a standing authorization in `backend/crates/services/qip-effects/src/notice.rs` (new)
  - Key: ALG-EFFECT-NOTICE-01
  - Covers: AC-014
  - Needs: T004, ALG-AUTH-STANDING-01
  - Risk: Standard
  - Proof: `cargo test -p qip-effects notice`; planted amounts, names and content never appear in a payload
  - Break: put the title of the proposal in the notice

## Phase 6: User Story 4 - Change what is running, and change it back (Priority: P2)

**Goal**: a proven version goes in, and comes out again, by the same route.

**Independent Test**: deploy two synthetic versions, make the second one unhealthy and watch.

- [ ] T007 [US4] Require a warrant, proof of origin and evaluation for each stage in `scripts/eng/engctl/release.py`, and a second approval for the gateway itself, still against the in-memory platform
  - Key: ALG-EFFECT-DEPLOY-01
  - Covers: AC-015, AC-016, AC-017
  - Needs: T003, ALG-EVOLVE-BUILD-01, ALG-ASSURE-ATTEST-01
  - Risk: High
  - Proof: `python3 -m unittest scripts.eng.tests.test_edges`; missing origin refused, failed signal returns to the previous version within the drill limit, old and machine approvals refused
  - Break: accept the previous stage's warrant

## Phase 7: User Story 5 - Buy and cancel services inside a cap (Priority: P3)

**Goal**: a service can be changed within the warranted amount, and nothing more.

**Independent Test**: use a stand-in provider that charges a different amount from the one asked.

- [ ] T008 [US5] Start, change and cancel a subscription at a stand-in provider within the warranted amount in `backend/crates/services/qip-effects/src/purchase.rs` (new)
  - Key: ALG-EFFECT-BUY-01
  - Covers: AC-018, AC-019
  - Needs: T004
  - Risk: Restricted
  - Proof: `cargo test -p qip-effects purchase`; a charge that differs becomes a break; contract, payment-method and account requests are refused. No real provider
  - Break: accept any charge below the warranted amount without recording the difference

## Phase 8: User Story 6 - Prove that live execution is not there (Priority: P1)

**Goal**: evidence every day that live execution is absent.

**Independent Test**: run the probes against an environment that has none of the five things, then against one where each is planted.

- [ ] T009 [P] [US6] Look for an address, route, identity, secret or image for live execution, in configuration and in a running environment, as a probe that `ALG-ASSURE-PROBES-01` also runs each day, in `backend/crates/services/qip-effects/src/absence.rs` (new) with an acceptance suite `backend/crates/tests/qip-acceptance/tests/live_absence.rs` (new)
  - Key: ALG-EFFECT-ABSENCE-01
  - Covers: AC-020, AC-021, AC-022
  - Fields: data-model.md `Probe result.found`, `Probe result.looked_for`, `Probe result.ran_at`
  - Needs: T003, ALG-AUTH-HALT-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test live_absence`; each of the five planted findings is found, a partial probe fails, existing `paper_boundary` tests pass unchanged
  - Break: skip the identity check

## Phase 9: Polish & Cross-Cutting Concerns

None. Each task documents its own behavior.

## Phase 10: User Story 7 - Keep the working rules of earlier designs (Priority: P2)

**Goal**: no useful old rule is lost.

**Independent Test**: one made-up case for each rule.

- [ ] T010 [US7] Enforce 7 working rules, each with its own made-up case, in `backend/crates/services/qip-effects/src/working_rules.rs` (new)
  - Key: ALG-EFFECT-KEPT-01
  - Covers: AC-023, AC-024
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-effects working_rules`; rules `RR-A15`, `RR-A19`, `RR-A21`, `RR-A22`, `RR-A26`, `RR-A27`, `RR-A28`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked

## Phase 11: User Story 8 - Close what a full reading found missing (Priority: P2)

**Goal**: parts of the blueprint that no story above covers.

**Independent Test**: the made-up case named in each condition.

- [ ] T011 [US8] Refuse every replayed event at the door to the outside, in `backend/crates/services/qip-effects/src/replay_mark.rs` (new)
  - Key: ALG-EFFECT-REPLAY-01
  - Covers: AC-025, AC-026
  - Needs: ALG-EFFECT-GATE-01
  - Risk: High
  - Proof: `cargo test -p qip-effects replay_mark`; each condition with its made-up case, once kept and once broken
  - Break: drop the mark when an event is copied

## Phase 12: User Story 9 - Prove this feature against the blueprint's own lists (Priority: P2)

**Goal**: failures are survived, forms and records keep their rules, and worked examples come out the same.

**Independent Test**: each entry of the lists once, with made-up data.

- [ ] T012 [US9] Test the interfaces `IF-45`, `IF-46` and the record kinds `DE-55` against Appendices B and C, in `backend/crates/tests/qip-acceptance/tests/forms_effect.rs` (new)
  - Key: ALG-EFFECT-FORMS-01
  - Covers: AC-027, AC-028
  - Needs: T005, T006, T007, T008, T009
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test forms_effect`; each message right, wrong, old and twice; each record kind written, changed and ended
  - Break: let a changed record overwrite the one before it
- [ ] T013 [US9] Run the figures of `WE-30` through the finished parts, in `backend/crates/tests/qip-acceptance/tests/examples_effect.rs` (new)
  - Key: ALG-EFFECT-EXAMPLES-01
  - Covers: AC-029
  - Needs: ALG-EFFECT-RECON-01
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test examples_effect`; every figure, every refusal and every waiting time of the example, on made-up data
  - Break: round a difference away

## Dependencies & Execution Order

- `ALG-AUTH` types come first; T002 also needs its warrants and its direct halt reader.
- T001 → T002 → T003 and T004. No adapter starts before T004, because each needs lost answers settled.
- T009 needs T003, which runs it every day, and the halt state.
- The rule tasks come last and need T001.
- The stories added by the full reading of the blueprint come after the tasks they name in *Needs*.

## Parallel Example

```text
After T003:  T009 beside T004
After T004:  T005, T006 and T008 (separate modules)
```

## Implementation Strategy

**First useful result**: T001, T002 and T004. A warranted effect happens once at a stand-in provider, and a lost answer is settled.
**Then** T003 and T009, then the adapters by value: notices, deployment, messages, purchases.
Real providers are not part of this list.
