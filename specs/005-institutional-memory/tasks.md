# Tasks: Institutional Memory

**Input**: Design documents from `specs/005-institutional-memory/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/, quickstart.md

**Tests**: Required. Each task carries its own tests. *Break* names the fault that must make those tests fail before the task is done.

**Organization**: One task is one reviewable change. Tasks are grouped by user story.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: may run at the same time as other open tasks, because files and contracts do not overlap
- **Key**: durable work key, also used by the issue. **Needs**: tasks or work keys that must be finished first

## Phase 1: Setup (Shared Infrastructure)

No separate setup. New code starts in the first task that needs it.

## Phase 2: Foundational (Blocking Prerequisites)

- [ ] T001 Keep every version of a value with the time it became available in `backend/crates/services/qip-world-model/src/features.rs`, replacing the test that expects an overwrite
  - Key: ALG-MEMORY-HISTORY-01
  - Covers: AC-001 to AC-005
  - Fields: data-model.md `Input value.available_at`, `Observation.corrects`, `Observation.removed`
  - Needs: none
  - Risk: High
  - Proof: `cargo test -p qip-world-model`; the three questions before and after each correction, the same answer a year later, a question older than the window
  - Break: keep only the latest version for an instant

## Phase 3: User Story 1 - The past stays as it was seen (Priority: P1) 🎯 MVP

**Goal**: a past answer never changes.

**Independent Test**: replay the worked history of section 13.3 with its three questions.

- [ ] T002 [US1] Require an instant and a purpose on every historical read, answer in the three ways, and return a marker for removed facts in `backend/crates/services/qip-mesh/src/ports.rs` and its adapters
  - Key: ALG-MEMORY-ASOF-01
  - Covers: AC-001 to AC-006
  - Fields: data-model.md `Observation.published_at`
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-mesh`; the shared conformance suite for every adapter, a read without a purpose, the time for 95% of answers printed
  - Break: fall back to the nearest kept value

## Phase 4: User Story 2 - Study without seeing the future (Priority: P1)

**Goal**: a study sees only what it could have seen.

**Independent Test**: plant a leak along each of the fourteen routes in section 13.4.

- [ ] T003 [US2] Version input definitions, set the joining time in the service, mark missing values, and run the fourteen-leak suite in `backend/crates/tests/qip-acceptance/tests/memory_journeys.rs` (new) over `backend/crates/services/qip-world-model/src/features.rs`
  - Key: ALG-MEMORY-STUDY-01
  - Covers: AC-007 to AC-011
  - Fields: data-model.md `Input definition.version`, `Input definition.tolerance`, `Input value.missing_reason`
  - Needs: T002
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test memory_journeys`; each planted leak stops the study, study and daily values agree
  - Break: accept a joining time from the caller

## Phase 5: User Story 3 - Follow any figure to its source (Priority: P1)

**Goal**: any figure can be checked, and any bad source contained.

**Independent Test**: pick random figures and walk back.

- [ ] T004 [US3] Write lineage with every output, refuse output without it, version datasets, and answer trace and impact in `backend/crates/services/qip-mesh/src/catalog.rs`
  - Key: ALG-MEMORY-LINEAGE-01
  - Covers: AC-012 to AC-015
  - Fields: data-model.md `Lineage record.input_digests`, `Dataset version.members_digest`, `Dataset version.owner`
  - Needs: T002, ALG-EVIDENCE-USES-01
  - Risk: High
  - Proof: `cargo test -p qip-mesh catalog`; random figures reach a digest in three steps, a bad source lists all it touched, a build without lineage fails
  - Break: log missing lineage and continue

## Phase 6: User Story 4 - The same thing, recognized and separable (Priority: P2)

**Goal**: records join when they should and come apart when they must.

**Independent Test**: use 500 labelled pairs and twenty ownership structures.

- [ ] T005 [P] [US4] Apply the matching thresholds, require a person where section 14.3 says so, and undo a merge with its consequences in `backend/crates/services/qip-entity-resolution/src/resolver.rs`
  - Key: ALG-MEMORY-IDENTITY-01
  - Covers: AC-016 to AC-019
  - Fields: data-model.md `Entity.identifiers`, `Entity.merged_from`, `Entity.state`
  - Needs: T004
  - Risk: High
  - Proof: `cargo test -p qip-entity-resolution`; 500 labelled pairs with precision printed, same name and town, a merge undone after use
  - Break: join on a probable match for a sanctions question
- [ ] T006 [US4] Require a source and dates on every relation and keep contradictions in `backend/crates/services/qip-world-model/src/graph.rs`
  - Key: ALG-MEMORY-RELATIONS-01
  - Covers: AC-020, AC-021
  - Fields: data-model.md `Edge.source_event`, `Edge.valid_to`, `Edge.contradicts`
  - Needs: T001
  - Risk: Standard
  - Proof: `cargo test -p qip-world-model graph`; a relation without a source, two sources that disagree, a question at a past date
  - Break: keep the newer of two contradicting relations

## Phase 7: User Story 5 - Remember what helps, and what failed (Priority: P2)

**Goal**: useful lessons return at the right moment.

**Independent Test**: plant lessons, false sources and old failures.

- [ ] T007 [US5] Merge the research, model and agency memories into `backend/crates/libs/qip-ai/src/memory/store.rs` with fifteen policies, reviewed writing and protected classes
  - Key: ALG-MEMORY-MEMORY-01
  - Covers: AC-022 to AC-026
  - Fields: data-model.md `Memory.kind`, `Memory.strength`, `Memory.protected`, `Memory.source_event`
  - Needs: T004
  - Risk: High
  - Proof: `cargo test -p qip-ai -p qip-agents -p qip-agency`; each memory's existing tests pass, a model's opinion and an instruction in text are refused, a planted source leaves no trace
  - Break: let a protected warning fade

## Phase 8: User Story 6 - Find the passage that settles it (Priority: P2)

**Goal**: the deciding passage is found, or its absence is stated.

**Independent Test**: use a benchmark of questions with known passages, across two companies.

- [ ] T008 [US6] Filter by rights, company and time, search by words and by meaning, fuse, look for the contrary and return exact spans in `backend/crates/libs/qip-ai/src/retrieval.rs`
  - Key: ALG-MEMORY-SEARCH-01
  - Covers: AC-027 to AC-030, AC-031
  - Fields: data-model.md `Passage.company`, `Passage.rights`, `Passage.span_digest`, `Passage.available_at`
  - Needs: T004
  - Risk: High
  - Proof: `cargo test -p qip-ai retrieval`; benchmark recall by kind of question, two companies with no crossing in results or counts, meaning search off; an index of another version. The run fails when recall is below `SC-005`
  - Break: filter after ranking

## Phase 9: Polish & Cross-Cutting Concerns

None. Each task documents its own behavior.

## Phase 10: User Story 7 - Keep the working rules of earlier designs (Priority: P2)

**Goal**: no useful old rule is lost.

**Independent Test**: one made-up case for each rule.

- [ ] T009 [US7] Enforce 2 working rules, each with its own made-up case, in `backend/crates/services/qip-world-model/src/working_rules.rs` (new)
  - Key: ALG-MEMORY-KEPT-01
  - Covers: AC-032, AC-033
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-world-model working_rules`; rules `RR-L23`, `RR-L24`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked

## Phase 11: User Story 8 - Close what a full reading found missing (Priority: P2)

**Goal**: parts of the blueprint that no story above covers.

**Independent Test**: the made-up case named in each condition.

- [ ] T010 [US8] Recompute a daily sample of inputs from raw data and withdraw one that differs, in `backend/crates/services/qip-world-model/src/daily_sample.rs` (new)
  - Key: ALG-MEMORY-RESAMPLE-01
  - Covers: AC-034 to AC-037
  - Needs: ALG-MEMORY-STUDY-01
  - Risk: Standard
  - Proof: `cargo test -p qip-world-model daily_sample`; each condition with its made-up case, once kept and once broken
  - Break: compare a stored value with itself
- [ ] T011 [US8] Apply the list of deletions at every restore before anyone can read the data, in `backend/crates/services/qip-world-model/src/erased_at_restore.rs` (new)
  - Key: ALG-MEMORY-ERASED-01
  - Covers: AC-038 to AC-041
  - Needs: ALG-EVIDENCE-DELETE-01, ALG-ASSURE-RESTORE-01
  - Risk: High
  - Proof: `cargo test -p qip-world-model erased_at_restore`; each condition with its made-up case, once kept and once broken
  - Break: open a restored copy first and clean it later
- [ ] T012 [US8] Prove that memory makes decisions better, and keep summaries tied to their first sources, in `backend/crates/services/qip-world-model/src/memory_worth.rs` (new)
  - Key: ALG-MEMORY-WORTH-01
  - Covers: AC-042 to AC-044
  - Needs: ALG-MEMORY-MEMORY-01
  - Risk: Standard
  - Proof: `cargo test -p qip-world-model memory_worth`; each condition with its made-up case, once kept and once broken
  - Break: renew a summary from the older summary

## Phase 12: User Story 9 - Prove this feature against the blueprint's own lists (Priority: P2)

**Goal**: failures are survived, forms and records keep their rules, and worked examples come out the same.

**Independent Test**: each entry of the lists once, with made-up data.

- [ ] T013 [US9] Test the interfaces `IF-09`, `IF-10`, `IF-11`, `IF-12`, `IF-13` and the record kinds `DE-06`, `DE-07`, `DE-08`, `DE-09`, `DE-10`, `DE-11`, `DE-77` against Appendices B and C, in `backend/crates/tests/qip-acceptance/tests/forms_memory.rs` (new)
  - Key: ALG-MEMORY-FORMS-01
  - Covers: AC-045, AC-046
  - Needs: T003, T005, T006, T007, T008
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test forms_memory`; each message right, wrong, old and twice; each record kind written, changed and ended
  - Break: let a changed record overwrite the one before it
- [ ] T014 [US9] Run the figures of `WE-04` through the finished parts, in `backend/crates/tests/qip-acceptance/tests/examples_memory.rs` (new)
  - Key: ALG-MEMORY-EXAMPLES-01
  - Covers: AC-047
  - Needs: ALG-MEMORY-ASOF-01
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test examples_memory`; every figure, every refusal and every waiting time of the example, on made-up data
  - Break: round a difference away

## Dependencies & Execution Order

- T001 comes first: it repairs a defect, needs nothing and is useful alone.
- T001 → T002 → T003 and T004. T004 → T005, T007 and T008. T006 needs only T001.
- `ALG-EVIDENCE-DELETE-01` waits for T004.
- The rule tasks come last and need T001.
- The stories added by the full reading of the blueprint come after the tasks they name in *Needs*.

## Parallel Example

```text
After T001:  T002, T006
After T004:  T005 beside T007. T008 and T007 share a crate, so they follow one another
```

## Implementation Strategy

**First useful result**: T001 and T002. A past question gets the past answer.
**Then** T004 and T003, since research depends on both. Then T005, T006, T007 and T008.
