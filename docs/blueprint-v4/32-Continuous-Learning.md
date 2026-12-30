# 32 — Continuous Learning

The loop from an outcome to a changed behaviour, and the evidence that the
change helped. Self-knowledge and calibration are in [08](08-Metacognition.md),
experiments in [33](33-Scientific-Discovery.md), promotion and retirement of
models in [82](82-Model-Evolution.md), authority in [86](86-Autonomy-Authorization.md).

## 1. Verdict

- **Honest finding: the platform measures a great deal and changes almost
  nothing from what it measures, and the suite named as its proof proves that
  files exist.** The calibration adjustment is computed, journaled and never
  applied ([08](08-Metacognition.md)). `qip_prediction::scoring` has no caller
  but a placeholder test. No other crate names the online estimators in
  `qip-numerics`. The tests in `arch_041_learning_system.rs` pass whenever a
  file is non-empty. **IMPROVE, P1: close one loop end to end before a second.**
- **KEEP, P0, what is structurally right:** a thesis cannot be scored before
  its horizon closes; right for the wrong reason is not a hit; a fast update
  cannot change a model's structure; the holdout is the last slice in time;
  demotion needs no authority and promotion needs two approvers.
- **ADD, P1: the proof.** Score before learning, a frozen comparison copy
  every quarter, replay of old cases, and evidence from outside the training
  environment. A change that cannot show all four is not deployed.
- **Learning changes four things in Version A:** memory, calibration, blend
  weights and routes. Not model weights: there is no training cluster, and
  accepted ADR 0706 keeps accelerator substrates declined until a measured
  need and a monthly ceiling exist. **DEFER, PX.**
- **Do not build** online weight updates on a decision path, a loop that
  edits its own evaluation rules, or a setter that lets a component raise its
  own weight, limit, budget or permission.

## 2. What exists today

TESTED means a test exists; none was run here. Nothing is verified in production.

| Thing | Path | State | Note |
|---|---|---|---|
| Thesis evaluation | `backend/crates/services/qip-learning-engine/src/evaluation.rs` | TESTED | Refuses to score before the horizon closes; right for the wrong reason is its own verdict |
| Exact attribution | `backend/crates/services/qip-learning-engine/src/attribution.rs` | TESTED | The residual must be zero |
| Feedback | `backend/crates/services/qip-learning-engine/src/feedback.rs` | TESTED | Calibration adjustment, and lesson candidates only across enough episodes and agents. Advisory: the adjustment is not applied |
| Self-model | `backend/crates/services/qip-learning-engine/src/self_model.rs` | TESTED | A bounded window per component, refused below a minimum sample |
| Update cadence | `backend/crates/services/qip-training/src/cadence.rs` | TESTED | Four rates; the fastest may replace weights inside an approved structure and nothing else |
| Holdout in time | `backend/crates/services/qip-training/src/local.rs` | TESTED | The last slice in time is held out, never a random subset |
| Drift report | `backend/crates/libs/qip-ai/src/evaluation.rs` | TESTED | Population stability index, flagged above 0.25 [V] |
| Demotion | `backend/crates/services/qip-lifecycle/src/demotion.rs` | TESTED | `DemotionMonitor` fires without a person |
| Outcome capture | `backend/crates/services/qip-twin/src/capture.rs` | TESTED | Orders, fills, rejections, missed opportunities and risk rulings, each with a trace id |
| Gap loop | `backend/crates/services/qip-expansion/src/` | TESTED | Gap, plan, curriculum, promotion |
| Online estimators | `backend/crates/libs/qip-numerics/src/online.rs` | TESTED | No file outside the crate names them [V] |
| Event scorer | `backend/crates/services/qip-prediction/src/scoring.rs` | TESTED | Its only outside caller is `event_prediction_scoring_is_ready_for_kernel_integration`, which names two functions and asserts nothing [V] |
| Learning suite | `backend/crates/tests/qip-acceptance/tests/arch_041_learning_system.rs` | TESTED | Four tests; see below |

Read in the source [V]: `learning_compares_actual_vs_planned` asserts that a
file contains "outcome", or "Outcome", or is not empty; two siblings have the
same shape, so the suite cannot fail while the files exist. Searched and not
found [V]: a guard against forgetting (`grep -rnE 'catastrophic|frozen_copy|FrozenCopy|frozen copy'`
over the crates prints five unrelated lines) and scoring before training
(`grep -rliE 'prequential|test.then.train'` prints nothing). v14.0 section
51.6 states that the third of its three drift signals is not measured.

## 3. Design

```mermaid
flowchart LR
    subgraph NOTICE["Notice"]
        A1["OBSERVE"] --> A2["DISCOVER KNOWLEDGE GAPS"]
        A2 --> A3["COLLECT"]
        A3 --> A4["VALIDATE"]
    end
    subgraph TEST["Learn and test"]
        B1["LEARN"] --> B2["GENERATE HYPOTHESES"]
        B2 --> B3["EXPERIMENT"]
        B3 --> B4["SIMULATE"]
        B4 --> B5["EVALUATE"]
        B5 --> B6["INDEPENDENTLY VERIFY"]
    end
    subgraph CHANGE["Change"]
        C1["AUTHORIZE"] --> C2["DEPLOY"]
        C2 --> C3["MONITOR"]
        C3 --> C4["MEASURE"]
        C4 --> C5["ADAPT"]
    end
    A4 --> B1
    B6 --> C1
    C5 --> A1
    B5 -->|"does not beat the baseline"| N["Kept as a negative result"]
    C1 -->|"refused"| N
```

**What learning may change**; nothing else is in reach. The fifteen steps are tabled in section 5.

| What changes | Evidence required | Level | Reversal |
|---|---|---|---|
| Memory: a lesson | A hypothesis with evidence and an expiry; re-tested against later outcomes (`F55`) | L2 as a candidate, L3 as a lesson | Expires unless re-confirmed |
| Calibration | At least 50 resolved outcomes, the rule of [08](08-Metacognition.md) | L3 | Restore the earlier map |
| Blend weights | The score against the baseline; computed by rule, with no setter | L3 downward; upward only by the score | Recomputed each period |
| Routes | An evaluation run ([31](31-Model-Routing.md)) | L3 | Restore the earlier row |
| A rented model version | Evaluation set, shadow period ([82](82-Model-Evolution.md)) | L4 | The previous version is kept |
| Own model weights | Not in Version A | DEFER | — |
| Evaluation rules, replay set, thresholds | Not learnable | L5 | The owner |

**The proof.** Four conditions, all required.

| Condition | Rule | Source |
|---|---|---|
| Score before learning | Every outcome is scored against the component as it stood before that outcome was used to update it | v14.0 section 51.5 |
| Frozen comparison copy | Each quarter every learned component is frozen; the live one must not lose to it on the following quarter's outcomes | v14.0 section 51.9 |
| Replay of old cases | A fixed sample of old cases is re-scored after every change; a change that is worse on them joins the blend and does not replace | v14.0 section 51.7 |
| Outside the training environment | "Require evidence that improvements work outside the training environment." Later data, another regime or company, and a shadow period in which the output is recorded and not acted on | The brief, section 13 |

**Responding to change**, in the order of v14.0 section 51.6: widen the
uncertainty and shrink the bets at once, weight recent data more, refit,
switch to the component kept for this kind of period, retire. The first step
needs no approval, because it only makes the platform more cautious. Every
later step is a learning change with a record.

**Small samples are the normal case.** Acquisitions and owned companies will
produce a handful of outcomes in years, below the 10 outcomes
[08](08-Metacognition.md) requires before any estimate. There the platform
learns from process measures and reference classes, not from its own few cases.

| Version | What runs |
|---|---|
| A | The scorer wired into LEARN; calibration applied under its rule; lessons with an expiry; a quarterly frozen copy and a replay set. Records are journal entries until `OD-19` is decided. No training |
| B | Calibration per owned company; shadow comparison for every model version change |
| C | Own weights, only by the rule in [82](82-Model-Evolution.md) and the reopening terms of ADR 0706 |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.ai.learning-change-proposed.v1` | `svc.ai.evals` | change id, kind (memory, calibration, weight, route, version), component, hypothesis id, evidence refs | `svc.risk.challenge`, `svc.obs.audit` |
| `evt.ai.learning-change-closed.v1` | `svc.ai.evals` | change id, outcome (kept, reverted, refused), forward score against the frozen copy, replay score, authorizer | `svc.know.memory`, `svc.obs.audit`, `svc.acct.finops` |
| `evt.ai.drift-detected.v1` | `svc.ai.evals` | component, signal (error, input, relationship), measure, threshold, response taken | `svc.ai.gateway`, `svc.risk.enterprise`, `svc.obs.slo` |

| Path | Purpose | Level | Fields |
|---|---|---|---|
| `GET /v1/ai/learning/changes` | List learning changes with their state | L1 | kind, state, period; rows |
| `POST /v1/ai/learning/changes` | Propose a change with its evidence | L2 | kind, component, hypothesis id, evidence refs; change id |
| `GET /v1/ai/learning/drift` | Read drift signals by component | L1 | component, period; signals and responses |
| `GET /v1/ai/learning/frozen-copies` | Read frozen copies and forward comparisons | L1 | component, quarter; scores with intervals |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `ai.learning_change` | id, kind, component, hypothesis_id, experiment_id, evaluation_run_id, verification_id, authorization_id, state, proposed_at, closed_at, outcome | `svc.ai.evals` | internal |
| `ai.drift_signal` | id, component, signal, measure, threshold, detected_at, response | `svc.ai.evals` | internal |
| `ai.frozen_copy` | component, quarter, digest, frozen_at, forward_score, live_score, interval_low, interval_high | `svc.ai.evals` | internal |

Cited, not redeclared: forecasts ([11](11-World-Models.md)), calibration
([08](08-Metacognition.md)), experiments ([33](33-Scientific-Discovery.md)),
promotion ([82](82-Model-Evolution.md)). Lessons belong to `svc.know.memory`.

## 5. Brief coverage

| Step (brief section 13) | What happens | Owner | Level |
|---|---|---|---|
| OBSERVE | Outcomes, costs and errors are captured as events with both time stamps | `svc.obs.audit` | L1 |
| DISCOVER KNOWLEDGE GAPS | A surprise, a contradiction or an unexplained result becomes one gap with a class | `svc.res.lab` | L1 |
| COLLECT | Data the gap needs is requested under [22](22-Value-of-Information.md) | `svc.data.voi` | L2 |
| VALIDATE | Quality, licence and knowable instant are checked before anything learns from it | `svc.data.quality` | L2 |
| LEARN | Score first, then update calibration, memory and weights | `svc.ai.evals`, `svc.know.memory` | L2 |
| GENERATE HYPOTHESES | A proposed change is a hypothesis with a falsifier | `svc.res.lab` | L2 |
| EXPERIMENT | Registered before the run and charged as a trial | `svc.res.lab` | L2 |
| SIMULATE | Run on replayed or simulated paths, typed as simulated | `svc.sim.backtest`, `svc.sim.twin` | L2 |
| EVALUATE | Against the simple baseline and the frozen copy, on data not used to fit | `svc.ai.evals` | L2 |
| INDEPENDENTLY VERIFY | Another runner replicates; a challenger attacks it ([85](85-Independent-Challenge.md)) | `svc.risk.challenge` | L3 |
| AUTHORIZE | At the level the change needs; rules and budgets are the owner's | `svc.sec.authority` | L3 to L5 |
| DEPLOY | Shadow first, then a reversible switch with the earlier version kept | `svc.ai.evals` | L3 or L4 |
| MONITOR | Three drift signals and the forward score | `svc.ai.evals`, `svc.obs.slo` | L1 |
| MEASURE | Benefit against the frozen copy, net of cost | `svc.acct.finops` | L1 |
| ADAPT | Keep, revert or retire; write the lesson with an expiry | `svc.ai.evals`, `svc.know.memory` | L3 |

| Learn from (brief section 13) | Signal | Decision and state |
|---|---|---|
| Successful investments | Exact attribution; right for the stated reason or not | KEEP: exists for paper positions |
| Failed investments | The same, plus which falsifier fired | KEEP: exists for paper positions |
| Missed opportunities | Priced alternatives not taken, typed as simulated ([10](10-Counterfactual-Intelligence.md)) | KEEP: captured in `qip-twin` |
| Financial losses | The loss, its attribution, and the limit that did or did not fire | IMPROVE: paper only; learning never loosens a limit |
| Business acquisitions | Forecasts in the deal memo against what happened | ADD later: no outcome exists; reference classes first |
| Failed acquisition opportunities | Reason lost: price, financing, diligence, seller | ADD: a process measure, usable from the first deal |
| Portfolio company performance | Plan against actual, monthly | DEFER to Version B: needs an owned company |
| Software defects | Root cause and the test added | KEEP: the practice of the repository's rules; record per [97](97-Failure-Scenarios.md) |
| Operational failures | Incident, recovery and duration | ADD: the incident record of [97](97-Failure-Scenarios.md) |
| Scientific discoveries | Supported and replicated results | ADD: the experiment record of [33](33-Scientific-Discovery.md) |
| Market changes | Drift signals and the regime label | IMPROVE: two of three signals measured |
| Engineering improvements | Fitness measures before and after ([80](80-Architecture-Optimization.md)) | ADD: keep or revert on the measure |

| Capability (brief section 13) | Decision |
|---|---|
| Concept drift detection | IMPROVE: error and input drift exist; the relationship signal is `Q-179` |
| Catastrophic forgetting prevention | ADD: replay of old cases and the frozen copy; nothing exists [V] |
| Model degradation detection | IMPROVE: demotion exists for strategies; extend to every learned component through the forward score |

## 6. Controls and authorization

| Action | Level | Control |
|---|---|---|
| Score an outcome; read any learning record | L1 | None beyond the reader's class |
| Propose a change; write a lesson candidate | L2 | Evidence refs required; inside the trial and model budgets |
| Apply calibration; make a candidate a lesson; change a route | L3 | Reversible; verified by a runner other than the proposer |
| Deploy a changed component that a decision reads | L4 | Independent authorizer after the four conditions of section 3 |
| Change a threshold, the replay set, the frozen-copy rule or a scoring rule | L5 | A change to an independent evaluation control: the owner, every time |

- **Protected:** limits, budgets, permissions and spending authority. No
  learning change can name one as its target; the record has no such kind.
- **Financial control:** learning acts on paper positions and on advice. It
  places no order, and a simulated value never enters a real total (`BP4-D14`).
- **Data:** a lesson takes the class of its most restricted source.
- **Failure handling:** a wrong lesson (`F55`) expires unless re-confirmed. A
  leaked evaluation set (`F54`) voids the changes that used it. The forward
  score decides, not the simulated one (`F04`); a forward failure (`F02`) demotes.

## 7. Cost and value

- **Drivers:** scoring is deterministic and cheap; replay and evaluation cost
  batched model calls ([31](31-Model-Routing.md)); owner minutes are scarcest.
- **Unit of cost:** dollars and owner minutes per closed change, and the share
  of changes still kept one quarter later.
- **Value hypothesis [A]:** applying the calibration already computed moves
  interval coverage into [08](08-Metacognition.md)'s band; every part exists.
- **Stop condition:** a component that does not beat its frozen copy for two
  quarters reverts to the copy and stops learning. If fewer than a third of
  closed changes are kept after a quarter [A], no new kind of change is added.

## 8. Validation

| Test the design adds | A mutation that must fail it |
|---|---|
| `an_outcome_is_scored_against_the_component_as_it_stood_before_learning_from_it` | Updating before scoring |
| `a_change_that_scores_worse_on_the_replay_set_joins_the_blend_and_does_not_replace` | Replacing on the new data's score alone |
| `a_live_component_that_loses_to_its_frozen_copy_for_two_quarters_is_reverted` | Comparing the copy with itself |
| `a_calibration_adjustment_below_fifty_resolved_outcomes_is_not_applied` | Lowering the count check |
| `no_learning_change_can_name_a_limit_a_budget_or_a_permission_as_its_target` | Adding such a kind to the record |
| `the_learn_stage_fails_its_suite_when_the_scorer_is_disconnected` | Removing the call; today's suite would still pass |

The last row repairs section 2's finding; existing tests are strengthened, not deleted.

| Measure | Threshold | Why |
|---|---|---|
| Resolved forecasts that were scored | 100% | An unscored outcome teaches nothing |
| Forward score, live against frozen copy | Not worse beyond the interval; two quarters worse reverts | The proof |
| Replay score after a change | Not worse, or the change joins the blend | Forgetting |
| Interval coverage | The band set in [08](08-Metacognition.md) | Calibration that was applied |
| Lessons surviving re-test | Baseline first ([98](98-Performance-Metrics.md)) | `F55` |

## 9. Risks and open questions

| Risk | Consequence | Mitigation |
|---|---|---|
| Learning from too few outcomes | Noise stored as knowledge | The minimum counts of [08](08-Metacognition.md); reference classes for deals |
| The loop optimizes what is measured | Drift from the mission (`F88`) | Thresholds and rules are L5; measures are reviewed by the owner |
| A replay set that goes stale | Forgetting passes unnoticed | The set is versioned; changing it is L5 (`Q-180`) |
| Vacuous tests read as proof | A broken loop reported as working | The repair test above; evidence is the forward score |
| The third drift signal stays unmeasured | A changed relationship is seen only as rising error | `Q-179`; the cautious first response needs no detection |

| Id | Question | Who answers | Blocks |
|---|---|---|---|
| Q-178 | Which loop is closed first: forecast calibration, route selection or lesson memory? The recommendation is calibration | The owner, on the engineer's recommendation | The first learning change; Phase 14 |
| Q-179 | How is a change in the link between inputs and outcomes measured on samples this small? | An experiment in [33](33-Scientific-Discovery.md) | The third drift signal; Phase 14 |
| Q-180 | What is the replay set: how many old cases, chosen how, and versioned by whom? | The owner | Forgetting prevention; Phase 14 |
