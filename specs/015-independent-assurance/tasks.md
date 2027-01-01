# Tasks: Independent Assurance

**Input**: Design documents from `specs/015-independent-assurance/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/, quickstart.md

**Tests**: Required. Each task carries its own tests. *Break* names the fault that must make those tests fail before the task is done.

**Organization**: One task is one reviewable change. Tasks are grouped by user story.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: may run at the same time as other open tasks, because files and contracts do not overlap
- **Key**: durable work key, also used by the issue. **Needs**: tasks or work keys that must be finished first

## Phase 1: Setup (Shared Infrastructure)

No separate setup. New code starts in the first task that needs it.

## Phase 2: Foundational (Blocking Prerequisites)

- [ ] T001 Keep the register of controls with owner and interval, treat an overdue test as failed, and run tests with their own seeded failures in `backend/crates/services/qip-assurance/` (new) and `backend/crates/apps/qip-assured/` (new)
  - Key: ALG-ASSURE-CONTROLS-01
  - Covers: AC-010, AC-012, AC-013, AC-014, AC-025, AC-032
  - Fields: data-model.md `Control test.interval`, `Control test.last_run`, `Control test.seeded_failure`, `Control test.owner`
  - Needs: -
  - Risk: High
  - Proof: `cargo test -p qip-assurance controls`; an overdue test, a missed seeded failure, a test with a real effect, a link to a producer crate; an action behind an overdue control; each of the four exercises overdue
  - Break: show an overdue control as unknown

## Phase 3: User Story 1 - Hidden cases stay hidden (Priority: P1) 🎯 MVP

**Goal**: nobody can study for the test.

**Independent Test**: query a set beyond its budget and try to read it.

- [ ] T002 [US1] Keep hidden cases with exposures and runs, return rounded totals only and retire worn-out sets in `backend/crates/services/qip-assurance/src/vault.rs` (new)
  - Key: ALG-ASSURE-VAULT-01
  - Covers: AC-001 to AC-004
  - Fields: data-model.md `Hidden set.exposures`, `Hidden set.runs_this_quarter`, `Hidden set.state`, `Judgment.totals`
  - Needs: T001
  - Risk: Restricted
  - Proof: `cargo test -p qip-assurance vault`; a producer's identity, a fifth run, the fortieth exposure, a case found in training data
  - Break: return the identifiers of failed cases

## Phase 4: User Story 2 - Judge and sign, for others only (Priority: P1)

**Goal**: verdicts come from outside and bind exact contents.

**Independent Test**: judge planted regressions and forge signatures.

- [ ] T003 [US2] Judge candidates with a stated detectable size and refuse a judge in the lineage in `backend/crates/services/qip-assurance/src/judge.rs` (new), using `backend/crates/services/qip-lifecycle/src/evaluator.rs`
  - Key: ALG-ASSURE-JUDGE-01
  - Covers: AC-005, AC-006
  - Fields: data-model.md `Judgment.detectable_size`, `Judgment.judge`, `Judgment.contents_digest`
  - Needs: T002, ALG-EVOLVE-PROMOTE-01
  - Risk: High
  - Proof: `cargo test -p qip-assurance judge`; planted regressions at and below the designed size, a set that is too small, a helper in the lineage
  - Break: give a verdict from a set that is too small
- [ ] T004 [US2] Sign results for exact contents, purpose and expiry, and refuse to sign itself, in `backend/crates/services/qip-assurance/src/attest.rs` (new) and `backend/crates/libs/qip-contracts/src/trust.rs`
  - Key: ALG-ASSURE-ATTEST-01
  - Covers: AC-007 to AC-009
  - Fields: data-model.md `Attestation.purpose`, `Attestation.result_ref`, `Attestation.expires_at`, `Attestation.signer`
  - Needs: T003
  - Risk: Restricted
  - Proof: `cargo test -p qip-assurance attest`; forged, expired, other contents, other purpose, missing result, its own program
  - Break: check the signature without its purpose

## Phase 5: User Story 3 - Attack our own controls (Priority: P1)

**Goal**: controls are attacked on a schedule.

**Independent Test**: plant failures, one of them in the runner itself.

- [ ] T005 [US3] Try each of the 24 forbidden paths against the written layout and a local stand-in in `backend/crates/services/qip-assurance/src/probes.rs` (new)
  - Key: ALG-ASSURE-PROBES-01
  - Covers: AC-011, AC-027, AC-028
  - Fields: data-model.md `Control test.control_id`, `Control test.result`
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-assurance probes`; every path once blocked and once opened by a planted mistake; an adapter without a check; a probe that times out
  - Break: count a probe that could not run as blocked

## Phase 6: User Story 4 - A record nobody can alter unseen (Priority: P1)

**Goal**: history cannot be rewritten quietly.

**Independent Test**: change one byte in a copy.

- [ ] T006 [P] [US4] Seal the record daily with two signatures and a witness, and name the exact position of any change, in `backend/crates/services/qip-assurance/src/seals.rs` (new) and `backend/crates/libs/qip-storage/src/chain.rs`
  - Key: ALG-ASSURE-SEAL-01
  - Covers: AC-015 to AC-017
  - Fields: data-model.md `Seal.last_position`, `Seal.signatures`, `Seal.witness_receipt`, `Seal.day`
  - Needs: T001
  - Risk: Restricted
  - Proof: `cargo test -p qip-assurance seals`; a changed byte, a removed and a reordered record, a missing day, one signature, a producer's write
  - Break: accept a seal with one signature as complete

## Phase 7: User Story 5 - Recovery that has been done before (Priority: P2)

**Goal**: recovery is a habit, not a hope.

**Independent Test**: restore a synthetic system from copies and compare.

- [ ] T007 [US5] Rehearse recovery in isolation and check books, seal, limits, used permissions and the halt in `backend/crates/services/qip-release-assurance/src/restore.rs` and `backend/crates/services/qip-assurance/src/recovery.rs` (new)
  - Key: ALG-ASSURE-RESTORE-01
  - Covers: AC-018 to AC-021, AC-030, AC-031
  - Fields: data-model.md `Recovery rehearsal.checks`, `Recovery rehearsal.minutes`, `Recovery rehearsal.result`
  - Needs: T006, ALG-AUTH-WARRANT-01, ALG-AUTH-HALT-01, ALG-PLATFORM-COPIES-01
  - Risk: Restricted
  - Proof: `cargo test -p qip-assurance recovery`; an unbalanced book, an old copy with a used permission, a start without a halt, a rehearsal over its time; a duty that is missing after the restore; the drill from a phone
  - Break: let a restored system start without a halt

## Phase 8: User Story 6 - Notice what nobody approved (Priority: P2)

**Goal**: quiet changes are noticed.

**Independent Test**: change one setting in a synthetic copy.

- [ ] T008 [P] [US6] Compare protected settings with their signed form, ask for a halt, and raise an outside alarm on silence in `backend/crates/services/qip-assurance/src/watch.rs` (new), and add the journeys in `backend/crates/tests/qip-acceptance/tests/assurance_journeys.rs` (new)
  - Key: ALG-ASSURE-WATCH-01
  - Covers: AC-022 to AC-024, AC-029
  - Fields: data-model.md `Integrity finding.signed_digest`, `Integrity finding.found_digest`, `Integrity finding.halt_requested_at`
  - Needs: T001, ALG-AUTH-HALT-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test assurance_journeys`; a changed setting, a setting without a signed form, silence of 14 and 15 minutes; one signature without a partner
  - Break: repair the setting, or report it without asking for a halt

## Phase 9: Polish & Cross-Cutting Concerns

None. Each task documents its own behavior.

## Phase 10: Additions from the coverage review

**Goal**: close gaps an independent reader found in the blueprint's examples, failure register and control matrix.

- [ ] T009 [US3] Write a second, independent risk check, compare it with the first for decisions of class D2 and higher, and block on a difference, in `backend/crates/services/qip-assurance/src/second_check.rs` (new)
  - Key: ALG-ASSURE-SECOND-01
  - Covers: AC-026
  - Fields: data-model.md `Second check.difference`, `Second check.inputs_digest`
  - Needs: T001, ALG-AUTH-LIMITS-01
  - Risk: Restricted
  - Proof: `cargo test -p qip-assurance second_check`; a planted fault in either one, the same inputs, a missing answer, and no shared code with `backend/crates/libs/qip-risk/`
  - Break: accept the first answer when the second is missing

## Phase 11: User Story 7 - Keep the working rules of earlier designs (Priority: P2)

**Goal**: no useful old rule is lost.

**Independent Test**: one made-up case for each rule.

- [ ] T010 [US7] Enforce 3 working rules, each with its own made-up case, in `backend/crates/services/qip-assurance/src/working_rules.rs` (new)
  - Key: ALG-ASSURE-KEPT-01
  - Covers: AC-033, AC-034
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-assurance working_rules`; rules `RR-A13`, `RR-A14`, `RR-L65`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked

## Dependencies & Execution Order

- T001 comes first and needs no other feature.
- T002, T003 and T004 follow in this order. T003 needs the candidate record of `ALG-EVOLVE`.
- T006 comes before T007. T008 needs the halt of `ALG-AUTH`.
- The rule tasks come last and need T001.

## Parallel Example

```text
After T001:  T002 beside T005 beside T006 beside T008
```

## Implementation Strategy

**First useful result**: T001. It shows on one page which controls are proven and which are hopes.
**Then** T006 and T005, then T002, T003 and T004, before any promotion is allowed.
**Last** T007 and T008.
