# Tasks: Competing Models and Collective Judgment

**Input**: Design documents from `specs/019-competing-models/`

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

## Phase 3: User Story 1 - Answer without looking (Priority: P1) 🎯 MVP

**Goal**: agreement means independent agreement.

**Independent Test**: give one brain early sight of another and see it found.

- [ ] T001 [US1] Seal answers by digest, reveal together, allow one revision and refuse late ones in `backend/crates/services/qip-learning-engine/src/tournament.rs`
  - Key: ALG-TOURNEY-SEAL-01
  - Covers: AC-001 to AC-004
  - Fields: data-model.md `Round.settlement_rule`, `Answer.digest`, `Answer.sealed_at`, `Answer.revision`
  - Needs: none
  - Risk: Standard
  - Proof: `cargo test -p qip-learning-engine`; no rule, a late answer, a planted early reader; existing tournament tests pass unchanged
  - Break: reveal each answer when it arrives

## Phase 4: User Story 2 - Score what happened (Priority: P1)

**Goal**: confidence is earned.

**Independent Test**: settle 200 past questions.

- [ ] T002 [US2] Score all sealed answers by one rule and again after a correction, in `backend/crates/services/qip-learning-engine/src/evaluation.rs`
  - Key: ALG-TOURNEY-SCORE-01
  - Covers: AC-005, AC-006, AC-007, AC-017
  - Fields: data-model.md `Score.outcome`, `Score.replaces`
  - Needs: T001, ALG-BELIEF-FORECAST-01
  - Risk: Standard
  - Proof: `cargo test -p qip-learning-engine`; 200 settled questions, an open horizon, a corrected outcome; four world models with different errors
  - Break: count an open question as wrong

## Phase 5: User Story 3 - Pay for what is added (Priority: P1)

**Goal**: weight follows contribution.

**Independent Test**: add four copies of the best model.

- [ ] T003 [US3] Weigh by marginal contribution and likeness of errors, and propose retirements, in `backend/crates/services/qip-learning-engine/src/forecast_market.rs`
  - Key: ALG-TOURNEY-WEIGHT-01
  - Covers: AC-008 to AC-011, AC-018
  - Fields: data-model.md `Weight.share`, `Weight.effective_opinions`, `Weight.basis`
  - Needs: T002
  - Risk: Standard
  - Proof: `cargo test -p qip-learning-engine`; five copies, a weak corrector, a newcomer; a market price with and without support for a difference
  - Break: give each copy a full weight

## Phase 6: User Story 4 - Keep disagreement visible (Priority: P2)

**Goal**: the minority is heard.

**Independent Test**: run a question where a minority is right.

- [ ] T004 [US4] Send spread and strongest objection with each answer and open a question when evidence could settle a dispute, in `backend/crates/services/qip-world-model/src/federation.rs`
  - Key: ALG-TOURNEY-SPREAD-01
  - Covers: AC-012, AC-013, AC-014, AC-019, AC-020
  - Needs: T003, ALG-INQUIRY-QUESTIONS-01
  - Risk: Standard
  - Proof: `cargo test -p qip-world-model`; a wide spread never enlarges a size, a minority that was right, an arithmetic error; a planted conflict between a daily and a monthly forecast; a sign that appears
  - Break: send only the mean

## Phase 7: User Story 5 - Prove the group is worth it (Priority: P2)

**Goal**: the group is used only when it is better.

**Independent Test**: compare over a sealed period.

- [ ] T005 [US5] Compare the group with its best member on a sealed period at full cost, with journeys in `backend/crates/tests/qip-acceptance/tests/tournament_journeys.rs` (new)
  - Key: ALG-TOURNEY-WORTH-01
  - Covers: AC-015, AC-016, AC-021
  - Needs: T004, ALG-ASSURE-VAULT-01
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test tournament_journeys`; a period where one member wins, a round that costs more than its decision; a specialist for one storm
  - Break: compare on questions used to set weights

## Phase 8: Polish & Cross-Cutting Concerns

None. Each task documents its own behavior.

## Phase 9: User Story 6 - Keep the working rules of earlier designs (Priority: P2)

**Goal**: no useful old rule is lost.

**Independent Test**: one made-up case for each rule.

- [ ] T006 [US6] Enforce 11 working rules, each with its own made-up case, in `backend/crates/services/qip-learning-engine/src/working_rules_1.rs` (new)
  - Key: ALG-TOURNEY-KEPT-01
  - Covers: AC-022
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-learning-engine working_rules_1`; rules `RR-L06`, `RR-L07`, `RR-L08`, `RR-L09`, `RR-L10`, `RR-L11`, `RR-L12`, `RR-L13`, `RR-L26`, `RR-L27`, `RR-L28`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked
- [ ] T007 [US6] Enforce 11 working rules, each with its own made-up case, in `backend/crates/services/qip-learning-engine/src/working_rules_2.rs` (new)
  - Key: ALG-TOURNEY-KEPT-02
  - Covers: AC-023, AC-024
  - Needs: T006
  - Risk: High
  - Proof: `cargo test -p qip-learning-engine working_rules_2`; rules `RR-L29`, `RR-L35`, `RR-L36`, `RR-L37`, `RR-L38`, `RR-W30`, `RR-L48`, `RR-L49`, `RR-L57`, `RR-L69`, `RR-L70`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked

## Phase 10: User Story 7 - Close what a full reading found missing (Priority: P2)

**Goal**: parts of the blueprint that no story above covers.

**Independent Test**: the made-up case named in each condition.

- [ ] T008 [US7] Move each rival through five states of trust, and keep working when the tournament is down, in `backend/crates/services/qip-learning-engine/src/rival_states.rs` (new)
  - Key: ALG-TOURNEY-RIVALS-01
  - Covers: AC-025 to AC-028
  - Needs: ALG-TOURNEY-WEIGHT-01
  - Risk: Standard
  - Proof: `cargo test -p qip-learning-engine rival_states`; each condition with its made-up case, once kept and once broken
  - Break: keep the weight of a suspended rival
- [ ] T009 [US7] Keep the full record of a group decision, and let one independent risk refusal stop it, in `backend/crates/services/qip-learning-engine/src/group_record.rs` (new)
  - Key: ALG-TOURNEY-GROUPRECORD-01
  - Covers: AC-029 to AC-032
  - Needs: ALG-TOURNEY-SPREAD-01, ALG-EXECUTE-CHECK-01
  - Risk: High
  - Proof: `cargo test -p qip-learning-engine group_record`; each condition with its made-up case, once kept and once broken
  - Break: let a unanimous group overrule the refusal

## Phase 11: User Story 8 - Bring its brains to life (Priority: P2)

**Goal**: each brain answers from its own inputs, keeps its own memory, is judged from outside and fails as written.

**Independent Test**: made-up inputs, a planted case and a switched-off brain.

- [ ] T010 [US8] Build the World Model brain, whose purpose is written as "Run and compare competing models of how economies and markets work", with the inputs "Flows, prices, accounts, policy", the outputs "Scenario distributions, causal paths, refutation tests" and a memory of its own: "Model lineage, refuted assumptions", in `backend/crates/services/qip-mesh/src/brains/world_model.rs` (new)
  - Key: ALG-TOURNEY-BRAIN-02
  - Covers: AC-033 to AC-036
  - Needs: ALG-REGION-BRAINS-01, ALG-TOURNEY-SEAL-01
  - Risk: Standard
  - Proof: `cargo test -p qip-mesh brains::world_model`; the planted case, an input removed, the brain switched off, a case from its memory found again; measure: scenario coverage, intervention forecasts; fastest path `EP-5`; first methods to try: Structural, statistical, agent-based and contrarian models
  - Break: drop the model that disagrees with the majority
- [ ] T011 [US8] Build the Economic brain, whose purpose is written as "Forecast growth, inflation, employment, rates and policy", with the inputs "Official statistics, surveys, trade data by release time", the outputs "Nowcasts, policy paths, surprise estimates" and a memory of its own: "Vintages of every figure", in `backend/crates/services/qip-mesh/src/brains/economic.rs` (new)
  - Key: ALG-TOURNEY-BRAIN-06
  - Covers: AC-036 to AC-039
  - Needs: ALG-REGION-BRAINS-01, ALG-TOURNEY-SEAL-01
  - Risk: Standard
  - Proof: `cargo test -p qip-mesh brains::economic`; the planted case, an input removed, the brain switched off, a case from its memory found again; measure: forecast error against consensus; fastest path `EP-4`; first methods to try: Dynamic factor models, Bayesian vector autoregression
  - Break: score the forecast against the last revision
- [ ] T012 [US8] Build the Forecasting brain, whose purpose is written as "Run the lattice of horizons and the tournament", with the inputs "Forecasts from all brains", the outputs "Combined distributions, conflicts between horizons" and a memory of its own: "Scores by brain, domain, horizon", in `backend/crates/services/qip-mesh/src/brains/forecasting.rs` (new)
  - Key: ALG-TOURNEY-BRAIN-21
  - Covers: AC-036, AC-040 to AC-042
  - Needs: ALG-REGION-BRAINS-01, ALG-TOURNEY-WEIGHT-01
  - Risk: Standard
  - Proof: `cargo test -p qip-mesh brains::forecasting`; the planted case, an input removed, the brain switched off, a case from its memory found again; measure: calibration, sharpness; fastest path `EP-4`; first methods to try: Reconciliation, stacking, conformal intervals
  - Break: return both without a remark

## Phase 12: User Story 9 - Prove this feature against the blueprint's own lists (Priority: P2)

**Goal**: failures are survived, forms and records keep their rules, and worked examples come out the same.

**Independent Test**: each entry of the lists once, with made-up data.

- [ ] T013 [US9] Test the interfaces `IF-73` and the record kinds `DE-84` against Appendices B and C, in `backend/crates/tests/qip-acceptance/tests/forms_tourney.rs` (new)
  - Key: ALG-TOURNEY-FORMS-01
  - Covers: AC-043, AC-044
  - Needs: T005
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test forms_tourney`; each message right, wrong, old and twice; each record kind written, changed and ended
  - Break: let a changed record overwrite the one before it
- [ ] T014 [US9] Run the figures of `WE-40` through the finished parts, in `backend/crates/tests/qip-acceptance/tests/examples_tourney.rs` (new)
  - Key: ALG-TOURNEY-EXAMPLES-01
  - Covers: AC-045
  - Needs: ALG-TOURNEY-WORTH-01
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test examples_tourney`; every figure, every refusal and every waiting time of the example, on made-up data
  - Break: round a difference away

## Dependencies & Execution Order

- T001, T002, T003, T004 and T005 follow each other: each uses the records of the one before.
- The rule tasks come last and need T001.
- The stories added by the full reading of the blueprint come after the tasks they name in *Needs*.

## Parallel Example

```text
None inside this feature. T001 may run beside any other feature.
```

## Implementation Strategy

**First useful result**: T001 and T002 on questions already asked today.
**Then** T003, T004 and T005.
