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

## Phase 10: User Story 7 - Close what a full reading found missing (Priority: P2)

**Goal**: parts of the blueprint that no story above covers.

**Independent Test**: the made-up case named in each condition.

- [ ] T012 [US7] Ask each rented model daily questions with known answers, and freeze or move its route when it changes, in `backend/crates/services/qip-evolution/src/daily_questions.rs` (new)
  - Key: ALG-EVOLVE-DAILYQ-01
  - Covers: AC-040 to AC-042
  - Needs: ALG-EVOLVE-MODELS-01
  - Risk: High
  - Proof: `cargo test -p qip-evolution daily_questions`; each condition with its made-up case, once kept and once broken
  - Break: ask questions whose answers the model was given
- [ ] T013 [US7] Judge each new model by eleven fixed criteria in fixed trial steps, in `backend/crates/services/qip-evolution/src/new_model_trial.rs` (new)
  - Key: ALG-EVOLVE-ELEVEN-01
  - Covers: AC-043 to AC-045
  - Needs: ALG-EVOLVE-MODELS-01
  - Risk: Standard
  - Proof: `cargo test -p qip-evolution new_model_trial`; each condition with its made-up case, once kept and once broken
  - Break: pay for the last step after an early failure
- [ ] T014 [US7] Check the quality of training data and inspect high scores for cheating, in `backend/crates/services/qip-evolution/src/training_data.rs` (new)
  - Key: ALG-EVOLVE-LABELS-01
  - Covers: AC-046 to AC-049
  - Needs: ALG-EVOLVE-TRAIN-01
  - Risk: High
  - Proof: `cargo test -p qip-evolution training_data`; each condition with its made-up case, once kept and once broken
  - Break: accept one reviewer's labels
- [ ] T015 [US7] Make a training run stop safely and prove that it can be repeated, in `backend/crates/services/qip-evolution/src/training_repeat.rs` (new)
  - Key: ALG-EVOLVE-REPEAT-01
  - Covers: AC-050 to AC-052
  - Needs: ALG-EVOLVE-TRAIN-01
  - Risk: Standard
  - Proof: `cargo test -p qip-evolution training_repeat`; each condition with its made-up case, once kept and once broken
  - Break: go on after a second jump
- [ ] T016 [US7] Calculate whether to rent, adapt or build a model, and refuse a slow payback, in `backend/crates/services/qip-evolution/src/rent_or_build.rs` (new)
  - Key: ALG-EVOLVE-RENT-01
  - Covers: AC-053 to AC-055
  - Needs: ALG-EVOLVE-TRAIN-01
  - Risk: Standard
  - Proof: `cargo test -p qip-evolution rent_or_build`; each condition with its made-up case, once kept and once broken
  - Break: leave upkeep out of the sum
- [ ] T017 [US7] Watch for changes in data, meaning and models, and never forget how to do old tasks, in `backend/crates/services/qip-evolution/src/three_drifts.rs` (new)
  - Key: ALG-EVOLVE-DRIFT-01
  - Covers: AC-056 to AC-058
  - Needs: ALG-EVOLVE-RETURN-01
  - Risk: High
  - Proof: `cargo test -p qip-evolution three_drifts`; each condition with its made-up case, once kept and once broken
  - Break: test new tasks only
- [ ] T018 [US7] Hold a candidate in shadow and canary long enough before it serves everybody, in `backend/crates/services/qip-evolution/src/shadow_time.rs` (new)
  - Key: ALG-EVOLVE-SOAK-01
  - Covers: AC-059 to AC-061
  - Needs: ALG-EVOLVE-PROMOTE-01
  - Risk: Standard
  - Proof: `cargo test -p qip-evolution shadow_time`; each condition with its made-up case, once kept and once broken
  - Break: let either the days or the items be enough
- [ ] T019 [US7] Measure the improvement function by four numbers it cannot change, and cut its budget after two bad quarters, in `backend/crates/services/qip-evolution/src/improver_numbers.rs` (new)
  - Key: ALG-EVOLVE-IMPROVER-01
  - Covers: AC-062 to AC-065
  - Needs: ALG-ASSURE-JUDGE-01, ALG-EVOLVE-ITEMS-01
  - Risk: High
  - Proof: `cargo test -p qip-evolution improver_numbers`; each condition with its made-up case, once kept and once broken
  - Break: let the improver write its own numbers
- [ ] T020 [US7] Detect a measure that has become a target with a hidden check measure, in `backend/crates/services/qip-evolution/src/hidden_measure.rs` (new)
  - Key: ALG-EVOLVE-HIDDEN-01
  - Covers: AC-066 to AC-068
  - Needs: ALG-ASSURE-VAULT-01
  - Risk: High
  - Proof: `cargo test -p qip-evolution hidden_measure`; each condition with its made-up case, once kept and once broken
  - Break: tell the improver which measure is hidden
- [ ] T021 [US7] Hold change rate and complexity to budgets and propose deletions every quarter, in `backend/crates/services/qip-evolution/src/complexity_budget.rs` (new)
  - Key: ALG-EVOLVE-SIMPLER-01
  - Covers: AC-069 to AC-071
  - Needs: ALG-EVOLVE-RULES-01
  - Risk: Standard
  - Proof: `cargo test -p qip-evolution complexity_budget`; each condition with its made-up case, once kept and once broken
  - Break: count a repair as a change and a new store as none
- [ ] T022 [US7] Follow every defect from detection to lesson with severity, time box and two repair options, in `backend/crates/services/qip-evolution/src/defect_path.rs` (new)
  - Key: ALG-EVOLVE-DEFECTS-01
  - Covers: AC-072 to AC-075
  - Needs: ALG-EVOLVE-GATES-01
  - Risk: High
  - Proof: `cargo test -p qip-evolution defect_path`; each condition with its made-up case, once kept and once broken
  - Break: close a defect without naming why no test caught it
- [ ] T023 [US7] Test every stored-form change with the old and the new version in both directions, in `backend/crates/tests/qip-acceptance/tests/form_changes.rs` (new)
  - Key: ALG-EVOLVE-TWOWAYS-01
  - Covers: AC-076 to AC-079
  - Needs: ALG-EVOLVE-GATES-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test form_changes`; each condition with its made-up case, once kept and once broken
  - Break: test the new program only
- [ ] T024 [US7] Block a build on a slower path or a weak test suite, in `backend/crates/tests/qip-acceptance/tests/speed_gate.rs` (new)
  - Key: ALG-EVOLVE-SLOWER-01
  - Covers: AC-080 to AC-082
  - Needs: ALG-EVOLVE-GATES-01
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test speed_gate`; each condition with its made-up case, once kept and once broken
  - Break: compare averages and not the slowest 1%
- [ ] T025 [US7] Review each change with the lenses of the disciplines it touches, in `backend/crates/services/qip-evolution/src/review_lenses.rs` (new)
  - Key: ALG-EVOLVE-LENSES-01
  - Covers: AC-083 to AC-085
  - Needs: ALG-EVOLVE-GATES-01
  - Risk: Standard
  - Proof: `cargo test -p qip-evolution review_lenses`; each condition with its made-up case, once kept and once broken
  - Break: send all sixteen lists and accept none answered
- [ ] T026 [US7] Report eight engineering measures and the monthly top-five lists from records, in `backend/crates/services/qip-evolution/src/eight_measures.rs` (new)
  - Key: ALG-EVOLVE-MEASURES-01
  - Covers: AC-086 to AC-088
  - Needs: ALG-EVOLVE-ITEMS-01
  - Risk: Standard
  - Proof: `cargo test -p qip-evolution eight_measures`; each condition with its made-up case, once kept and once broken
  - Break: let a figure be typed by hand
- [ ] T027 [US7] Provide the eighteen engineering commands that quote their sources, in `backend/crates/services/qip-evolution/src/read_only_commands.rs` (new)
  - Key: ALG-EVOLVE-COMMANDS-01
  - Covers: AC-089 to AC-092
  - Needs: ALG-COMMAND-ASK-01
  - Risk: Standard
  - Proof: `cargo test -p qip-evolution read_only_commands`; each condition with its made-up case, once kept and once broken
  - Break: give a figure without its record
- [ ] T028 [US7] Test the guardrails of coding sessions with planted attempts, in `backend/crates/tests/qip-acceptance/tests/session_guardrails.rs` (new)
  - Key: ALG-EVOLVE-SESSIONS-01
  - Covers: AC-093 to AC-096
  - Needs: ALG-EVOLVE-GATES-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test session_guardrails`; each condition with its made-up case, once kept and once broken
  - Break: test the guardrails once and never after an update
- [ ] T029 [US7] Find unsafe code before merge and never skip the safety tests, in `backend/crates/tests/qip-acceptance/tests/unsafe_code.rs` (new)
  - Key: ALG-EVOLVE-UNSAFE-01
  - Covers: AC-097 to AC-099
  - Needs: ALG-EVOLVE-GATES-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test unsafe_code`; each condition with its made-up case, once kept and once broken
  - Break: let the faster run skip the halt tests
- [ ] T030 [US7] Watch the reconsider-when condition of every component and open a decision when it is met, in `backend/crates/services/qip-evolution/src/reconsider_when.rs` (new)
  - Key: ALG-EVOLVE-RECONSIDER-01
  - Covers: AC-100 to AC-102
  - Needs: ALG-EVOLVE-RULES-01
  - Risk: Standard
  - Proof: `cargo test -p qip-evolution reconsider_when`; each condition with its made-up case, once kept and once broken
  - Break: show an unmeasured condition as not met
- [ ] T031 [US7] Keep designed, built, switched on and proven apart for each capability, with its maturity label, in `backend/crates/services/qip-evolution/src/four_states.rs` (new)
  - Key: ALG-EVOLVE-STATES-01
  - Covers: AC-103 to AC-105
  - Needs: ALG-EVOLVE-CAPS-01
  - Risk: Standard
  - Proof: `cargo test -p qip-evolution four_states`; each condition with its made-up case, once kept and once broken
  - Break: take designed as built
- [ ] T032 [US7] Learn across owned companies without moving data, with consent and leakage tests, in `backend/crates/services/qip-evolution/src/shared_training.rs` (new)
  - Key: ALG-EVOLVE-TOGETHER-01
  - Covers: AC-106 to AC-108
  - Needs: ALG-EVOLVE-TRAIN-01, ALG-OPERATE-WALL-01
  - Risk: High
  - Proof: `cargo test -p qip-evolution shared_training`; each condition with its made-up case, once kept and once broken
  - Break: send one record with the update
- [ ] T033 [US7] Predict the gain of training from small samples before paying for the whole run, in `backend/crates/services/qip-evolution/src/training_gain.rs` (new)
  - Key: ALG-EVOLVE-PREDICT-01
  - Covers: AC-109 to AC-111
  - Needs: ALG-EVOLVE-TRAIN-01
  - Risk: Standard
  - Proof: `cargo test -p qip-evolution training_gain`; each condition with its made-up case, once kept and once broken
  - Break: never score the prediction
- [ ] T034 [US7] Keep slow and uncertain services out of the way of exact ones, and prove it by delay, in `backend/crates/tests/qip-acceptance/tests/slow_services.rs` (new)
  - Key: ALG-EVOLVE-EXACT-01
  - Covers: AC-112 to AC-115
  - Needs: ALG-EVOLVE-RULES-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test slow_services`; each condition with its made-up case, once kept and once broken
  - Break: wait for a model before a permit
- [ ] T035 [US7] Keep the list of 45 unknowns alive until each has an answer, in `backend/crates/services/qip-evolution/src/open_unknowns.rs` (new)
  - Key: ALG-EVOLVE-UNKNOWNS-01
  - Covers: AC-116 to AC-118
  - Needs: ALG-EVOLVE-ITEMS-01
  - Risk: Standard
  - Proof: `cargo test -p qip-evolution open_unknowns`; an answered, an overdue and a new unknown
  - Break: close an unknown without evidence
- [ ] T036 [US7] Link each kind of intelligence in the catalog to what really provides it, in `backend/crates/services/qip-evolution/src/intelligence_kinds.rs` (new)
  - Key: ALG-EVOLVE-KINDS-01
  - Covers: AC-119 to AC-121
  - Needs: ALG-EVOLVE-CAPS-01
  - Risk: Standard
  - Proof: `cargo test -p qip-evolution intelligence_kinds`; a kind without a provider, a provider that was switched off
  - Break: show a planned kind as working

## Phase 11: User Story 8 - Bring its brains to life (Priority: P2)

**Goal**: each brain answers from its own inputs, keeps its own memory, is judged from outside and fails as written.

**Independent Test**: made-up inputs, a planted case and a switched-off brain.

- [ ] T037 [US8] Build the Artificial Intelligence brain, whose purpose is written as "Choose, train, compress and retire models", with the inputs "Evaluations, data sets, prices of models", the outputs "Routes, training plans, packs" and a memory of its own: "Model and data lineage", in `backend/crates/services/qip-mesh/src/brains/artificial_intelligence.rs` (new)
  - Key: ALG-EVOLVE-BRAIN-34
  - Covers: AC-122 to AC-125
  - Needs: ALG-REGION-BRAINS-01, ALG-EVOLVE-MODELS-01
  - Risk: Standard
  - Proof: `cargo test -p qip-mesh brains::artificial_intelligence`; the planted case, an input removed, the brain switched off, a case from its memory found again; measure: sealed gain per dollar; fastest path `EP-6`; first methods to try: All families of Section 56.3
  - Break: move every task to the cheaper one
- [ ] T038 [US8] Build the Evolution and Improvement brain, whose purpose is written as "Improve software, processes and the improvement process", with the inputs "Gaps, incidents, ideas", the outputs "Requirements, candidates, measured gains" and a memory of its own: "Change history", in `backend/crates/services/qip-mesh/src/brains/evolution_and_improvement.rs` (new)
  - Key: ALG-EVOLVE-BRAIN-39
  - Covers: AC-125 to AC-128
  - Needs: ALG-REGION-BRAINS-01, ALG-EVOLVE-ITEMS-01
  - Risk: Standard
  - Proof: `cargo test -p qip-mesh brains::evolution_and_improvement`; the planted case, an input removed, the brain switched off, a case from its memory found again; measure: net benefit per change; fastest path `EP-6`; first methods to try: Search over designs, program repair
  - Break: report only the faster part

## Phase 12: User Story 9 - Prove this feature against the blueprint's own lists (Priority: P2)

**Goal**: failures are survived, forms and records keep their rules, and worked examples come out the same.

**Independent Test**: each entry of the lists once, with made-up data.

- [ ] T039 [US9] Plant the failures `FM-102` to `FM-113` (application and engineering) one at a time and check signal, first response, warning and recovery, in `backend/crates/tests/qip-acceptance/tests/drills_evolve_01.rs` (new)
  - Key: ALG-EVOLVE-DRILL-01
  - Covers: AC-129, AC-130
  - Needs: ALG-EVOLVE-RETURN-01
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test drills_evolve_01`; each entry of §47.10 once, on a test copy with made-up data; a silent failure
  - Break: let one failure pass without its signal and still report the drill as good
- [ ] T040 [US9] Test the interfaces `IF-48`, `IF-49`, `IF-50`, `IF-51`, `IF-52`, `IF-53` and the record kinds `DE-56`, `DE-57`, `DE-58`, `DE-59`, `DE-60`, `DE-61`, `DE-62`, `DE-63` against Appendices B and C, in `backend/crates/tests/qip-acceptance/tests/forms_evolve.rs` (new)
  - Key: ALG-EVOLVE-FORMS-01
  - Covers: AC-131, AC-132
  - Needs: T002, T003, T004, T005, T006, T007, T008, T010
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test forms_evolve`; each message right, wrong, old and twice; each record kind written, changed and ended
  - Break: let a changed record overwrite the one before it
- [ ] T041 [US9] Run the figures of `WE-05`, `WE-06`, `WE-07`, `WE-26`, `WE-27`, `WE-28` through the finished parts, in `backend/crates/tests/qip-acceptance/tests/examples_evolve.rs` (new)
  - Key: ALG-EVOLVE-EXAMPLES-01
  - Covers: AC-133
  - Needs: ALG-EVOLVE-RETURN-01
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test examples_evolve`; every figure, every refusal and every waiting time of the example, on made-up data
  - Break: round a difference away

## Dependencies & Execution Order

- T001 comes first. T002, T003, T004, T005, T008 and T009 hand over to it.
- T006 and T007 need nothing from this feature and can start at once.
- The rule tasks come last and need T001.
- The stories added by the full reading of the blueprint come after the tasks they name in *Needs*.

## Parallel Example

```text
At the start:    T006 beside T007 beside T001
After T001:   T004 beside T005 beside T009
```

## Implementation Strategy

**First useful result**: T006 and T007. They make every later change in all features safer.
**Then** T001, T002 and T003, before anything is allowed to promote.
**Last** T004, T005, T008, T009 and T010.
