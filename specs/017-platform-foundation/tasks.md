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

## Phase 13: User Story 9 - Close what a full reading found missing (Priority: P2)

**Goal**: parts of the blueprint that no story above covers.

**Independent Test**: the made-up case named in each condition.

- [ ] T016 [US9] Compare the written layout with the traffic matrix in both directions and test each layer of defense, in `backend/crates/tests/qip-acceptance/tests/traffic_matrix.rs` (new)
  - Key: ALG-PLATFORM-MATRIX-01
  - Covers: AC-044 to AC-046
  - Needs: ALG-PLATFORM-LAYOUT-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test traffic_matrix`; each condition with its made-up case, once kept and once broken
  - Break: accept a rule that no line of the matrix asks for
- [ ] T017 [US9] Lock name lookup for each zone and check transport protection, in `backend/crates/tests/qip-acceptance/tests/name_lookup.rs` (new)
  - Key: ALG-PLATFORM-NAMES-01
  - Covers: AC-047 to AC-049
  - Needs: ALG-PLATFORM-LAYOUT-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test name_lookup`; each condition with its made-up case, once kept and once broken
  - Break: answer a closed name without a record
- [ ] T018 [US9] Check the organization rules and service perimeters, with a trial before each perimeter change, in `backend/crates/tests/qip-acceptance/tests/organization_rules.rs` (new)
  - Key: ALG-PLATFORM-ORGRULES-01
  - Covers: AC-050 to AC-052
  - Needs: ALG-PLATFORM-LAYOUT-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test organization_rules`; each condition with its made-up case, once kept and once broken
  - Break: pass when one rule is absent
- [ ] T019 [US9] Detect unusual traffic from recorded flow samples and name an owner, in `backend/crates/tests/qip-acceptance/tests/unusual_traffic.rs` (new)
  - Key: ALG-PLATFORM-ODDFLOW-01
  - Covers: AC-053 to AC-055
  - Needs: ALG-PLATFORM-DOOR-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test unusual_traffic`; each condition with its made-up case, once kept and once broken
  - Break: look at refused traffic only
- [ ] T020 [US9] Compute the address plan and prove that no ranges overlap, in `backend/crates/tests/qip-acceptance/tests/address_plan.rs` (new)
  - Key: ALG-PLATFORM-ADDRESS-01
  - Covers: AC-056 to AC-058
  - Needs: ALG-PLATFORM-LAYOUT-01
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test address_plan`; each condition with its made-up case, once kept and once broken
  - Break: compare the ranges of one region only
- [ ] T021 [US9] Prove that the loss of any one helper service leaves books, limits, duties and halt working, in `backend/crates/tests/qip-acceptance/tests/one_service_down.rs` (new)
  - Key: ALG-PLATFORM-ONEDOWN-01
  - Covers: AC-059 to AC-061
  - Needs: ALG-PLATFORM-SILENCE-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test one_service_down`; each condition with its made-up case, once kept and once broken
  - Break: stop a helper that nothing uses and report success
- [ ] T022 [US9] Report when a measured trigger says to split a program or change a store or engine, in `backend/crates/tests/qip-acceptance/tests/split_triggers.rs` (new)
  - Key: ALG-PLATFORM-SPLIT-01
  - Covers: AC-062 to AC-064
  - Needs: ALG-PLATFORM-SILENCE-01
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test split_triggers`; each condition with its made-up case, once kept and once broken
  - Break: show a missing reading as fine
- [ ] T023 [US9] Pass both the calling program and the person behind it on each internal call, and check both, in `backend/crates/libs/qip-core/src/two_identities.rs` (new)
  - Key: ALG-PLATFORM-TWONAMES-01
  - Covers: AC-065 to AC-068
  - Needs: ALG-PLATFORM-TRACE-01
  - Risk: High
  - Proof: `cargo test -p qip-core two_identities`; each condition with its made-up case, once kept and once broken
  - Break: check the calling program only
- [ ] T024 [US9] Refuse a write based on an old version of a record, and make a repeated step harmless, in `backend/crates/libs/qip-storage/src/stale_write.rs` (new)
  - Key: ALG-PLATFORM-OLDWRITE-01
  - Covers: AC-069 to AC-071
  - Needs: ALG-PLATFORM-WORKFLOW-01
  - Risk: Standard
  - Proof: `cargo test -p qip-storage stale_write`; each condition with its made-up case, once kept and once broken
  - Break: let the last writer win
- [ ] T025 [US9] Enforce five data classes in keys, access records and allowed places, in `backend/crates/libs/qip-core/src/five_classes.rs` (new)
  - Key: ALG-PLATFORM-CLASSES-01
  - Covers: AC-072 to AC-075
  - Needs: ALG-PLATFORM-SECRETS-01
  - Risk: High
  - Proof: `cargo test -p qip-core five_classes`; each condition with its made-up case, once kept and once broken
  - Break: treat data without a class as open
- [ ] T026 [US9] List every use of cryptography and its readiness for post-quantum methods, in `backend/crates/tests/qip-acceptance/tests/cryptography_list.rs` (new)
  - Key: ALG-PLATFORM-CRYPTOLIST-01
  - Covers: AC-076 to AC-078
  - Needs: ALG-PLATFORM-SECRETS-01
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test cryptography_list`; each condition with its made-up case, once kept and once broken
  - Break: list only what the written settings name
- [ ] T027 [US9] Lead every account through thirteen steps with person-only acts, in `backend/crates/tests/qip-acceptance/tests/account_steps.rs` (new)
  - Key: ALG-PLATFORM-THIRTEEN-01
  - Covers: AC-079 to AC-082
  - Needs: ALG-PLATFORM-ACCOUNTS-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test account_steps`; each condition with its made-up case, once kept and once broken
  - Break: let software accept the terms
- [ ] T028 [US9] Prove that a successor can recover every important account and that mail and domain are safe, in `backend/crates/tests/qip-acceptance/tests/successor_recovery.rs` (new)
  - Key: ALG-PLATFORM-SUCCESSOR-01
  - Covers: AC-083 to AC-086
  - Needs: ALG-PLATFORM-ACCOUNTS-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test successor_recovery`; each condition with its made-up case, once kept and once broken
  - Break: test recovery with the owner's own device
- [ ] T029 [US9] Keep every important trace, sample the rest and measure how much telemetry is lost, in `backend/crates/tests/qip-acceptance/tests/trace_sampling.rs` (new)
  - Key: ALG-PLATFORM-SAMPLES-01
  - Covers: AC-087 to AC-090
  - Needs: ALG-PLATFORM-TRACE-01, ALG-PLATFORM-SILENCE-01
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test trace_sampling`; each condition with its made-up case, once kept and once broken
  - Break: sample the failed requests too
- [ ] T030 [US9] Warn by how fast an error budget is spent, and retire alarms that lead to no action, in `backend/crates/tests/qip-acceptance/tests/error_budget.rs` (new)
  - Key: ALG-PLATFORM-BURN-01
  - Covers: AC-091 to AC-093
  - Needs: ALG-PLATFORM-SILENCE-01
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test error_budget`; each condition with its made-up case, once kept and once broken
  - Break: warn only when the whole budget is gone
- [ ] T031 [US9] Test the stated design loads and name the first limit that is reached, in `backend/crates/tests/qip-acceptance/tests/design_loads.rs` (new)
  - Key: ALG-PLATFORM-LOADS-01
  - Covers: AC-094 to AC-096
  - Needs: ALG-PLATFORM-WORKFLOW-01, ALG-PLATFORM-OUTBOX-01
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test design_loads`; each condition with its made-up case, once kept and once broken
  - Break: write the target as the result
- [ ] T032 [US9] Prove that the tenfold cheaper setup keeps every rule, in `backend/crates/tests/qip-acceptance/tests/cheaper_setup.rs` (new)
  - Key: ALG-PLATFORM-TENFOLD-01
  - Covers: AC-097 to AC-100
  - Needs: ALG-PLATFORM-LAYOUT-01, ALG-PLATFORM-SECRETS-01
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test cheaper_setup`; each condition with its made-up case, once kept and once broken
  - Break: leave out a rule in the cheaper setup
- [ ] T033 [US9] Start the three deployment profiles from one source and move between them without losing records, in `backend/crates/tests/qip-acceptance/tests/three_profiles.rs` (new)
  - Key: ALG-PLATFORM-PROFILES-01
  - Covers: AC-101 to AC-104
  - Needs: ALG-PLATFORM-LAYOUT-01, ALG-PLATFORM-WORKFLOW-01
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test three_profiles`; each condition with its made-up case, once kept and once broken
  - Break: let one profile skip the authority tests
- [ ] T034 [US9] Make every refusal say why and what to do instead, in `backend/crates/tests/qip-acceptance/tests/refusals_explained.rs` (new)
  - Key: ALG-PLATFORM-REFUSALS-01
  - Covers: AC-105 to AC-107
  - Needs: ALG-PLATFORM-TRACE-01
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test refusals_explained`; each condition with its made-up case, once kept and once broken
  - Break: answer with a code only

## Phase 14: User Story 10 - Bring its brains to life (Priority: P2)

**Goal**: each brain answers from its own inputs, keeps its own memory, is judged from outside and fails as written.

**Independent Test**: made-up inputs, a planted case and a switched-off brain.

- [ ] T035 [US10] Build the Technology brain, whose purpose is written as "Know the platform itself and outside technology", with the inputs "Telemetry, costs, releases, radar", the outputs "Diagnoses, capacity, build or buy advice" and a memory of its own: "Incidents and fixes", in `backend/crates/services/qip-mesh/src/brains/technology.rs` (new)
  - Key: ALG-PLATFORM-BRAIN-31
  - Covers: AC-108 to AC-111
  - Needs: ALG-REGION-BRAINS-01, ALG-PLATFORM-TRACE-01
  - Risk: Standard
  - Proof: `cargo test -p qip-mesh brains::technology`; the planted case, an input removed, the brain switched off, a case from its memory found again; measure: time to recover, forecast of capacity; fastest path `EP-3`; first methods to try: Anomaly detection, dependency graphs
  - Break: name the part that raised the first alarm

## Phase 15: User Story 11 - Put every routine on the calendar (Priority: P1)

**Goal**: the forty routines of chapter 37 run by themselves, once, and say when they did not.

**Independent Test**: a test clock that runs a whole quarter.

- [ ] T036 [US11] Define the routines `WF-01`, `WF-02`, `WF-09` with start, key, tries, budget, warning and stop, and run them on a test clock, in `backend/crates/tests/qip-acceptance/tests/routines_01.rs` (new)
  - Key: ALG-PLATFORM-ROUTINE-01
  - Covers: AC-112 to AC-114
  - Needs: ALG-EVIDENCE-PACE-01, ALG-BELIEF-CLAIMS-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test routines_01`; an item seen twice, a source later than twice its interval, a claim changed while it is read; on a test copy with made-up data
  - Break: count a skipped hour as done
- [ ] T037 [US11] Define the routines `WF-03`, `WF-15`, `WF-36` with start, key, tries, budget, warning and stop, and run them on a test clock, in `backend/crates/tests/qip-acceptance/tests/routines_02.rs` (new)
  - Key: ALG-PLATFORM-ROUTINE-02
  - Covers: AC-114 to AC-116
  - Needs: ALG-AUTH-BALANCES-01, ALG-OPERATE-COVENANTS-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test routines_02`; a check that fails half-way, a limit without an answer, a loan one quarter from a breach; on a test copy with made-up data
  - Break: keep the last good answer while the check fails
- [ ] T038 [US11] Define the routines `WF-04`, `WF-13`, `WF-14`, `WF-16`, `WF-25`, `WF-32` with start, key, tries, budget, warning and stop, and run them on a test clock, in `backend/crates/tests/qip-acceptance/tests/routines_03.rs` (new)
  - Key: ALG-PLATFORM-ROUTINE-03
  - Covers: AC-114, AC-117, AC-118
  - Needs: ALG-LEDGER-CLOSE-01, ALG-LEDGER-CASH-01, ALG-EFFECT-RECON-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test routines_03`; a bank feed one day late, a receipt without a partner, a duty seven days away without money, a month that cannot close; on a test copy with made-up data
  - Break: close the month with an open difference
- [ ] T039 [US11] Define the routines `WF-05`, `WF-06`, `WF-12`, `WF-20` with start, key, tries, budget, warning and stop, and run them on a test clock, in `backend/crates/tests/qip-acceptance/tests/routines_04.rs` (new)
  - Key: ALG-PLATFORM-ROUTINE-04
  - Covers: AC-114, AC-119, AC-120
  - Needs: ALG-AUTH-HALT-01, ALG-ASSURE-SEAL-01, ALG-ASSURE-WATCH-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test routines_04`; a part that does not confirm a halt, a changed setting, a broken chain, a signal found twice; on a test copy with made-up data
  - Break: end the spreading when the first part confirms
- [ ] T040 [US11] Define the routines `WF-22`, `WF-23`, `WF-33`, `WF-37`, `WF-39`, `WF-40` with start, key, tries, budget, warning and stop, and run them on a test clock, in `backend/crates/tests/qip-acceptance/tests/routines_05.rs` (new)
  - Key: ALG-PLATFORM-ROUTINE-05
  - Covers: AC-114, AC-121, AC-122
  - Needs: ALG-ASSURE-RESTORE-01, ALG-PLATFORM-COPIES-01, ALG-PLATFORM-ACCOUNTS-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test routines_05`; a missed copy, a restore that fails, an unknown account, a right that should have ended; on a test copy with made-up data
  - Break: mark a drill as done that was only planned
- [ ] T041 [US11] Define the routines `WF-07`, `WF-17`, `WF-18`, `WF-26` with start, key, tries, budget, warning and stop, and run them on a test clock, in `backend/crates/tests/qip-acceptance/tests/routines_06.rs` (new)
  - Key: ALG-PLATFORM-ROUTINE-06
  - Covers: AC-114, AC-123, AC-124
  - Needs: ALG-ALLOC-RECORD-01, ALG-ACQUIRE-DEAL-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test routines_06`; the same listing three times, a budget that ends half-way, a mandate that is missing; on a test copy with made-up data
  - Break: go on after the budget is used
- [ ] T042 [US11] Define the routines `WF-24`, `WF-31`, `WF-35` with start, key, tries, budget, warning and stop, and run them on a test clock, in `backend/crates/tests/qip-acceptance/tests/routines_07.rs` (new)
  - Key: ALG-PLATFORM-ROUTINE-07
  - Covers: AC-114, AC-125, AC-126
  - Needs: ALG-OPERATE-GROUP-01, ALG-ALLOC-ALLOCATE-01, ALG-COMMAND-SUMMARY-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test routines_07`; a digest nobody opened for three days, a company that withdrew its consent, a missing owner setting; on a test copy with made-up data
  - Break: use a default for the missing setting
- [ ] T043 [US11] Define the routines `WF-10`, `WF-21`, `WF-34` with start, key, tries, budget, warning and stop, and run them on a test clock, in `backend/crates/tests/qip-acceptance/tests/routines_08.rs` (new)
  - Key: ALG-PLATFORM-ROUTINE-08
  - Covers: AC-114, AC-127, AC-128
  - Needs: ALG-AUTH-BUDGET-01, ALG-ALLOC-COST-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test routines_08`; a job at twice its estimate, a cost line without an owner, a month above its ceiling; on a test copy with made-up data
  - Break: book the unknown cost under "other"
- [ ] T044 [US11] Define the routines `WF-11`, `WF-19`, `WF-27`, `WF-30` with start, key, tries, budget, warning and stop, and run them on a test clock, in `backend/crates/tests/qip-acceptance/tests/routines_09.rs` (new)
  - Key: ALG-PLATFORM-ROUTINE-09
  - Covers: AC-114, AC-129, AC-130
  - Needs: ALG-BELIEF-FORECAST-01, ALG-LAB-REGISTER-01, ALG-ASSURE-JUDGE-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test routines_09`; a route that fails over, a question without a result, an experiment changed after its start, a model that got worse; on a test copy with made-up data
  - Break: test a model again on a used-up hidden set
- [ ] T045 [US11] Define the routines `WF-08`, `WF-28`, `WF-29`, `WF-38` with start, key, tries, budget, warning and stop, and run them on a test clock, in `backend/crates/tests/qip-acceptance/tests/routines_10.rs` (new)
  - Key: ALG-PLATFORM-ROUTINE-10
  - Covers: AC-114, AC-131, AC-132
  - Needs: ALG-PLATFORM-SILENCE-01, ALG-EVOLVE-RULES-01, ALG-EVOLVE-ITEMS-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test routines_10`; ten alarms with one cause, a tool we use that will end, more than 15% of changes failing; on a test copy with made-up data
  - Break: open ten incidents for one cause

## Phase 16: User Story 12 - Prove every allowed connection (Priority: P1)

**Goal**: each connection of chapters 4 and 62 works as written and in no other way.

**Independent Test**: the written layout and a local stand-in.

- [ ] T046 [US12] Test the connections `NF-01`, `NF-02`, `NF-03`, `NF-04`, `NF-05`, `NF-06`, `NF-60`, `NF-61` against the written layout and a local stand-in: who may call, in which direction, and what happens on failure, in `backend/crates/tests/qip-acceptance/tests/flows_01.rs` (new)
  - Key: ALG-PLATFORM-FLOW-01
  - Covers: AC-133, AC-134
  - Needs: ALG-PLATFORM-LAYOUT-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test flows_01`; a wrong address, an old signature, a body too large, a person without the right device; on a test copy with made-up data
  - Break: accept a signed message a second time
- [ ] T047 [US12] Test the connections `NF-07`, `NF-08`, `NF-09`, `NF-10`, `NF-11`, `NF-12` against the written layout and a local stand-in: who may call, in which direction, and what happens on failure, in `backend/crates/tests/qip-acceptance/tests/flows_02.rs` (new)
  - Key: ALG-PLATFORM-FLOW-02
  - Covers: AC-135, AC-136
  - Needs: ALG-PLATFORM-DOOR-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test flows_02`; a host that is not on the list, a fetcher that tries to read, a message refused seven times; on a test copy with made-up data
  - Break: give the fetcher the right to read
- [ ] T048 [US12] Test the connections `NF-13`, `NF-14`, `NF-15`, `NF-16`, `NF-17`, `NF-18`, `NF-19`, `NF-20` against the written layout and a local stand-in: who may call, in which direction, and what happens on failure, in `backend/crates/tests/qip-acceptance/tests/flows_03.rs` (new)
  - Key: ALG-PLATFORM-FLOW-03
  - Covers: AC-137, AC-138
  - Needs: ALG-PLATFORM-LAYOUT-01, ALG-INQUIRY-GATEWAY-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test flows_03`; a model call without a budget, a tool call without a token, the closed outside provider, the quantum way that must not exist; on a test copy with made-up data
  - Break: open the closed provider by default
- [ ] T049 [US12] Test the connections `NF-21`, `NF-22`, `NF-23`, `NF-24`, `NF-25`, `NF-26`, `NF-27`, `NF-28`, `NF-29`, `NF-30`, `NF-31`, `NF-32`, `NF-47`, `NF-48` against the written layout and a local stand-in: who may call, in which direction, and what happens on failure, in `backend/crates/tests/qip-acceptance/tests/flows_04.rs` (new)
  - Key: ALG-PLATFORM-FLOW-04
  - Covers: AC-139, AC-140
  - Needs: ALG-PLATFORM-LAYOUT-01, ALG-EFFECT-GATE-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test flows_04`; an effect without a check, a signing key that is away, a halt that is not confirmed; on a test copy with made-up data
  - Break: let an effect start before its permit is consumed
- [ ] T050 [US12] Test the connections `NF-33`, `NF-34`, `NF-35`, `NF-36`, `NF-37`, `NF-38`, `NF-39`, `NF-40`, `NF-41`, `NF-42`, `NF-49`, `NF-50`, `NF-51`, `NF-52` against the written layout and a local stand-in: who may call, in which direction, and what happens on failure, in `backend/crates/tests/qip-acceptance/tests/flows_05.rs` (new)
  - Key: ALG-PLATFORM-FLOW-05
  - Covers: AC-141, AC-142
  - Needs: ALG-PLATFORM-LAYOUT-01, ALG-ASSURE-VAULT-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test flows_05`; a builder that reads the hidden cases, a copy deleted by its maker, a build from another branch; on a test copy with made-up data
  - Break: let the builder read its judged cases
- [ ] T051 [US12] Test the connections `NF-43`, `NF-44`, `NF-45`, `NF-46`, `NF-53`, `NF-54`, `NF-55`, `NF-56`, `NF-57`, `NF-58`, `NF-59`, `NF-62` against the written layout and a local stand-in: who may call, in which direction, and what happens on failure, in `backend/crates/tests/qip-acceptance/tests/flows_06.rs` (new)
  - Key: ALG-PLATFORM-FLOW-06
  - Covers: AC-143, AC-144
  - Needs: ALG-PLATFORM-LAYOUT-01, ALG-REGION-EXCHANGE-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test flows_06`; one company that calls another, a region that uses a neighbor's limits, a simulated venue reached without its gateway; on a test copy with made-up data
  - Break: route one company's call through the shared network

## Phase 17: User Story 13 - Measure every promise from outside (Priority: P2)

**Goal**: each of the 27 service objectives is measured from signals outside the part it judges.

**Independent Test**: planted misses, one for each promise.

- [ ] T052 [US13] Measure the objectives `SLO-01`, `SLO-02`, `SLO-13`, `SLO-25`, `SLO-26`, `SLO-27` from outside signals, with owner and remaining error budget, in `backend/crates/tests/qip-acceptance/tests/promises_01.rs` (new)
  - Key: ALG-PLATFORM-PROMISE-01
  - Covers: AC-145, AC-146
  - Needs: ALG-PLATFORM-SILENCE-01, ALG-PLATFORM-TRACE-01
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test promises_01`; slow reads, a notice after 16 seconds, a figure without a source; on a test copy with made-up data
  - Break: use the time the service reports about itself
- [ ] T053 [US13] Measure the objectives `SLO-03`, `SLO-04`, `SLO-05`, `SLO-09`, `SLO-19`, `SLO-24` from outside signals, with owner and remaining error budget, in `backend/crates/tests/qip-acceptance/tests/promises_02.rs` (new)
  - Key: ALG-PLATFORM-PROMISE-02
  - Covers: AC-147, AC-148
  - Needs: ALG-PLATFORM-SILENCE-01, ALG-AUTH-HALT-01
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test promises_02`; a halt confirmed after 61 seconds, a permit after two seconds, a region cut off; on a test copy with made-up data
  - Break: drop a part that did not answer from the count
- [ ] T054 [US13] Measure the objectives `SLO-06`, `SLO-07`, `SLO-08`, `SLO-10`, `SLO-11`, `SLO-12`, `SLO-16`, `SLO-22` from outside signals, with owner and remaining error budget, in `backend/crates/tests/qip-acceptance/tests/promises_03.rs` (new)
  - Key: ALG-PLATFORM-PROMISE-03
  - Covers: AC-149, AC-150
  - Needs: ALG-PLATFORM-SILENCE-01, ALG-LEDGER-STATEMENT-01
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test promises_03`; a cash break older than three business days, a source that is late, a run past its budget; on a test copy with made-up data
  - Break: count an open difference as explained
- [ ] T055 [US13] Measure the objectives `SLO-14`, `SLO-15`, `SLO-17`, `SLO-18`, `SLO-20`, `SLO-21`, `SLO-23` from outside signals, with owner and remaining error budget, in `backend/crates/tests/qip-acceptance/tests/promises_04.rs` (new)
  - Key: ALG-PLATFORM-PROMISE-04
  - Covers: AC-151, AC-152
  - Needs: ALG-PLATFORM-SILENCE-01, ALG-REFLEX-SPEED-01
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test promises_04`; a copy that was never checked, a result that cannot be repeated, a speed claimed without its conditions; on a test copy with made-up data
  - Break: show an unmeasured speed as met

## Phase 18: User Story 14 - Prove this feature against the blueprint's own lists (Priority: P2)

**Goal**: failures are survived, forms and records keep their rules, and worked examples come out the same.

**Independent Test**: each entry of the lists once, with made-up data.

- [ ] T056 [US14] Plant the failures `FM-088` to `FM-094` (network and platform) one at a time and check signal, first response, warning and recovery, in `backend/crates/tests/qip-acceptance/tests/drills_platform_01.rs` (new)
  - Key: ALG-PLATFORM-DRILL-01
  - Covers: AC-153, AC-154
  - Needs: ALG-PLATFORM-SILENCE-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test drills_platform_01`; each entry of §47.9 once, on a test copy with made-up data; a silent failure
  - Break: let one failure pass without its signal and still report the drill as good
- [ ] T057 [US14] Plant the failures `FM-095` to `FM-101` (network and platform) one at a time and check signal, first response, warning and recovery, in `backend/crates/tests/qip-acceptance/tests/drills_platform_02.rs` (new)
  - Key: ALG-PLATFORM-DRILL-02
  - Covers: AC-154, AC-155
  - Needs: ALG-PLATFORM-SILENCE-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test drills_platform_02`; each entry of §47.9 once, on a test copy with made-up data; a silent failure
  - Break: let one failure pass without its signal and still report the drill as good
- [ ] T058 [US14] Test the interfaces `IF-57`, `IF-58`, `IF-59`, `IF-60`, `IF-61` and the record kinds `DE-71`, `DE-72`, `DE-73`, `DE-74`, `DE-75`, `DE-76` against Appendices B and C, in `backend/crates/tests/qip-acceptance/tests/forms_platform.rs` (new)
  - Key: ALG-PLATFORM-FORMS-01
  - Covers: AC-156, AC-157
  - Needs: T001, T003, T005, T009, T011, T012, T013
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test forms_platform`; each message right, wrong, old and twice; each record kind written, changed and ended
  - Break: let a changed record overwrite the one before it
- [ ] T059 [US14] Run the figures of `WE-32`, `WE-33`, `WE-48` through the finished parts, in `backend/crates/tests/qip-acceptance/tests/examples_platform.rs` (new)
  - Key: ALG-PLATFORM-EXAMPLES-01
  - Covers: AC-158
  - Needs: ALG-PLATFORM-COPIES-01
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test examples_platform`; every figure, every refusal and every waiting time of the example, on made-up data
  - Break: round a difference away

## Dependencies & Execution Order

- T001 and T002 need nothing and can start at once. No task of another feature is blocked by them; purchases, monthly closing and ventures move onto them once they exist.
- T003 and T006 need T002. T007 needs T006 and the halt of `ALG-AUTH`.
- T008 needs nothing. T010 and T011 follow it. T009 needs the source register of `ALG-EVIDENCE`. T013 comes last.
- The rule tasks come last and need T001.
- The stories added by the full reading of the blueprint come after the tasks they name in *Needs*.

## Parallel Example

```text
At the start:    T001 beside T002 beside T008
After T002:    T003 beside T006 beside T004
```

## Implementation Strategy

**First useful result**: T002 and T001. Long work in other features can then move onto them, one at a time.
**Then** T004, T005, T006 and T007.
**Last** T008, T009, T010, T011 and T013, as files with tests. Applying them needs the owner's approval and a budget.
