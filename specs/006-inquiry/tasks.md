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

## Phase 10: User Story 7 - Close what a full reading found missing (Priority: P2)

**Goal**: parts of the blueprint that no story above covers.

**Independent Test**: the made-up case named in each condition.

- [ ] T009 [US7] Choose the way of reasoning by the kind of problem, cheapest sure way first, and learn from the choice, in `backend/crates/libs/qip-agents/src/method_choice.rs` (new)
  - Key: ALG-INQUIRY-METHOD-01
  - Covers: AC-030 to AC-032
  - Needs: ALG-INQUIRY-RUN-01
  - Risk: Standard
  - Proof: `cargo test -p qip-agents method_choice`; each condition with its made-up case, once kept and once broken
  - Break: ask a model for a sum
- [ ] T010 [US7] Measure what an accepted answer costs for each task, and change routes by that, in `backend/crates/libs/qip-agents/src/cost_of_answer.rs` (new)
  - Key: ALG-INQUIRY-ANSWERS-01
  - Covers: AC-033 to AC-036
  - Needs: ALG-INQUIRY-GATEWAY-01
  - Risk: Standard
  - Proof: `cargo test -p qip-agents cost_of_answer`; each condition with its made-up case, once kept and once broken
  - Break: compare the price for each token only
- [ ] T011 [US7] Prove every finance and statistics function on hard reference cases and withhold unstable results, in `backend/crates/libs/qip-agents/src/hard_cases.rs` (new)
  - Key: ALG-INQUIRY-HARD-01
  - Covers: AC-037 to AC-040
  - Needs: ALG-INQUIRY-CALC-01
  - Risk: High
  - Proof: `cargo test -p qip-agents hard_cases`; each condition with its made-up case, once kept and once broken
  - Break: return one rate when there are two
- [ ] T012 [US7] Compute what a piece of information is worth before it is bought or researched, in `backend/crates/libs/qip-agents/src/value_of_information.rs` (new)
  - Key: ALG-INQUIRY-INFOVALUE-01
  - Covers: AC-041 to AC-043
  - Needs: ALG-INQUIRY-CALC-01
  - Risk: Standard
  - Proof: `cargo test -p qip-agents value_of_information`; each condition with its made-up case, once kept and once broken
  - Break: give a value to news that changes nothing

## Phase 11: User Story 8 - Bring its brains to life (Priority: P2)

**Goal**: each brain answers from its own inputs, keeps its own memory, is judged from outside and fails as written.

**Independent Test**: made-up inputs, a planted case and a switched-off brain.

- [ ] T013 [US8] Build the Mathematical brain, whose purpose is written as "Formulate problems, prove, bound and check", with the inputs "Problem statements", the outputs "Formulations, proofs, bounds, second implementations" and a memory of its own: "Library of formulations", in `backend/crates/services/qip-mesh/src/brains/mathematical.rs` (new)
  - Key: ALG-INQUIRY-BRAIN-33
  - Covers: AC-044 to AC-047
  - Needs: ALG-REGION-BRAINS-01, ALG-INQUIRY-CALC-01
  - Risk: Standard
  - Proof: `cargo test -p qip-mesh brains::mathematical`; the planted case, an input removed, the brain switched off, a case from its memory found again; measure: errors found in others' work; fastest path `EP-4`; first methods to try: Proof assistants, solvers, symbolic algebra
  - Break: return the closest number as the solution

## Phase 12: User Story 9 - Prove this feature against the blueprint's own lists (Priority: P2)

**Goal**: failures are survived, forms and records keep their rules, and worked examples come out the same.

**Independent Test**: each entry of the lists once, with made-up data.

- [ ] T014 [US9] Plant the failures `FM-051` to `FM-059` (AI, agents and models) one at a time and check signal, first response, warning and recovery, in `backend/crates/tests/qip-acceptance/tests/drills_inquiry_01.rs` (new)
  - Key: ALG-INQUIRY-DRILL-01
  - Covers: AC-048, AC-049
  - Needs: ALG-INQUIRY-RUN-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test drills_inquiry_01`; each entry of §47.6 once, on a test copy with made-up data; a silent failure
  - Break: let one failure pass without its signal and still report the drill as good
- [ ] T015 [US9] Plant the failures `FM-060` to `FM-068` (AI, agents and models) one at a time and check signal, first response, warning and recovery, in `backend/crates/tests/qip-acceptance/tests/drills_inquiry_02.rs` (new)
  - Key: ALG-INQUIRY-DRILL-02
  - Covers: AC-049, AC-050
  - Needs: ALG-INQUIRY-RUN-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test drills_inquiry_02`; each entry of §47.6 once, on a test copy with made-up data; a silent failure
  - Break: let one failure pass without its signal and still report the drill as good
- [ ] T016 [US9] Test the interfaces `IF-15`, `IF-16`, `IF-17`, `IF-18`, `IF-25` and the record kinds `DE-12`, `DE-13`, `DE-14`, `DE-15`, `DE-25`, `DE-47` against Appendices B and C, in `backend/crates/tests/qip-acceptance/tests/forms_inquiry.rs` (new)
  - Key: ALG-INQUIRY-FORMS-01
  - Covers: AC-051, AC-052
  - Needs: T002, T004, T005, T007
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test forms_inquiry`; each message right, wrong, old and twice; each record kind written, changed and ended
  - Break: let a changed record overwrite the one before it
- [ ] T017 [US9] Run the figures of `WE-01` through the finished parts, in `backend/crates/tests/qip-acceptance/tests/examples_inquiry.rs` (new)
  - Key: ALG-INQUIRY-EXAMPLES-01
  - Covers: AC-053
  - Needs: ALG-INQUIRY-QUESTIONS-01
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test examples_inquiry`; every figure, every refusal and every waiting time of the example, on made-up data
  - Break: round a difference away

## Dependencies & Execution Order

- T001, T003, T006 and T005 do not depend on each other.
- T007 needs T001, T003 and T006. It answers a question given by hand; T005 makes the choice automatic.
- The rule tasks come last and need T001.
- The stories added by the full reading of the blueprint come after the tasks they name in *Needs*.

## Parallel Example

```text
At the start:   T001, T003, T006, T005 (separate crates)
After T003:  T004 beside T007
```

## Implementation Strategy

**First useful result**: T001. It has no dependency, no outside call and serves every later feature.
**Then** T003 and T004, because open doors cost data and money today. Then T006 and T007, then T005 and T002.
