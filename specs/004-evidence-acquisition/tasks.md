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

## Phase 12: User Story 9 - Close what a full reading found missing (Priority: P2)

**Goal**: parts of the blueprint that no story above covers.

**Independent Test**: the made-up case named in each condition.

- [ ] T012 [US9] Hold every outside adapter to one contract with one shared test suite, in `backend/crates/services/qip-data-finder/src/adapter_suite.rs` (new)
  - Key: ALG-EVIDENCE-ADAPTERS-01
  - Covers: AC-038 to AC-040
  - Needs: ALG-EVIDENCE-CONVERT-01
  - Risk: Standard
  - Proof: `cargo test -p qip-data-finder adapter_suite`; each condition with its made-up case, once kept and once broken
  - Break: let an adapter switch the suite off
- [ ] T013 [US9] Compute how often to check each source from its cost, its rate of change and the price of being late, in `backend/crates/services/qip-data-finder/src/best_interval.rs` (new)
  - Key: ALG-EVIDENCE-RHYTHM-01
  - Covers: AC-041 to AC-043
  - Needs: ALG-EVIDENCE-PACE-01
  - Risk: Standard
  - Proof: `cargo test -p qip-data-finder best_interval`; each condition with its made-up case, once kept and once broken
  - Break: look at every source each hour
- [ ] T014 [US9] Test each kind of interface and file format for its known trap before first use, in `backend/crates/services/qip-data-finder/src/format_traps.rs` (new)
  - Key: ALG-EVIDENCE-TRAPS-01
  - Covers: AC-044 to AC-047
  - Needs: ALG-EVIDENCE-CONVERT-01
  - Risk: High
  - Proof: `cargo test -p qip-data-finder format_traps`; each condition with its made-up case, once kept and once broken
  - Break: read a cut-off list as complete
- [ ] T015 [US9] Hold paid sources to portfolio rules and measure how much each one really adds, in `backend/crates/services/qip-data-finder/src/paid_sources.rs` (new)
  - Key: ALG-EVIDENCE-PAID-01
  - Covers: AC-048 to AC-051
  - Needs: ALG-EVIDENCE-PROPOSE-01, ALG-ALLOC-COST-01
  - Risk: High
  - Proof: `cargo test -p qip-data-finder paid_sources`; each condition with its made-up case, once kept and once broken
  - Break: renew a source because it was renewed before
- [ ] T016 [US9] Protect entrusted ways in: company databases, labelled mail and recordings, in `backend/crates/services/qip-data-finder/src/entrusted_ways.rs` (new)
  - Key: ALG-EVIDENCE-ENTRUSTED-01
  - Covers: AC-052 to AC-054
  - Needs: ALG-EVIDENCE-USES-01
  - Risk: High
  - Proof: `cargo test -p qip-data-finder entrusted_ways`; each condition with its made-up case, once kept and once broken
  - Break: take all mail and filter it later
- [ ] T017 [US9] Mark results from live data as early, complete or revised, and let money use complete ones only, in `backend/crates/services/qip-data-finder/src/complete_windows.rs` (new)
  - Key: ALG-EVIDENCE-COMPLETE-01
  - Covers: AC-055 to AC-058
  - Needs: ALG-EVIDENCE-STREAMS-01
  - Risk: High
  - Proof: `cargo test -p qip-data-finder complete_windows`; each condition with its made-up case, once kept and once broken
  - Break: let a money decision use an early result
- [ ] T018 [US9] Slow low-value sources first when work piles up, and prove that a doubled peak loses nothing, in `backend/crates/services/qip-data-finder/src/load_shedding.rs` (new)
  - Key: ALG-EVIDENCE-LOAD-01
  - Covers: AC-059 to AC-061
  - Needs: ALG-EVIDENCE-PACE-01
  - Risk: Standard
  - Proof: `cargo test -p qip-data-finder load_shedding`; each condition with its made-up case, once kept and once broken
  - Break: pause the halt message with the rest
- [ ] T019 [US9] Lower the weight of a source whose claims stop holding and flag sudden shifts, in `backend/crates/services/qip-data-finder/src/source_weight.rs` (new)
  - Key: ALG-EVIDENCE-TRUST-01
  - Covers: AC-062 to AC-064
  - Needs: ALG-EVIDENCE-CHECKS-01
  - Risk: High
  - Proof: `cargo test -p qip-data-finder source_weight`; each condition with its made-up case, once kept and once broken
  - Break: keep a weight that was earned long ago
- [ ] T020 [US9] Rebuild history beside the live tables and swap only after a comparison, in `backend/crates/services/qip-streaming/src/rebuild_beside.rs` (new)
  - Key: ALG-EVIDENCE-REBUILT-01
  - Covers: AC-065 to AC-067
  - Needs: ALG-EVIDENCE-STREAMS-01
  - Risk: High
  - Proof: `cargo test -p qip-streaming rebuild_beside`; a right rebuild, a planted difference, a rebuild that stops halfway
  - Break: write the rebuild into the live table

## Phase 13: User Story 10 - Prepare a reader for every kind of source (Priority: P2)

**Goal**: each of the 74 source families has its record, its rights answer, its reader and its sample.

**Independent Test**: recorded or made-up samples; nothing is fetched.

- [ ] T021 [US10] Write the source record, the rights answer and the reader of `SRC-01`, `SRC-02`, `SRC-03`, `SRC-04`, each with a recorded or made-up sample, in `backend/crates/services/qip-ingest-fabric/src/readers/filings_official_series.rs` (new)
  - Key: ALG-EVIDENCE-FEED-01
  - Covers: AC-068 to AC-070
  - Needs: ALG-EVIDENCE-REGISTER-01, ALG-EVIDENCE-CHECKS-01, ALG-EVIDENCE-CONVERT-01
  - Risk: Standard
  - Proof: `cargo test -p qip-ingest-fabric readers`; a right sample, a changed form, a revision, an unread term; nothing is fetched
  - Break: overwrite the first version
- [ ] T022 [US10] Write the source record, the rights answer and the reader of `SRC-05`, `SRC-06`, `SRC-07`, `SRC-13`, `SRC-14`, each with a recorded or made-up sample, in `backend/crates/services/qip-ingest-fabric/src/readers/rates_positions_bonds_ratings.rs` (new)
  - Key: ALG-EVIDENCE-FEED-02
  - Covers: AC-070 to AC-072
  - Needs: ALG-EVIDENCE-REGISTER-01, ALG-EVIDENCE-CHECKS-01, ALG-EVIDENCE-CONVERT-01
  - Risk: Standard
  - Proof: `cargo test -p qip-ingest-fabric readers`; a right sample, a changed form, a revision, an unread term; nothing is fetched
  - Break: date it with the day it describes
- [ ] T023 [US10] Write the source record, the rights answer and the reader of `SRC-08`, `SRC-09`, `SRC-10`, `SRC-16`, each with a recorded or made-up sample, in `backend/crates/services/qip-ingest-fabric/src/readers/prices_from_markets_venues.rs` (new)
  - Key: ALG-EVIDENCE-FEED-03
  - Covers: AC-070, AC-073, AC-074
  - Needs: ALG-EVIDENCE-REGISTER-01, ALG-EVIDENCE-CHECKS-01, ALG-EVIDENCE-CONVERT-01
  - Risk: Standard
  - Proof: `cargo test -p qip-ingest-fabric readers`; a right sample, a changed form, a revision, an unread term; nothing is fetched
  - Break: use the average of both
- [ ] T024 [US10] Write the source record, the rights answer and the reader of `SRC-11`, `SRC-12`, `SRC-15`, `SRC-17`, each with a recorded or made-up sample, in `backend/crates/services/qip-ingest-fabric/src/readers/names_funds_property.rs` (new)
  - Key: ALG-EVIDENCE-FEED-04
  - Covers: AC-070, AC-075, AC-076
  - Needs: ALG-EVIDENCE-REGISTER-01, ALG-EVIDENCE-CHECKS-01, ALG-EVIDENCE-CONVERT-01
  - Risk: Standard
  - Proof: `cargo test -p qip-ingest-fabric readers`; a right sample, a changed form, a revision, an unread term; nothing is fetched
  - Break: create a second company
- [ ] T025 [US10] Write the source record, the rights answer and the reader of `SRC-18`, `SRC-19`, `SRC-20`, `SRC-21`, each with a recorded or made-up sample, in `backend/crates/services/qip-ingest-fabric/src/readers/official_us_economy.rs` (new)
  - Key: ALG-EVIDENCE-FEED-05
  - Covers: AC-070, AC-077, AC-078
  - Needs: ALG-EVIDENCE-REGISTER-01, ALG-EVIDENCE-CHECKS-01, ALG-EVIDENCE-CONVERT-01
  - Risk: Standard
  - Proof: `cargo test -p qip-ingest-fabric readers`; a right sample, a changed form, a revision, an unread term; nothing is fetched
  - Break: load only the newest table
- [ ] T026 [US10] Write the source record, the rights answer and the reader of `SRC-22`, `SRC-23`, `SRC-24`, `SRC-26`, each with a recorded or made-up sample, in `backend/crates/services/qip-ingest-fabric/src/readers/world_economy_expert_forecasts.rs` (new)
  - Key: ALG-EVIDENCE-FEED-06
  - Covers: AC-070, AC-079, AC-080
  - Needs: ALG-EVIDENCE-REGISTER-01, ALG-EVIDENCE-CHECKS-01, ALG-EVIDENCE-CONVERT-01
  - Risk: Standard
  - Proof: `cargo test -p qip-ingest-fabric readers`; a right sample, a changed form, a revision, an unread term; nothing is fetched
  - Break: scale the old part without a mark
- [ ] T027 [US10] Write the source record, the rights answer and the reader of `SRC-25`, `SRC-27`, `SRC-28`, `SRC-29`, each with a recorded or made-up sample, in `backend/crates/services/qip-ingest-fabric/src/readers/public_spending_loans_banks_registers.rs` (new)
  - Key: ALG-EVIDENCE-FEED-07
  - Covers: AC-070, AC-081, AC-082
  - Needs: ALG-EVIDENCE-REGISTER-01, ALG-EVIDENCE-CHECKS-01, ALG-EVIDENCE-CONVERT-01
  - Risk: Standard
  - Proof: `cargo test -p qip-ingest-fabric readers`; a right sample, a changed form, a revision, an unread term; nothing is fetched
  - Break: join them by name alone
- [ ] T028 [US10] Write the source record, the rights answer and the reader of `SRC-30`, `SRC-31`, `SRC-37`, `SRC-41`, each with a recorded or made-up sample, in `backend/crates/services/qip-ingest-fabric/src/readers/courts_claims_insolvency_licences.rs` (new)
  - Key: ALG-EVIDENCE-FEED-08
  - Covers: AC-070, AC-083, AC-084
  - Needs: ALG-EVIDENCE-REGISTER-01, ALG-EVIDENCE-CHECKS-01, ALG-EVIDENCE-CONVERT-01
  - Risk: High
  - Proof: `cargo test -p qip-ingest-fabric readers`; a right sample, a changed form, a revision, an unread term; nothing is fetched
  - Break: keep the whole file
- [ ] T029 [US10] Write the source record, the rights answer and the reader of `SRC-32`, `SRC-33`, `SRC-34`, `SRC-35`, `SRC-36`, each with a recorded or made-up sample, in `backend/crates/services/qip-ingest-fabric/src/readers/businesses_sale.rs` (new)
  - Key: ALG-EVIDENCE-FEED-09
  - Covers: AC-070, AC-085, AC-086
  - Needs: ALG-EVIDENCE-REGISTER-01, ALG-EVIDENCE-CHECKS-01, ALG-EVIDENCE-CONVERT-01
  - Risk: Standard
  - Proof: `cargo test -p qip-ingest-fabric readers`; a right sample, a changed form, a revision, an unread term; nothing is fetched
  - Break: read the page with a slower robot
- [ ] T030 [US10] Write the source record, the rights answer and the reader of `SRC-38`, `SRC-39`, `SRC-40`, each with a recorded or made-up sample, in `backend/crates/services/qip-ingest-fabric/src/readers/franchise_property_private_capital_data.rs` (new)
  - Key: ALG-EVIDENCE-FEED-10
  - Covers: AC-070, AC-087, AC-088
  - Needs: ALG-EVIDENCE-REGISTER-01, ALG-EVIDENCE-CHECKS-01, ALG-EVIDENCE-CONVERT-01
  - Risk: High
  - Proof: `cargo test -p qip-ingest-fabric readers`; a right sample, a changed form, a revision, an unread term; nothing is fetched
  - Break: store it for later
- [ ] T031 [US10] Write the source record, the rights answer and the reader of `SRC-42`, `SRC-43`, `SRC-44`, `SRC-45`, each with a recorded or made-up sample, in `backend/crates/services/qip-ingest-fabric/src/readers/news_law_sanctions.rs` (new)
  - Key: ALG-EVIDENCE-FEED-11
  - Covers: AC-070, AC-089, AC-090
  - Needs: ALG-EVIDENCE-REGISTER-01, ALG-EVIDENCE-CHECKS-01, ALG-EVIDENCE-CONVERT-01
  - Risk: Standard
  - Proof: `cargo test -p qip-ingest-fabric readers`; a right sample, a changed form, a revision, an unread term; nothing is fetched
  - Break: wait for the weekly load
- [ ] T032 [US10] Write the source record, the rights answer and the reader of `SRC-46`, `SRC-47`, `SRC-48`, `SRC-49`, each with a recorded or made-up sample, in `backend/crates/services/qip-ingest-fabric/src/readers/weather_energy_farming_freight.rs` (new)
  - Key: ALG-EVIDENCE-FEED-12
  - Covers: AC-070, AC-091, AC-092
  - Needs: ALG-EVIDENCE-REGISTER-01, ALG-EVIDENCE-CHECKS-01, ALG-EVIDENCE-CONVERT-01
  - Risk: Standard
  - Proof: `cargo test -p qip-ingest-fabric readers`; a right sample, a changed form, a revision, an unread term; nothing is fetched
  - Break: keep only what really came
- [ ] T033 [US10] Write the source record, the rights answer and the reader of `SRC-50`, `SRC-51`, `SRC-60`, `SRC-61`, each with a recorded or made-up sample, in `backend/crates/services/qip-ingest-fabric/src/readers/maps_hazards_open_knowledge.rs` (new)
  - Key: ALG-EVIDENCE-FEED-13
  - Covers: AC-070, AC-093, AC-094
  - Needs: ALG-EVIDENCE-REGISTER-01, ALG-EVIDENCE-CHECKS-01, ALG-EVIDENCE-CONVERT-01
  - Risk: Standard
  - Proof: `cargo test -p qip-ingest-fabric readers`; a right sample, a changed form, a revision, an unread term; nothing is fetched
  - Break: treat open as free of duties
- [ ] T034 [US10] Write the source record, the rights answer and the reader of `SRC-52`, `SRC-53`, `SRC-54`, `SRC-55`, each with a recorded or made-up sample, in `backend/crates/services/qip-ingest-fabric/src/readers/papers_patents.rs` (new)
  - Key: ALG-EVIDENCE-FEED-14
  - Covers: AC-070, AC-095, AC-096
  - Needs: ALG-EVIDENCE-REGISTER-01, ALG-EVIDENCE-CHECKS-01, ALG-EVIDENCE-CONVERT-01
  - Risk: Standard
  - Proof: `cargo test -p qip-ingest-fabric readers`; a right sample, a changed form, a revision, an unread term; nothing is fetched
  - Break: keep the claim because others cite the paper
- [ ] T035 [US10] Write the source record, the rights answer and the reader of `SRC-56`, `SRC-57`, `SRC-58`, `SRC-59`, each with a recorded or made-up sample, in `backend/crates/services/qip-ingest-fabric/src/readers/software_flaws_prices_vendors_tests.rs` (new)
  - Key: ALG-EVIDENCE-FEED-15
  - Covers: AC-070, AC-097, AC-098
  - Needs: ALG-EVIDENCE-REGISTER-01, ALG-EVIDENCE-CHECKS-01, ALG-EVIDENCE-CONVERT-01
  - Risk: Standard
  - Proof: `cargo test -p qip-ingest-fabric readers`; a right sample, a changed form, a revision, an unread term; nothing is fetched
  - Break: find out from the bill
- [ ] T036 [US10] Write the source record, the rights answer and the reader of `SRC-62`, `SRC-63`, `SRC-64`, `SRC-65`, `SRC-66`, `SRC-67`, each with a recorded or made-up sample, in `backend/crates/services/qip-ingest-fabric/src/readers/search_talk_reviews_shops_jobs.rs` (new)
  - Key: ALG-EVIDENCE-FEED-16
  - Covers: AC-070, AC-099, AC-100
  - Needs: ALG-EVIDENCE-REGISTER-01, ALG-EVIDENCE-CHECKS-01, ALG-EVIDENCE-CONVERT-01
  - Risk: Standard
  - Proof: `cargo test -p qip-ingest-fabric readers`; a right sample, a changed form, a revision, an unread term; nothing is fetched
  - Break: follow an instruction found on a page
- [ ] T037 [US10] Write the source record, the rights answer and the reader of `SRC-68`, `SRC-69`, `SRC-70`, `SRC-71`, each with a recorded or made-up sample, in `backend/crates/services/qip-ingest-fabric/src/readers/our_own_books_companies_deal_rooms_mail.rs` (new)
  - Key: ALG-EVIDENCE-FEED-17
  - Covers: AC-070, AC-101, AC-102
  - Needs: ALG-EVIDENCE-REGISTER-01, ALG-EVIDENCE-CHECKS-01, ALG-EVIDENCE-CONVERT-01
  - Risk: High
  - Proof: `cargo test -p qip-ingest-fabric readers`; a right sample, a changed form, a revision, an unread term; nothing is fetched
  - Break: let research on shares read it
- [ ] T038 [US10] Write the source record, the rights answer and the reader of `SRC-72`, `SRC-73`, `SRC-74`, each with a recorded or made-up sample, in `backend/crates/services/qip-ingest-fabric/src/readers/product_use_own_telemetry_own_history.rs` (new)
  - Key: ALG-EVIDENCE-FEED-18
  - Covers: AC-070, AC-103, AC-104
  - Needs: ALG-EVIDENCE-REGISTER-01, ALG-EVIDENCE-CHECKS-01, ALG-EVIDENCE-CONVERT-01
  - Risk: High
  - Proof: `cargo test -p qip-ingest-fabric readers`; a right sample, a changed form, a revision, an unread term; nothing is fetched
  - Break: delete the totals or keep the name

## Phase 14: User Story 11 - Prove this feature against the blueprint's own lists (Priority: P2)

**Goal**: failures are survived, forms and records keep their rules, and worked examples come out the same.

**Independent Test**: each entry of the lists once, with made-up data.

- [ ] T039 [US11] Plant the failures `FM-074` to `FM-080` (data and evidence) one at a time and check signal, first response, warning and recovery, in `backend/crates/tests/qip-acceptance/tests/drills_evidence_01.rs` (new)
  - Key: ALG-EVIDENCE-DRILL-01
  - Covers: AC-105, AC-106
  - Needs: ALG-EVIDENCE-STREAMS-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test drills_evidence_01`; each entry of §47.8 once, on a test copy with made-up data; a silent failure
  - Break: let one failure pass without its signal and still report the drill as good
- [ ] T040 [US11] Plant the failures `FM-081` to `FM-087` (data and evidence) one at a time and check signal, first response, warning and recovery, in `backend/crates/tests/qip-acceptance/tests/drills_evidence_02.rs` (new)
  - Key: ALG-EVIDENCE-DRILL-02
  - Covers: AC-106, AC-107
  - Needs: ALG-EVIDENCE-STREAMS-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test drills_evidence_02`; each entry of §47.8 once, on a test copy with made-up data; a silent failure
  - Break: let one failure pass without its signal and still report the drill as good
- [ ] T041 [US11] Test the interfaces `IF-05`, `IF-06`, `IF-07`, `IF-08`, `IF-14`, `IF-68` and the record kinds `DE-01`, `DE-02`, `DE-03`, `DE-04`, `DE-05` against Appendices B and C, in `backend/crates/tests/qip-acceptance/tests/forms_evidence.rs` (new)
  - Key: ALG-EVIDENCE-FORMS-01
  - Covers: AC-108, AC-109
  - Needs: T002, T006, T007, T008, T009
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test forms_evidence`; each message right, wrong, old and twice; each record kind written, changed and ended
  - Break: let a changed record overwrite the one before it
- [ ] T042 [US11] Run the figures of `WE-02`, `WE-03` through the finished parts, in `backend/crates/tests/qip-acceptance/tests/examples_evidence.rs` (new)
  - Key: ALG-EVIDENCE-EXAMPLES-01
  - Covers: AC-110
  - Needs: ALG-EVIDENCE-PROPOSE-01
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test examples_evidence`; every figure, every refusal and every waiting time of the example, on made-up data
  - Break: round a difference away

## Dependencies & Execution Order

- T001 comes first. It changes no program until the switch is turned.
- T001 → T003 → T004 → T005 → T006. T002, T007 and T008 need only T001.
- T009 waits for lineage in `ALG-MEMORY`.
- The rule tasks come last and need T001.
- The stories added by the full reading of the blueprint come after the tasks they name in *Needs*.

## Parallel Example

```text
After T001:  T003 beside T007. T002 and T008 touch the same crate as T001 and T007, so they follow one at a time
```

## Implementation Strategy

**First useful result**: T001, T003, T004 and T005 for one free official source replayed from a stored sample.
**Then** T002, because training and export are where a right is most easily broken. Then T007, T009, T008, T006.
