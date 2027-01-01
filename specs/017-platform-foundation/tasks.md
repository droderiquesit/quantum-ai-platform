# Tasks: Platform Foundation

**Input**: Design documents from `specs/017-platform-foundation/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/, quickstart.md

**Tests**: Required. Each task carries its own tests. *Break* names the fault that must make those tests fail before the task is done.

**Organization**: One task is one reviewable change. Tasks are grouped by user story.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: may run at the same time as other open tasks, because files and contracts do not overlap
- **Key**: durable work key, also used by the issue. **Needs**: tasks or work keys that must be finished first

## Phase 1: Setup (Shared Infrastructure)

No separate setup. New code starts in the first task that needs it.

## Phase 2: Foundational (Blocking Prerequisites)

None.

## Phase 3: User Story 1 - Work that survives a restart (Priority: P1) 🎯 MVP

**Goal**: long work survives everything.

**Independent Test**: kill a workflow at every step.

- [ ] T001 [US1] Store definitions and runs with keyed steps, timers, human tasks, compensation and escalation in `backend/crates/services/qip-workflow/` (new), and add the journeys in `backend/crates/tests/qip-acceptance/tests/platform_journeys.rs` (new)
  - Key: ALG-PLATFORM-WORKFLOW-01
  - Covers: AC-001 to AC-005
  - Fields: data-model.md `Workflow definition.steps`, `Workflow definition.owner`, `Workflow definition.stop_when`, `Workflow run.definition_version`, `Workflow run.timer_at`
  - Needs: -
  - Risk: High
  - Proof: `cargo test -p qip-workflow`, `cargo test -p qip-acceptance --test platform_journeys`; a kill at every step, two workers on one step, a wait of a year on a test clock, a new version during a run, each part of a definition missing
  - Break: run a step again after a restart without its key

## Phase 4: User Story 2 - Messages that are not lost (Priority: P1)

**Goal**: parts never disagree about what happened.

**Independent Test**: crash between the record and the message.

- [ ] T002 [US2] Write state and message together, and handle each message once for its effect, in `backend/crates/libs/qip-events/src/outbox.rs` (new)
  - Key: ALG-PLATFORM-OUTBOX-01
  - Covers: AC-006, AC-007, AC-033
  - Fields: data-model.md `Message.event_id`, `Message.subject`, `Message.payload_digest`
  - Needs: -
  - Risk: High
  - Proof: `cargo test -p qip-events outbox`; 1,000 crashes between record and message, doubles, wrong order; a version that breaks an old reader
  - Break: send the message before the state is stored
- [ ] T003 [US2] Refuse unknown forms, and keep dead letters with owner, age limit and replay, in `backend/crates/libs/qip-events/src/dead_letter.rs` (new) and `backend/crates/libs/qip-events/src/event_fabric/schema_id.rs`
  - Key: ALG-PLATFORM-DEADLETTER-01
  - Covers: AC-008, AC-009
  - Fields: data-model.md `Dead letter.owner`, `Dead letter.first_seen`, `Message.schema_version`
  - Needs: T002
  - Risk: Standard
  - Proof: `cargo test -p qip-events dead_letter`; an unknown version, a message without an owner, one second past each of the three limits, a replay that fails again
  - Break: drop a message of an unknown form

## Phase 5: User Story 3 - Accounts and secrets under control (Priority: P1)

**Goal**: no door is forgotten.

**Independent Test**: compare the register with a synthetic bill.

- [ ] T004 [P] [US3] Register accounts without secrets, check recovery and renewals daily, and compare with bills and identities in `backend/crates/services/qip-accounts/` (new)
  - Key: ALG-PLATFORM-ACCOUNTS-01
  - Covers: AC-010 to AC-012, AC-029
  - Fields: data-model.md `Account.holder`, `Account.recovery_via`, `Account.renews_on`, `Account.tier`, `Account.administrators`
  - Needs: ALG-LEDGER-DUTIES-01
  - Risk: High
  - Proof: `cargo test -p qip-accounts`; a secret in each field, a circle of recovery, one mailbox for most important accounts, an unknown charge, an unused account at 90 days; a provider without a plan
  - Break: accept a circle that contains only accounts of tier A
- [ ] T005 [P] [US3] Replace secrets with an overlap, tie each to one account and user, and find canaries in every store, in `backend/crates/libs/qip-core/src/secret.rs` and `scripts/check-secrets.sh`
  - Key: ALG-PLATFORM-SECRETS-01
  - Covers: AC-013, AC-014, AC-028
  - Fields: data-model.md `Secret reference.consumer`, `Secret reference.overlap_until`, `Secret reference.canary`
  - Needs: T004
  - Risk: Restricted
  - Proof: `cargo test -p qip-core secret`, `./scripts/check-secrets.sh`; requests during an overlap, a canary in a log, a trace, a record and a prompt, two users for one secret; a replaced key with work in progress
  - Break: stop using the old version before the overlap ends

## Phase 6: User Story 4 - See everything, leak nothing (Priority: P1)

**Goal**: one trail, no leaks, and silence is heard.

**Independent Test**: follow one request, then silence the telemetry.

- [ ] T006 [P] [US4] Carry one identifier from request to ledger and remove sensitive values at the source in `backend/crates/libs/qip-observability/src/redact.rs` (new) and `backend/crates/libs/qip-observability/src/trace.rs`
  - Key: ALG-PLATFORM-TRACE-01
  - Covers: AC-015, AC-016
  - Fields: data-model.md `Message.causation_id`
  - Needs: T002, ALG-EFFECT-RECON-01
  - Risk: High
  - Proof: `cargo test -p qip-observability`, `cargo test -p qip-acceptance --test platform_journeys trail`; one request across every part, a secret in a message, a label and an error text
  - Break: remove values after they are written
- [ ] T007 [US4] Treat 15 minutes without telemetry as a failure that stops new exposure, and measure objectives from outside with owner and runbook, in `backend/crates/libs/qip-observability/src/silence.rs` (new) and `backend/crates/libs/qip-observability/src/slo.rs`, with the alarms of the provider in `infrastructure/terraform/modules/observability/main.tf`
  - Key: ALG-PLATFORM-SILENCE-01
  - Covers: AC-017, AC-018, AC-032, AC-034
  - Fields: data-model.md `Objective.measured_by`, `Objective.owner`, `Objective.runbook`
  - Needs: T006, ALG-AUTH-HALT-01
  - Risk: High
  - Proof: `cargo test -p qip-observability silence`; 14 and 15 minutes, one silent part among many, an objective measured by itself, an alarm without a runbook; telemetry lost during model calls; each of the five with the platform stopped; `terraform test` in the module fails when one of the five alarms is removed
  - Break: count silence as health

## Phase 7: User Story 5 - Doors and walls that are checked (Priority: P2)

**Goal**: written walls are tested walls.

**Independent Test**: test the written layout with planted mistakes.

- [ ] T008 [P] [US5] Test the written layout of areas, identities and entrances with one planted mistake for each rule, and write down where it differs from the blueprint, in `backend/crates/tests/qip-acceptance/tests/layout_rules.rs` (new) and `infrastructure/terraform/modules/trust-zones`, `infrastructure/terraform/modules/identity` and `infrastructure/terraform/modules/iap-run`
  - Key: ALG-PLATFORM-LAYOUT-01
  - Covers: AC-019, AC-021
  - Needs: -
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test layout_rules`, `terraform validate`; a public entrance, a route out, a standing right, a key file, two joined areas, and the correct layout accepted
  - Break: refuse everything, so that the correct layout fails
- [ ] T009 [P] [US5] Build the list of allowed destinations from the source register, matched exactly and with size limits, in `infrastructure/egress/envoy.yaml` and `infrastructure/terraform/modules/egress-proxy`
  - Key: ALG-PLATFORM-DOOR-01
  - Covers: AC-020
  - Needs: ALG-EVIDENCE-REGISTER-01
  - Risk: Restricted
  - Proof: `cargo test -p qip-acceptance --test egress`; a name that contains an allowed name, a subdomain, an address, a blocked source, an answer over the limit
  - Break: match a part of the name
- [ ] T010 [US5] Compare a saved live state with the reviewed layout each day and report differences with an owner in `backend/crates/services/qip-accounts/src/drift.rs` (new)
  - Key: ALG-PLATFORM-DRIFT-01
  - Covers: AC-022, AC-030
  - Fields: data-model.md `Drift finding.reviewed_digest`, `Drift finding.live_digest`, `Drift finding.owner`
  - Needs: T008, T004
  - Risk: Standard
  - Proof: `cargo test -p qip-accounts drift`; a changed, an added and a removed setting from synthetic files, and an unreadable file; a raised limit in a synthetic state
  - Break: report no difference when the live state cannot be read

## Phase 8: User Story 6 - Copies that nobody can erase (Priority: P2)

**Goal**: copies outlive an attacker.

**Independent Test**: try to delete a copy with every identity.

- [ ] T011 [P] [US6] Describe copies in another project and region that their maker cannot delete, check them daily, and rehearse a full rebuild locally, in `infrastructure/terraform/modules/backup` and `backend/crates/services/qip-accounts/src/copies.rs` (new)
  - Key: ALG-PLATFORM-COPIES-01
  - Covers: AC-023 to AC-025, AC-031, AC-035
  - Fields: data-model.md `Copy.location`, `Copy.checked_at`
  - Needs: T008
  - Risk: High
  - Proof: `cargo test -p qip-accounts copies`, `cargo test -p qip-acceptance --test layout_rules copies`; a maker with a right to delete, a shortened period, a late and an unreadable copy, a rebuild from the written steps; a flaw dated after the last clean image; a copy that restores to the same commit
  - Break: give the maker the right to delete

## Phase 9: Polish & Cross-Cutting Concerns

None. Each task documents its own behavior.

## Phase 10: Additions from the coverage review

**Goal**: close gaps an independent reader found in the blueprint's examples, failure register and control matrix.

- [ ] T012 [US3] Describe sealed emergency access, raised rights that end after 60 minutes, and the quarterly review of rights, and rehearse them on synthetic identities in `backend/crates/services/qip-accounts/src/elevation.rs` (new) and `infrastructure/terraform/modules/identity`
  - Key: ALG-PLATFORM-BREAKGLASS-01
  - Covers: AC-026, AC-027
  - Fields: data-model.md `Elevation.ends_at`, `Elevation.notified_ways`
  - Needs: T004, ALG-EFFECT-NOTICE-01, T008
  - Risk: Restricted
  - Proof: `cargo test -p qip-accounts elevation`, `terraform validate`; 60 minutes and one second, one way silent, a right without a review for a quarter
  - Break: let raised rights last until somebody ends them

## Phase 11: User Story 7 - Technology that looks after itself (Priority: P3)

**Goal**: trouble is met before it arrives.

**Independent Test**: a synthetic history with a full quota, an ending certificate and a failing part.

- [ ] T013 [US7] Forecast limited resources, open work before an end, and run only listed repairs against stand-ins with check, undo and a limit of attempts, in `backend/crates/services/qip-accounts/src/upkeep.rs` (new)
  - Key: ALG-PLATFORM-UPKEEP-01
  - Covers: AC-036 to AC-040
  - Fields: data-model.md `Resource forecast.limit`, `Resource forecast.owner`, `Listed repair.undo`, `Listed repair.check`, `Listed repair.attempts`
  - Needs: T004, T007, T010, ALG-AUTH-STANDING-01
  - Risk: Restricted
  - Proof: `cargo test -p qip-accounts upkeep`; a quota that fills in 20 days, a certificate inside its lead time, an unknown end, a repair that fails three times, a repair without an undo, a fault that is not listed
  - Break: run a repair that is not on the list

## Phase 12: User Story 8 - Keep the working rules of earlier designs (Priority: P2)

**Goal**: no useful old rule is lost.

**Independent Test**: one made-up case for each rule.

- [ ] T014 [US8] Enforce 8 working rules, each with its own made-up case, in `backend/crates/tests/qip-acceptance/tests/working_rules_1.rs` (new)
  - Key: ALG-PLATFORM-KEPT-01
  - Covers: AC-041
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test working_rules_1`; rules `RR-A06`, `RR-A07`, `RR-A08`, `RR-A09`, `RR-A10`, `RR-A11`, `RR-A12`, `RR-A20`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked
- [ ] T015 [US8] Enforce 7 working rules, each with its own made-up case, in `backend/crates/tests/qip-acceptance/tests/working_rules_2.rs` (new)
  - Key: ALG-PLATFORM-KEPT-02
  - Covers: AC-042, AC-043
  - Needs: T014
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test working_rules_2`; rules `RR-A25`, `RR-A29`, `RR-A30`, `RR-A33`, `RR-A34`, `RR-A36`, `RR-A37`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked

## Dependencies & Execution Order

- T001 and T002 need nothing and can start at once. No task of another feature is blocked by them; purchases, monthly closing and ventures move onto them once they exist.
- T003 and T006 need T002. T007 needs T006 and the halt of `ALG-AUTH`.
- T008 needs nothing. T010 and T011 follow it. T009 needs the source register of `ALG-EVIDENCE`. T013 comes last.
- The rule tasks come last and need T001.

## Parallel Example

```text
At the start:    T001 beside T002 beside T008
After T002:    T003 beside T006 beside T004
```

## Implementation Strategy

**First useful result**: T002 and T001. Long work in other features can then move onto them, one at a time.
**Then** T004, T005, T006 and T007.
**Last** T008, T009, T010, T011 and T013, as files with tests. Applying them needs the owner's approval and a budget.
