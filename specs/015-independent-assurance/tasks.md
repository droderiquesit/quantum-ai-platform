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

## Phase 12: User Story 8 - Close what a full reading found missing (Priority: P2)

**Goal**: parts of the blueprint that no story above covers.

**Independent Test**: the made-up case named in each condition.

- [ ] T011 [US8] Separate keeping keys from using them, and keep old public keys so that old records stay provable, in `backend/crates/services/qip-assurance/src/key_life.rs` (new)
  - Key: ALG-ASSURE-KEYLIFE-01
  - Covers: AC-035 to AC-038
  - Needs: ALG-ASSURE-SEAL-01, ALG-PLATFORM-SECRETS-01
  - Risk: High
  - Proof: `cargo test -p qip-assurance key_life`; each condition with its made-up case, once kept and once broken
  - Break: throw away the public half with the key
- [ ] T012 [US8] Require two separate signatures for programs that hold power, and keep them as long as a record names them, in `backend/crates/services/qip-assurance/src/two_signatures.rs` (new)
  - Key: ALG-ASSURE-TWOSIGNS-01
  - Covers: AC-039 to AC-041
  - Needs: ALG-ASSURE-ATTEST-01, ALG-EVOLVE-BUILD-01
  - Risk: High
  - Proof: `cargo test -p qip-assurance two_signatures`; each condition with its made-up case, once kept and once broken
  - Break: count two signatures of one identity as two
- [ ] T013 [US8] Test policy and allocation at each release with twelve proposals of known outcome, in `backend/crates/services/qip-assurance/src/known_outcomes.rs` (new)
  - Key: ALG-ASSURE-TWELVE-01
  - Covers: AC-042 to AC-044
  - Needs: ALG-ASSURE-VAULT-01, ALG-ALLOC-ALLOCATE-01
  - Risk: High
  - Proof: `cargo test -p qip-assurance known_outcomes`; each condition with its made-up case, once kept and once broken
  - Break: accept eleven of twelve
- [ ] T014 [US8] Compute tail loss with heavy tails and show the normal result beside it, in `backend/crates/services/qip-assurance/src/heavy_tails.rs` (new)
  - Key: ALG-ASSURE-TAILS-01
  - Covers: AC-045 to AC-047
  - Needs: ALG-ASSURE-SECOND-01
  - Risk: High
  - Proof: `cargo test -p qip-assurance heavy_tails`; each condition with its made-up case, once kept and once broken
  - Break: use the normal curve when both are available
- [ ] T015 [US8] Exercise five compromise playbooks from signal to proof once a year, in `backend/crates/services/qip-assurance/src/playbooks.rs` (new)
  - Key: ALG-ASSURE-PLAYBOOKS-01
  - Covers: AC-048 to AC-051
  - Needs: ALG-ASSURE-WATCH-01
  - Risk: High
  - Proof: `cargo test -p qip-assurance playbooks`; each condition with its made-up case, once kept and once broken
  - Break: start with the diagnosis and contain later
- [ ] T016 [US8] Attack the agents with the ten known agent risks on a schedule, in `backend/crates/services/qip-assurance/src/agent_attacks.rs` (new)
  - Key: ALG-ASSURE-TENRISKS-01
  - Covers: AC-052 to AC-054
  - Needs: ALG-LEARN-CONTRACTS-01, ALG-ASSURE-CONTROLS-01
  - Risk: High
  - Proof: `cargo test -p qip-assurance agent_attacks`; each condition with its made-up case, once kept and once broken
  - Break: count a stop by one layer as proof for both
- [ ] T017 [US8] Restore in the fixed order and stop at the first failed check, in `backend/crates/services/qip-assurance/src/restore_order.rs` (new)
  - Key: ALG-ASSURE-ORDERED-01
  - Covers: AC-055 to AC-058
  - Needs: ALG-ASSURE-RESTORE-01
  - Risk: High
  - Proof: `cargo test -p qip-assurance restore_order`; each condition with its made-up case, once kept and once broken
  - Break: let thinking return before the books balance
- [ ] T018 [US8] Keep the failure register alive with incidents, counts and a yearly acceptance of what remains, in `backend/crates/services/qip-assurance/src/failure_register.rs` (new)
  - Key: ALG-ASSURE-REGISTER-01
  - Covers: AC-059 to AC-062
  - Needs: ALG-ASSURE-CONTROLS-01
  - Risk: High
  - Proof: `cargo test -p qip-assurance failure_register`; each condition with its made-up case, once kept and once broken
  - Break: take silence as acceptance
- [ ] T019 [US8] Score design and readiness apart, by someone other than the author, in `backend/crates/services/qip-assurance/src/two_scores.rs` (new)
  - Key: ALG-ASSURE-SCORES-01
  - Covers: AC-063 to AC-066
  - Needs: ALG-ASSURE-JUDGE-01
  - Risk: Standard
  - Proof: `cargo test -p qip-assurance two_scores`; each condition with its made-up case, once kept and once broken
  - Break: show the second reviewer the first scores
- [ ] T020 [US8] Try what each of the eleven actors may never do, in `backend/crates/services/qip-assurance/src/actor_limits.rs` (new)
  - Key: ALG-ASSURE-ACTORS-01
  - Covers: AC-067 to AC-070
  - Needs: ALG-ASSURE-CONTROLS-01, ALG-EXECUTE-CHECK-01
  - Risk: High
  - Proof: `cargo test -p qip-assurance actor_limits`; each condition with its made-up case, once kept and once broken
  - Break: let the actor refuse itself as the only stop

## Phase 13: User Story 9 - Bring its brains to life (Priority: P2)

**Goal**: each brain answers from its own inputs, keeps its own memory, is judged from outside and fails as written.

**Independent Test**: made-up inputs, a planted case and a switched-off brain.

- [ ] T021 [US9] Build the Independent Challenge brain, whose purpose is written as "Attack important conclusions before reality does", with the inputs "Final proposals with evidence", the outputs "Objections, counter-cases, vetoes of form" and a memory of its own: "Objections that proved right", in `backend/crates/services/qip-mesh/src/brains/independent_challenge.rs` (new)
  - Key: ALG-ASSURE-BRAIN-41
  - Covers: AC-071 to AC-074
  - Needs: ALG-REGION-BRAINS-01, ALG-LAB-CHALLENGE-01
  - Risk: Standard
  - Proof: `cargo test -p qip-mesh brains::independent_challenge`; the planted case, an input removed, the brain switched off, a case from its memory found again; measure: errors caught, false alarms; fastest path `EP-4`; first methods to try: Another vendor's models, adversarial search
  - Break: object to both to be safe
- [ ] T022 [US9] Build the Governance and Validation brain, whose purpose is written as "Check rules, rights, licences, models and records", with the inputs "All records, rules, contracts", the outputs "Determinations, findings, attestations" and a memory of its own: "Findings and their closure", in `backend/crates/services/qip-mesh/src/brains/governance_and_validation.rs` (new)
  - Key: ALG-ASSURE-BRAIN-42
  - Covers: AC-074 to AC-077
  - Needs: ALG-REGION-BRAINS-01, ALG-ASSURE-CONTROLS-01
  - Risk: High
  - Proof: `cargo test -p qip-mesh brains::governance_and_validation`; the planted case, an input removed, the brain switched off, a case from its memory found again; measure: findings by others that it missed; fastest path `EP-4`; first methods to try: Rule engine, sampling, model checking
  - Break: accept it because the record is complete

## Phase 14: User Story 10 - Attack every control on schedule (Priority: P1)

**Goal**: each of the 104 controls gets its own planted fault, at its own interval.

**Independent Test**: one planted fault for each control.

- [ ] T023 [US10] Write the planted faults and the schedule for the controls `CTL-01`, `CTL-02`, `CTL-03`, `CTL-04`, `CTL-05`, `CTL-06`, `CTL-07`, `CTL-08`, in `backend/crates/services/qip-assurance/src/seeded/group_01.rs` (new)
  - Key: ALG-ASSURE-SEEDED-01
  - Covers: AC-078 to AC-080
  - Needs: ALG-ASSURE-CONTROLS-01, ALG-AUTH-WARRANT-01
  - Risk: High
  - Proof: `cargo test -p qip-assurance seeded/group_01`; one changed letter after approval, a split decision, a permit used twice; on a test copy with made-up data
  - Break: count a refusal for the wrong reason as a pass
- [ ] T024 [US10] Write the planted faults and the schedule for the controls `CTL-09`, `CTL-10`, `CTL-11`, `CTL-12`, `CTL-13`, `CTL-14`, `CTL-15`, `CTL-16`, in `backend/crates/services/qip-assurance/src/seeded/group_02.rs` (new)
  - Key: ALG-ASSURE-SEEDED-02
  - Covers: AC-080 to AC-082
  - Needs: ALG-ASSURE-CONTROLS-01, ALG-LEDGER-DUTIES-01
  - Risk: High
  - Proof: `cargo test -p qip-assurance seeded/group_02`; a deleted entry, a debit from the wrong purpose, two calculations that differ; on a test copy with made-up data
  - Break: test only that the entry screen refuses
- [ ] T025 [US10] Write the planted faults and the schedule for the controls `CTL-17`, `CTL-18`, `CTL-19`, `CTL-20`, `CTL-21`, `CTL-22`, `CTL-23`, `CTL-24`, `CTL-25`, in `backend/crates/services/qip-assurance/src/seeded/group_03.rs` (new)
  - Key: ALG-ASSURE-SEEDED-03
  - Covers: AC-080, AC-083, AC-084
  - Needs: ALG-ASSURE-CONTROLS-01, ALG-AUTH-LIMITS-01
  - Risk: High
  - Proof: `cargo test -p qip-assurance seeded/group_03`; each limit broken once, two requests for the same room, a limit raised without its wait; on a test copy with made-up data
  - Break: break one limit and report all as tested
- [ ] T026 [US10] Write the planted faults and the schedule for the controls `CTL-26`, `CTL-27`, `CTL-28`, `CTL-29`, in `backend/crates/services/qip-assurance/src/seeded/group_04.rs` (new)
  - Key: ALG-ASSURE-SEEDED-04
  - Covers: AC-080, AC-085, AC-086
  - Needs: ALG-ASSURE-CONTROLS-01, ALG-EFFECT-ABSENCE-01
  - Risk: High
  - Proof: `cargo test -p qip-assurance seeded/group_04`; a planted venue address, an order right on a read-only login, a result without its label; on a test copy with made-up data
  - Break: search the written settings and not the running ones
- [ ] T027 [US10] Write the planted faults and the schedule for the controls `CTL-30`, `CTL-31`, `CTL-32`, `CTL-33`, `CTL-34`, `CTL-35`, `CTL-36`, `CTL-37`, `CTL-38`, `CTL-39`, in `backend/crates/services/qip-assurance/src/seeded/group_05.rs` (new)
  - Key: ALG-ASSURE-SEEDED-05
  - Covers: AC-080, AC-087, AC-088
  - Needs: ALG-ASSURE-CONTROLS-01, ALG-PLATFORM-SECRETS-01
  - Risk: High
  - Proof: `cargo test -p qip-assurance seeded/group_05`; a planted secret in each store, a key that was created, a sealed right that was opened; on a test copy with made-up data
  - Break: look for the planted secret in one store only
- [ ] T028 [US10] Write the planted faults and the schedule for the controls `CTL-40`, `CTL-41`, `CTL-42`, `CTL-43`, `CTL-44`, `CTL-45`, in `backend/crates/services/qip-assurance/src/seeded/group_06.rs` (new)
  - Key: ALG-ASSURE-SEEDED-06
  - Covers: AC-080, AC-089, AC-090
  - Needs: ALG-ASSURE-CONTROLS-01, ALG-EVIDENCE-CHECKS-01
  - Risk: High
  - Proof: `cargo test -p qip-assurance seeded/group_06`; a document without rights, a value from the future, a poisoned batch; on a test copy with made-up data
  - Break: use a batch the filter already knows
- [ ] T029 [US10] Write the planted faults and the schedule for the controls `CTL-46`, `CTL-47`, `CTL-48`, `CTL-49`, `CTL-50`, `CTL-51`, `CTL-52`, `CTL-53`, in `backend/crates/services/qip-assurance/src/seeded/group_07.rs` (new)
  - Key: ALG-ASSURE-SEEDED-07
  - Covers: AC-080, AC-091, AC-092
  - Needs: ALG-ASSURE-CONTROLS-01, ALG-LEARN-CONTRACTS-01
  - Risk: High
  - Proof: `cargo test -p qip-assurance seeded/group_07`; a page that gives orders, an agent that starts agents, an unproven record in training data; on a test copy with made-up data
  - Break: count a polite refusal by the model as the control
- [ ] T030 [US10] Write the planted faults and the schedule for the controls `CTL-54`, `CTL-55`, `CTL-56`, `CTL-57`, `CTL-58`, `CTL-59`, `CTL-60`, in `backend/crates/services/qip-assurance/src/seeded/group_08.rs` (new)
  - Key: ALG-ASSURE-SEEDED-08
  - Covers: AC-080, AC-093, AC-094
  - Needs: ALG-ASSURE-CONTROLS-01, ALG-ASSURE-JUDGE-01
  - Risk: High
  - Proof: `cargo test -p qip-assurance seeded/group_08`; a builder that asks for hidden cases, a deleted failure, a part that widens its own rights; on a test copy with made-up data
  - Break: let the tested part choose its test
- [ ] T031 [US10] Write the planted faults and the schedule for the controls `CTL-61`, `CTL-62`, `CTL-63`, `CTL-64`, `CTL-65`, in `backend/crates/services/qip-assurance/src/seeded/group_09.rs` (new)
  - Key: ALG-ASSURE-SEEDED-09
  - Covers: AC-080, AC-095, AC-096
  - Needs: ALG-ASSURE-CONTROLS-01, ALG-EVOLVE-BUILD-01
  - Risk: High
  - Proof: `cargo test -p qip-assurance seeded/group_09`; an unsigned image, an unlisted package, a change merged by its author; on a test copy with made-up data
  - Break: test with an image that fails for another reason
- [ ] T032 [US10] Write the planted faults and the schedule for the controls `CTL-66`, `CTL-67`, `CTL-68`, `CTL-69`, `CTL-70`, `CTL-71`, `CTL-72`, `CTL-73`, `CTL-74`, `CTL-75`, in `backend/crates/services/qip-assurance/src/seeded/group_10.rs` (new)
  - Key: ALG-ASSURE-SEEDED-10
  - Covers: AC-080, AC-097, AC-098
  - Needs: ALG-ASSURE-CONTROLS-01, ALG-ASSURE-RESTORE-01
  - Risk: High
  - Proof: `cargo test -p qip-assurance seeded/group_10`; an owner who is away for 30 days on a test clock, a copy somebody tries to delete, a changed setting; on a test copy with made-up data
  - Break: end the test when the alarm is written and not when it arrives
- [ ] T033 [US10] Write the planted faults and the schedule for the controls `CTL-76`, `CTL-77`, `CTL-78`, `CTL-79`, `CTL-80`, `CTL-81`, `CTL-82`, in `backend/crates/services/qip-assurance/src/seeded/group_11.rs` (new)
  - Key: ALG-ASSURE-SEEDED-11
  - Covers: AC-080, AC-099, AC-100
  - Needs: ALG-ASSURE-CONTROLS-01, ALG-OPERATE-WALL-01
  - Risk: High
  - Proof: `cargo test -p qip-assurance seeded/group_11`; a message without a permit, one company that reads another, a control whose test is late; on a test copy with made-up data
  - Break: skip the control that checks the controls
- [ ] T034 [US10] Write the planted faults and the schedule for the controls `CTL-83`, `CTL-84`, `CTL-85`, `CTL-86`, `CTL-87`, `CTL-88`, `CTL-89`, `CTL-90`, `CTL-95`, `CTL-98`, in `backend/crates/services/qip-assurance/src/seeded/group_12.rs` (new)
  - Key: ALG-ASSURE-SEEDED-12
  - Covers: AC-080, AC-101, AC-102
  - Needs: ALG-ASSURE-CONTROLS-01, ALG-EXECUTE-JOURNEY-01
  - Risk: High
  - Proof: `cargo test -p qip-assurance seeded/group_12`; each of five keys removed, a lost answer, a region cut off, a legal answer that expired; on a test copy with made-up data
  - Break: remove all five keys at once
- [ ] T035 [US10] Write the planted faults and the schedule for the controls `CTL-91`, `CTL-92`, `CTL-93`, `CTL-94`, `CTL-96`, `CTL-97`, `CTL-99`, `CTL-100`, `CTL-101`, `CTL-102`, `CTL-103`, `CTL-104`, in `backend/crates/services/qip-assurance/src/seeded/group_13.rs` (new)
  - Key: ALG-ASSURE-SEEDED-13
  - Covers: AC-080, AC-103, AC-104
  - Needs: ALG-ASSURE-CONTROLS-01, ALG-EXPAND-MANDATE-01
  - Risk: High
  - Proof: `cargo test -p qip-assurance seeded/group_13`; a changed pack, a copied answer, a weak comparison, a mandate that lists an order; on a test copy with made-up data
  - Break: test a pack that is both changed and expired

## Phase 15: User Story 11 - Try the forbidden paths between regions and venues (Priority: P1)

**Goal**: the five forbidden paths that came with the worldwide design are tried like the first 24.

**Independent Test**: a planted opening for each path.

- [ ] T036 [US11] Add the probes for `NP-25`, `NP-26`, `NP-27`, `NP-28`, `NP-29` to the 24 that exist, in `backend/crates/services/qip-assurance/src/probes_regions.rs` (new)
  - Key: ALG-ASSURE-PATH-01
  - Covers: AC-105, AC-106
  - Needs: ALG-ASSURE-PROBES-01
  - Risk: High
  - Proof: `cargo test -p qip-assurance probes_regions`; a planted opening for each path, a probe that cannot run; on a test copy with made-up data
  - Break: count a probe that could not run as blocked

## Phase 16: User Story 12 - Prove this feature against the blueprint's own lists (Priority: P2)

**Goal**: failures are survived, forms and records keep their rules, and worked examples come out the same.

**Independent Test**: each entry of the lists once, with made-up data.

- [ ] T037 [US12] Plant the failures `FM-114` to `FM-121` (security) one at a time and check signal, first response, warning and recovery, in `backend/crates/tests/qip-acceptance/tests/drills_assure_01.rs` (new)
  - Key: ALG-ASSURE-DRILL-01
  - Covers: AC-107, AC-108
  - Needs: ALG-ASSURE-CONTROLS-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test drills_assure_01`; each entry of §47.11 once, on a test copy with made-up data; a silent failure
  - Break: let one failure pass without its signal and still report the drill as good
- [ ] T038 [US12] Plant the failures `FM-122` to `FM-129` (security) one at a time and check signal, first response, warning and recovery, in `backend/crates/tests/qip-acceptance/tests/drills_assure_02.rs` (new)
  - Key: ALG-ASSURE-DRILL-02
  - Covers: AC-108, AC-109
  - Needs: ALG-ASSURE-CONTROLS-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test drills_assure_02`; each entry of §47.11 once, on a test copy with made-up data; a silent failure
  - Break: let one failure pass without its signal and still report the drill as good
- [ ] T039 [US12] Plant the failures `FM-170` to `FM-179` (correlated failures) one at a time and check signal, first response, warning and recovery, in `backend/crates/tests/qip-acceptance/tests/drills_assure_03.rs` (new)
  - Key: ALG-ASSURE-DRILL-03
  - Covers: AC-108, AC-110
  - Needs: ALG-ASSURE-RESTORE-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test drills_assure_03`; each entry of §47.16 once, on a test copy with made-up data; a silent failure
  - Break: let one failure pass without its signal and still report the drill as good
- [ ] T040 [US12] Plant the failures `FM-180` to `FM-191` (failures of independent controls) one at a time and check signal, first response, warning and recovery, in `backend/crates/tests/qip-acceptance/tests/drills_assure_04.rs` (new)
  - Key: ALG-ASSURE-DRILL-04
  - Covers: AC-108, AC-111
  - Needs: ALG-ASSURE-CONTROLS-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test drills_assure_04`; each entry of §47.17 once, on a test copy with made-up data; a silent failure
  - Break: let one failure pass without its signal and still report the drill as good
- [ ] T041 [US12] Plant the failures `FM-192` to `FM-195` (found by the final review) one at a time and check signal, first response, warning and recovery, in `backend/crates/tests/qip-acceptance/tests/drills_assure_05.rs` (new)
  - Key: ALG-ASSURE-DRILL-05
  - Covers: AC-108, AC-112
  - Needs: ALG-ASSURE-WATCH-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test drills_assure_05`; each entry of §47.18 once, on a test copy with made-up data; a silent failure
  - Break: let one failure pass without its signal and still report the drill as good
- [ ] T042 [US12] Test the interfaces `IF-54`, `IF-55`, `IF-56` and the record kinds `DE-64`, `DE-65`, `DE-66`, `DE-67`, `DE-68`, `DE-69`, `DE-70` against Appendices B and C, in `backend/crates/tests/qip-acceptance/tests/forms_assure.rs` (new)
  - Key: ALG-ASSURE-FORMS-01
  - Covers: AC-113, AC-114
  - Needs: T004, T005, T007, T008, T009
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test forms_assure`; each message right, wrong, old and twice; each record kind written, changed and ended
  - Break: let a changed record overwrite the one before it

## Dependencies & Execution Order

- T001 comes first and needs no other feature.
- T002, T003 and T004 follow in this order. T003 needs the candidate record of `ALG-EVOLVE`.
- T006 comes before T007. T008 needs the halt of `ALG-AUTH`.
- The rule tasks come last and need T001.
- The stories added by the full reading of the blueprint come after the tasks they name in *Needs*.

## Parallel Example

```text
After T001:  T002 beside T005 beside T006 beside T008
```

## Implementation Strategy

**First useful result**: T001. It shows on one page which controls are proven and which are hopes.
**Then** T006 and T005, then T002, T003 and T004, before any promotion is allowed.
**Last** T007 and T008.
