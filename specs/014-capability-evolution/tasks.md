# Tasks: Capability Evolution

**Input**: Design documents from `specs/014-capability-evolution/`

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

## Phase 3: User Story 1 - Nothing promotes its own work (Priority: P1) 🎯 MVP

**Goal**: only judged work reaches use, and bad work leaves by itself.

**Independent Test**: drive a synthetic candidate along every path, including the forbidden ones.

- [ ] T001 [US1] Keep candidates with lineage and an ordered path, apply the promotion rule and refuse a judge from the lineage in `backend/crates/services/qip-improvement/` (new), fed by `backend/crates/services/qip-evolution/src/promotion.rs` and `backend/crates/services/qip-expansion/src/promotion.rs`
  - Key: ALG-EVOLVE-PROMOTE-01
  - Covers: AC-001 to AC-004
  - Fields: data-model.md `Candidate.contents_digest`, `Candidate.lineage`, `Candidate.judgment_ref`, `Candidate.stage`
  - Needs: ALG-AUTH-CHANGE-01, ALG-LAB-DISCOVER-01
  - Risk: Restricted
  - Proof: `cargo test -p qip-improvement promotion`; the published example, a judgment for other contents, a judge in the lineage, each skipped step, a bound of exactly zero
  - Break: compare the judge with the builder only, and not the whole lineage
- [ ] T002 [US1] Derive the class of a change from what it alters, and refuse changes to protected things, in `backend/crates/services/qip-improvement/src/classes.rs` (new)
  - Key: ALG-EVOLVE-CLASSIFY-01
  - Covers: AC-006
  - Fields: data-model.md `Candidate.change_class`
  - Needs: T001
  - Risk: Restricted
  - Proof: `cargo test -p qip-improvement classes`; each of the ten kinds, each of the eleven prohibitions, a harmless label on a limit change
  - Break: trust the label given by the author
- [ ] T003 [US1] Watch a canary, return to the previous version on each trigger, and add the journeys, in `backend/crates/services/qip-improvement/src/canary.rs` (new) and `backend/crates/tests/qip-acceptance/tests/evolution_journeys.rs` (new)
  - Key: ALG-EVOLVE-RETURN-01
  - Covers: AC-005, AC-025
  - Fields: data-model.md `Candidate.predecessor`, `Candidate.triggers`
  - Needs: T001, ALG-EFFECT-DEPLOY-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test evolution_journeys`; each trigger just below and at its value, missing readings, a predecessor that is gone; a fault in less than 1% of cases
  - Break: treat missing readings as healthy

## Phase 4: User Story 2 - Know what each ability is worth (Priority: P1)

**Goal**: abilities earn their place.

**Independent Test**: register abilities with and without users and run the review.

- [ ] T004 [P] [US2] Keep the list of capabilities with users, cost, contribution and review date, and load the existing ones as unproven, in `backend/crates/services/qip-improvement/src/capabilities.rs` (new) and `scripts/eng/registry.json`
  - Key: ALG-EVOLVE-CAPS-01
  - Covers: AC-007 to AC-010, AC-036
  - Fields: data-model.md `Capability.users`, `Capability.evidence_refs`, `Capability.state`, `Capability.review_by`
  - Needs: T001
  - Risk: Standard
  - Proof: `cargo test -p qip-improvement capabilities`; no user, 89 and 90 days, two quarters without difference, partial evidence; two quarters without a win
  - Break: mark a partial evaluation as proven

## Phase 5: User Story 3 - Improve with a measure fixed first (Priority: P1)

**Goal**: success is defined before the attempt.

**Independent Test**: submit improvement items with parts missing.

- [ ] T005 [US3] Accept improvement items only with measure, threshold, alternatives and way back, bound attempts, and keep the radar, in `backend/crates/services/qip-improvement/src/items.rs` (new) and `backend/crates/services/qip-expansion/src/desk.rs` and `backend/crates/services/qip-expansion/src/curriculum.rs`
  - Key: ALG-EVOLVE-ITEMS-01
  - Covers: AC-011 to AC-015, AC-034, AC-035
  - Fields: data-model.md `Improvement item.measure`, `Improvement item.registered_at`, `Improvement item.alternatives`, `Improvement item.attempts`, `Radar entry.own_result_ref`
  - Needs: T001, ALG-LAB-REGISTER-01, ALG-LAB-DISCOVER-01, ALG-INQUIRY-QUESTIONS-01
  - Risk: Standard
  - Proof: `cargo test -p qip-improvement items`; each part missing, a measure changed after the start, a fourth attempt, seller figures only; an ability used twice; a proposer that always promises too much
  - Break: accept a measure registered after the first attempt

## Phase 6: User Story 4 - Software changes that prove themselves (Priority: P2)

**Goal**: software evidence can fail.

**Independent Test**: run seeded violations through the gates.

- [ ] T006 [P] [US4] Check the seven structural rules on the real dependency graph, each with a planted violation, in `backend/crates/tests/qip-acceptance/tests/structure_rules.rs` (new), and record which weak `arch_*` suite each one replaces
  - Key: ALG-EVOLVE-RULES-01
  - Covers: AC-018, AC-032
  - Needs: -
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test structure_rules`; seven planted violations and a missing file; a rule that names an archived workflow
  - Break: let a missing source file pass
- [ ] T007 [P] [US4] Require a test that failed before the repair, a reviewer other than the author, and a failure count for each class of standard change in `scripts/eng/engctl/verify.py`, `scripts/eng/engctl/cycle.py` and `scripts/eng/engctl/states.py`
  - Key: ALG-EVOLVE-GATES-01
  - Covers: AC-016, AC-017, AC-020, AC-030, AC-031
  - Needs: -
  - Risk: High
  - Proof: `python3 -m unittest discover -s scripts/eng/tests`; a test that passed before the repair, the author as reviewer, 1 failure in 20 and 2 in 20; a spent budget with a feature and a repair; a session that asks for each
  - Break: accept a repair whose test passed beforehand
- [ ] T008 [US4] Join source, contents, bill of materials and signature in one record, and refuse to start without it, in `backend/crates/services/qip-improvement/src/builds.rs` (new) and `backend/crates/services/qip-release-assurance/src/bundle.rs`
  - Key: ALG-EVOLVE-BUILD-01
  - Covers: AC-019, AC-029
  - Fields: data-model.md `Build record.source_commit`, `Build record.materials`, `Build record.signature`
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-improvement builds`; each part missing, and a signature for other contents; a version of 6 and of 7 days, a planted flaw
  - Break: accept a tag in place of a digest

## Phase 7: User Story 5 - Choose models, and train last (Priority: P2)

**Goal**: models are known, and training is the last resort.

**Independent Test**: ask for training with cheaper steps untried.

- [ ] T009 [P] [US5] Register bought and trained models with terms, retirement date and successor, and give the gateway only the serving ones, in `backend/crates/libs/qip-ai/src/registry.rs`
  - Key: ALG-EVOLVE-MODELS-01
  - Covers: AC-021, AC-028, AC-033, AC-037
  - Fields: data-model.md `Model version.terms_ref`, `Model version.retires_on`, `Model version.successor`, `Model version.state`
  - Needs: T001, ALG-INQUIRY-GATEWAY-01
  - Risk: High
  - Proof: `cargo test -p qip-ai registry`; each field missing, a past retirement date, a successor without a judgment; a model that changes silently; a model registered without the simpler method; every rented model switched off
  - Break: let a bought model serve without terms
- [ ] T010 [US5] Admit training only after six recorded failures, with rights and overlap checked at build and start, a reservation and resumable checkpoints, in `backend/crates/services/qip-training/src/job.rs`, `backend/crates/services/qip-training/src/campaign.rs` and `backend/crates/services/qip-training/src/dataset.rs`
  - Key: ALG-EVOLVE-TRAIN-01
  - Covers: AC-022 to AC-024, AC-026, AC-027
  - Fields: data-model.md `Dataset version.rights_checked_at`, `Dataset version.overlap_result`, `Dataset version.frozen`
  - Needs: T009, ALG-EVIDENCE-USES-01, ALG-AUTH-BUDGET-01, ALG-MEMORY-LINEAGE-01
  - Risk: High
  - Proof: `cargo test -p qip-training`; five failures instead of six, a right withdrawn between build and start, one overlapping item, an interrupted tiny job; an unverified conclusion; labels from approvals
  - Break: check rights only when the dataset is built

## Phase 8: Polish & Cross-Cutting Concerns

None. Each task documents its own behavior.

## Phase 9: User Story 6 - Keep the working rules of earlier designs (Priority: P2)

**Goal**: no useful old rule is lost.

**Independent Test**: one made-up case for each rule.

- [ ] T011 [US6] Enforce 10 working rules, each with its own made-up case, in `backend/crates/services/qip-evolution/src/working_rules.rs` (new)
  - Key: ALG-EVOLVE-KEPT-01
  - Covers: AC-038, AC-039
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-evolution working_rules`; rules `RR-A01`, `RR-A02`, `RR-A03`, `RR-A04`, `RR-A05`, `RR-A23`, `RR-A24`, `RR-A32`, `RR-L58`, `RR-L68`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked

## Dependencies & Execution Order

- T001 comes first. T002, T003, T004, T005, T008 and T009 hand over to it.
- T006 and T007 need nothing from this feature and can start at once.
- The rule tasks come last and need T001.

## Parallel Example

```text
At the start:    T006 beside T007 beside T001
After T001:   T004 beside T005 beside T009
```

## Implementation Strategy

**First useful result**: T006 and T007. They make every later change in all features safer.
**Then** T001, T002 and T003, before anything is allowed to promote.
**Last** T004, T005, T008, T009 and T010.
