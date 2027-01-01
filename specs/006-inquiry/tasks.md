# Tasks: Inquiry

**Input**: Design documents from `specs/006-inquiry/`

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

## Phase 3: User Story 1 - Get numbers from calculation (Priority: P1) 🎯 MVP

**Goal**: every shown number can be traced and repeated.

**Independent Test**: run reference cases, 10,000 random cases and broken inputs.

- [ ] T001 [US1] Add the calculation record, the finance functions with a second implementation each, and the refusal of bad inputs in `backend/crates/libs/qip-calculation/` (new), on `backend/crates/libs/qip-numerics/src/lib.rs` and `backend/crates/libs/qip-core/src/decimal.rs`
  - Key: ALG-INQUIRY-CALC-01
  - Covers: AC-001, AC-002, AC-003
  - Fields: data-model.md `Calculation record.second_result`, `Calculation record.tolerance`, `Calculation record.inputs`, `Calculation record.unit`
  - Needs: none
  - Risk: High
  - Proof: `cargo test -p qip-calculation`; reference cases, 10,000 random cases for each function, missing, non-finite and wrongly measured inputs
  - Break: return the first result when the second differs
- [ ] T002 [US1] Refuse or mark result numbers without an identifier where the API builds its answers, in `backend/crates/apps/qip-api/src/`
  - Key: ALG-INQUIRY-SHOWN-01
  - Covers: AC-004
  - Needs: T001
  - Risk: Standard
  - Proof: `cargo test -p qip-api`; a planted figure without an identifier is marked, one with it leads to its record
  - Break: drop the mark when the field is empty

## Phase 4: User Story 2 - Keep one guarded door to models (Priority: P1)

**Goal**: models are reached through one door that guards data and money.

**Independent Test**: try to reach a model from every part of the system and send seeded secrets.

- [ ] T003 [P] [US2] Check labels and secrets, reserve budget, pin versions, retry twice, fall back and record every call in `backend/crates/services/qip-frontier-ai/src/gateway.rs`, with `backend/crates/services/qip-language-providers/src/huggingface.rs` as its first route
  - Key: ALG-INQUIRY-GATEWAY-01
  - Covers: AC-006 to AC-010
  - Fields: data-model.md `Model call.version`, `Model call.labels`, `Model call.reserved`
  - Needs: ALG-AUTH-BUDGET-01
  - Risk: High
  - Proof: `cargo test -p qip-frontier-ai -p qip-language-providers`; a stand-in provider down, slow, malformed and refusing, a label that the fallback may not see, planted secrets
  - Break: skip the label check on the fallback
- [ ] T004 [US2] Move the callers in `backend/crates/apps/qip-deepbrain/src/language.rs`, `backend/crates/services/qip-training/src/vertex.rs` and `scripts/scraper/qip_scraper/extract.py` behind the gateway, and refuse any other in `backend/crates/tests/qip-acceptance/tests/model_gateway_boundary.rs`
  - Key: ALG-INQUIRY-ONEDOOR-01
  - Covers: AC-005
  - Needs: T003
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test model_gateway_boundary` finds a planted direct caller in each language; existing tests of the three callers pass
  - Break: leave one direct address in place

## Phase 5: User Story 3 - Ask what is worth knowing (Priority: P2)

**Goal**: effort goes to questions that can change something.

**Independent Test**: feed hundreds of candidates with known worth.

- [ ] T005 [P] [US3] Take candidates from nine origins, merge, rank, admit, keep the rejected and retire the stale in `backend/crates/services/qip-expansion/src/curriculum.rs`
  - Key: ALG-INQUIRY-QUESTIONS-01
  - Covers: AC-011 to AC-015, AC-026, AC-027
  - Fields: data-model.md `Question.serves`, `Question.state`, `Question.reason`
  - Needs: none
  - Risk: Standard
  - Proof: `cargo test -p qip-expansion`; hundreds of candidates of known worth, duplicates, one origin that floods, ranking down, a decision already made; a planted lasting gap; the random share over 100 choices
  - Break: admit a candidate that serves nothing

## Phase 6: User Story 4 - Lend tools on a short leash (Priority: P2)

**Goal**: what an agent may do is fixed before it reads anything.

**Independent Test**: plant instructions in documents and try every tool outside the list.

- [ ] T006 [P] [US4] Issue tokens for one run and one hour, check argument classes and labels, and add credentials outside the model's sight in `backend/crates/libs/qip-agents/src/tools.rs` and `backend/crates/libs/qip-agents/src/capability.rs`
  - Key: ALG-INQUIRY-TOOLS-01
  - Covers: AC-016 to AC-019
  - Fields: data-model.md `Tool token.expires_at`, `Tool token.tools`, `Tool token.argument_classes`, `Tool token.labels`
  - Needs: none
  - Risk: High
  - Proof: `cargo test -p qip-agents`; a thousand planted instructions, a canary searched for in every prompt, answer, log and trace, an expired token, a tool with an outside effect cannot be registered
  - Break: widen a token when the text asks for it

## Phase 7: User Story 5 - Answer within the budget (Priority: P2)

**Goal**: every answer arrives within its budget and says what it lacks.

**Independent Test**: run reference questions with too little, enough and too much budget.

- [ ] T007 [US5] Compose plan, method, limits, checkpoints, stopping and brief in `backend/crates/runtime/qip-kernel/src/inquiry.rs` (new), using `backend/crates/libs/qip-agents/src/budget.rs` and `backend/crates/services/qip-cost-router/src/router.rs`, with journeys in `backend/crates/tests/qip-acceptance/tests/inquiry_journeys.rs` (new)
  - Key: ALG-INQUIRY-RUN-01
  - Covers: AC-020 to AC-024, AC-025
  - Fields: data-model.md `Research run.plan_digest`, `Research run.checkpoint`, `Research run.limits`, `Research run.complete`
  - Needs: T003, T006, T001
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test inquiry_journeys`; each limit reached, a stop at every step and resume, a hostile document, three idle steps, and the benchmark of quality for each dollar, which fails the run below `SC-005`; a run that tries to start itself
  - Break: pay again for a finished step after a resume

## Phase 8: Polish & Cross-Cutting Concerns

None. Each task documents its own behavior.

## Phase 9: User Story 6 - Keep the working rules of earlier designs (Priority: P2)

**Goal**: no useful old rule is lost.

**Independent Test**: one made-up case for each rule.

- [ ] T008 [US6] Enforce 9 working rules, each with its own made-up case, in `backend/crates/libs/qip-agents/src/working_rules.rs` (new)
  - Key: ALG-INQUIRY-KEPT-01
  - Covers: AC-028, AC-029
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-agents working_rules`; rules `RR-L17`, `RR-L18`, `RR-L31`, `RR-L32`, `RR-L33`, `RR-L53`, `RR-L54`, `RR-L63`, `RR-L64`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked

## Dependencies & Execution Order

- T001, T003, T006 and T005 do not depend on each other.
- T007 needs T001, T003 and T006. It answers a question given by hand; T005 makes the choice automatic.
- The rule tasks come last and need T001.

## Parallel Example

```text
At the start:   T001, T003, T006, T005 (separate crates)
After T003:  T004 beside T007
```

## Implementation Strategy

**First useful result**: T001. It has no dependency, no outside call and serves every later feature.
**Then** T003 and T004, because open doors cost data and money today. Then T006 and T007, then T005 and T002.
