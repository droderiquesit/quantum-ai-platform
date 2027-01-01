# Tasks: Evidence Acquisition

**Input**: Design documents from `specs/004-evidence-acquisition/`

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

## Phase 3: User Story 1 - Collect only what may be collected (Priority: P1) 🎯 MVP

**Goal**: nothing is fetched or used without a recorded right.

**Independent Test**: try to fetch from hosts that are registered, unregistered, lapsed and newly prohibited.

- [ ] T001 [US1] Record twelve permissions, terms, reader and expiry for each source, default prohibited, and generate the signed outbound list from active records in `backend/crates/services/qip-data-finder/src/legal.rs` and `backend/crates/services/qip-data-finder/src/registration.rs`
  - Key: ALG-EVIDENCE-REGISTER-01
  - Covers: AC-001 to AC-003, AC-030
  - Fields: data-model.md `Source.state`, `Source.hosts`, `Rights record.permissions`, `Rights record.valid_to`, `Rights record.read_by`
  - Needs: none
  - Risk: High
  - Proof: `cargo test -p qip-data-finder`; unregistered, unread, unclear and lapsed sources; the last signed list after an outage; a changed page of terms
  - Break: treat an unread permission as allowed
- [ ] T002 [US1] Check rights at every read, export, dataset build and training start, with the most restrictive part winning, in `backend/crates/services/qip-data-finder/src/legal.rs` and its callers in `backend/crates/services/qip-mesh/src/catalog.rs` and `backend/crates/services/qip-training/src/lib.rs`
  - Key: ALG-EVIDENCE-USES-01
  - Covers: AC-004, AC-005
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-data-finder -p qip-mesh -p qip-training`; planted no-training material refused at build and at start, a mixed dataset takes the strictest right
  - Break: check only the first source of a mix

## Phase 4: User Story 2 - Keep the original, then check it (Priority: P1)

**Goal**: the original is kept and nothing unchecked is readable.

**Independent Test**: feed malformed, hostile, oversized and truthful-looking wrong inputs.

- [ ] T003 [US2] Keep exact bytes where permitted, or the digest and reason, before acknowledging, and ignore links that leave the register, in `backend/crates/services/qip-market-ingestion/src/connector/runtime.rs`
  - Key: ALG-EVIDENCE-RAW-01
  - Covers: AC-006, AC-007, AC-008
  - Fields: data-model.md `Raw object.digest`, `Raw object.not_kept_reason`, `Raw object.fetched_at`
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-market-ingestion`; a redirect and an instruction to another host, an expanding file, a stop between storing and acknowledging
  - Break: acknowledge before storing
- [ ] T004 [US2] Put every input through size, type, schema, plausibility and instruction checks, using `backend/crates/services/qip-web-trust/src/poisoning.rs`, in `backend/crates/services/qip-market-ingestion/src/connector/quarantine.rs`
  - Key: ALG-EVIDENCE-CHECKS-01
  - Covers: AC-009, AC-010, AC-011
  - Fields: data-model.md `Check result.outcome`, `Check result.action`
  - Needs: T003
  - Risk: High
  - Proof: `cargo test -p qip-market-ingestion -p qip-web-trust`; a fixed hostile corpus with its catch rate printed, a check that is down
  - Break: let an input through when the check times out

## Phase 5: User Story 3 - One shape for every fact (Priority: P1)

**Goal**: any stored input can be converted again with the same result.

**Independent Test**: convert a year of synthetic inputs twice and compare byte for byte.

- [ ] T005 [US3] Convert clean inputs by versioned mapping data to one form with all times, in `backend/crates/services/qip-market-ingestion/src/connector/envelope.rs`, with the journeys in `backend/crates/tests/qip-acceptance/tests/evidence_journeys.rs` (new)
  - Key: ALG-EVIDENCE-CONVERT-01
  - Covers: AC-012 to AC-016, AC-034
  - Fields: data-model.md `Canonical event.times`, `Canonical event.fingerprint`, `Canonical event.corrects`, `Canonical event.mapping_version`
  - Needs: T004
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test evidence_journeys`; a year converted twice is byte-identical, duplicates, corrections, an unmapped field, publication before fetch; one name in three scripts
  - Break: overwrite the event a correction points to

## Phase 6: User Story 4 - Listen without losing anything (Priority: P2)

**Goal**: a pushed signal is complete or says what is missing.

**Independent Test**: inject duplicates, disorder, false signatures and a ten-minute gap.

- [ ] T006 [P] [US4] Verify, order and complete pushed messages within bounds in `backend/crates/services/qip-streaming/src/envelope.rs`, using `backend/crates/edge/qip-sequencing/src/tracker.rs`
  - Key: ALG-EVIDENCE-STREAMS-01
  - Covers: AC-017, AC-018, AC-019, AC-027
  - Needs: T005
  - Risk: Standard
  - Proof: `cargo test -p qip-streaming -p qip-sequencing`; false signature, old time, repeat, disorder, a ten-minute gap, a flood; a missing closing file and a late one
  - Break: drop the gap report when the buffer is full

## Phase 7: User Story 5 - Spend attention where it matters (Priority: P2)

**Goal**: collection costs follow decisions.

**Independent Test**: simulate a week of schedules, limits and a closed deal.

- [ ] T007 [P] [US5] Drive collection from `backend/crates/services/qip-ingest-fabric/src/frontier.rs` and `backend/crates/services/qip-ingest-fabric/src/budget.rs`, report missing items, and remove the overlapping schedule in `backend/crates/services/qip-data-finder/src/lifecycle.rs`
  - Key: ALG-EVIDENCE-PACE-01
  - Covers: AC-020, AC-021, AC-022
  - Fields: data-model.md `Source.interval`, `Source.rate_limit`, `Source.serves`
  - Needs: T001
  - Risk: Standard
  - Proof: `cargo test -p qip-ingest-fabric -p qip-data-finder`; a simulated week of backlog, a closed deal, an item twice its interval late
  - Break: count a provider's pause as a failed fetch and retry at once

## Phase 8: User Story 6 - Propose better sources (Priority: P3)

**Goal**: software finds sources; people admit them.

**Independent Test**: give it an open question with a known best source.

- [ ] T008 [US6] End discovery in a proposal with value, cost and terms, behind a switch for `OD-AUTOSOURCE`, in `backend/crates/services/qip-data-finder/src/finder.rs`
  - Key: ALG-EVIDENCE-PROPOSE-01
  - Covers: AC-023, AC-024, AC-031, AC-032, AC-033
  - Fields: data-model.md `Source proposal.expected_value`, `Source proposal.trial_ends`
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-data-finder`; the finder cannot make a source active, a trial that changed nothing is retired; existing legality tests pass; a planted empty cell with high value; two sources that differ by a day; a planted surprise with a public record
  - Break: let a score above a threshold activate a source

## Phase 9: User Story 7 - Forget when required (Priority: P2)

**Goal**: forgetting is complete and provable.

**Independent Test**: delete a planted source and look for every trace.

- [ ] T009 [US7] Delete a source with everything derived from it, respect holds, and issue a certificate in `backend/crates/runtime/qip-kernel/src/evidence_removal.rs`
  - Key: ALG-EVIDENCE-DELETE-01
  - Covers: AC-025, AC-026, AC-028, AC-029
  - Fields: data-model.md `Deletion certificate.derived`, `Deletion certificate.backups_until`, `Deletion certificate.due_on`
  - Needs: T005, ALG-MEMORY-LINEAGE-01
  - Risk: High
  - Proof: `cargo test -p qip-kernel evidence_removal`; a planted source has no trace in any derived kind, a held subject stays; a planted personal record and a label set too low; one person across three sources
  - Break: certify with one derived item still listed

## Phase 10: Polish & Cross-Cutting Concerns

None. Each task documents its own behavior.

## Phase 11: User Story 8 - Keep the working rules of earlier designs (Priority: P2)

**Goal**: no useful old rule is lost.

**Independent Test**: one made-up case for each rule.

- [ ] T010 [US8] Enforce 9 working rules, each with its own made-up case, in `backend/crates/services/qip-data-finder/src/working_rules_1.rs` (new)
  - Key: ALG-EVIDENCE-KEPT-01
  - Covers: AC-035
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-data-finder working_rules_1`; rules `RR-D01`, `RR-D02`, `RR-D03`, `RR-D04`, `RR-D05`, `RR-D06`, `RR-D07`, `RR-D08`, `RR-D09`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked
- [ ] T011 [US8] Enforce 9 working rules, each with its own made-up case, in `backend/crates/services/qip-data-finder/src/working_rules_2.rs` (new)
  - Key: ALG-EVIDENCE-KEPT-02
  - Covers: AC-036, AC-037
  - Needs: T010
  - Risk: High
  - Proof: `cargo test -p qip-data-finder working_rules_2`; rules `RR-D10`, `RR-D11`, `RR-D12`, `RR-D13`, `RR-D14`, `RR-D15`, `RR-D16`, `RR-D17`, `RR-D18`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked

## Dependencies & Execution Order

- T001 comes first. It changes no program until the switch is turned.
- T001 → T003 → T004 → T005 → T006. T002, T007 and T008 need only T001.
- T009 waits for lineage in `ALG-MEMORY`.
- The rule tasks come last and need T001.

## Parallel Example

```text
After T001:  T003 beside T007. T002 and T008 touch the same crate as T001 and T007, so they follow one at a time
```

## Implementation Strategy

**First useful result**: T001, T003, T004 and T005 for one free official source replayed from a stored sample.
**Then** T002, because training and export are where a right is most easily broken. Then T007, T009, T008, T006.
