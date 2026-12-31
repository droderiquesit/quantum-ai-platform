# 82 — Model Evolution

The registry of every model version the platform uses, and how a version is
admitted, promoted and retired. Routing between admitted versions is in
[31](31-Model-Routing.md), the loop that proposes changes in
[32](32-Continuous-Learning.md), the approaches themselves in [30](30-Advanced-AI.md).

## 1. Verdict

- **Honest finding: there are two registries, and the model the platform
  actually rents passes through neither.** `qip-ai` holds a card registry with
  five stages, shadow rounds, a promotion clearance minted at one site,
  rollback and retirement; it governs models fitted in-tree and is the
  strongest code in this area. The admission registry written for hosted
  language models (pinned version, role-fit suite, red team, terms review,
  expiry) sits in `qip-frontier-ai`, which nothing links. The hosted model is
  chosen by a configuration string. **CONSOLIDATE, P1.**
- **ADD, P1: pinned evaluation sets.** No type for one exists. Routing
  ([31](31-Model-Routing.md)) and learning ([32](32-Continuous-Learning.md))
  both rest on them, so they come before either.
- **IMPROVE, P1: one row per model version of every kind**, admitted for named
  task classes on an evaluation run, with an owner, an expiry and the version
  it would roll back to.
- **KEEP, P1: the champion keeps its place on a tie.** A challenger is
  promoted only when strictly better beyond the noise of the set.
- **Do not build** training of own weights, fine-tuning, a serving stack or a
  feature platform. Version A has none of them, `svc.ai.training` is deferred,
  and accepted ADR 0706 keeps accelerator substrates declined until a measured
  need and a monthly ceiling exist. Section 3 states what would reopen it.
  **DEFER, PX.**

## 2. What exists today

TESTED means a test exists; none was run here. Nothing is verified in production.

| Thing | Path | State | Note |
|---|---|---|---|
| Card registry | `backend/crates/libs/qip-ai/src/registry.rs` | TESTED | Five stages: development, validation, production, shadow, retired [V]. `require_for_decision` is a hard error for a retired, drifted or never-evaluated model. Sixteen classes; the foundation class is never decision-eligible [V] |
| Shadow, trial and rollback | the same file | TESTED | `enter_shadow`, `record_shadow_round`, `record_trial_round`, `rollback`; the displaced parent is recorded |
| Promotion clearance | `backend/crates/tests/qip-acceptance/tests/model_promotion_clearance.rs` | TESTED | `each_promotion_proof_is_minted_at_one_production_site_and_nowhere_else` |
| Admission for hosted models | `backend/crates/services/qip-frontier-ai/src/model_registry.rs` | TESTED | Pinned version, role-fit suite with sample size, calibration, red team, cost per task, residency, terms review, owner, expiry, rollback path. A retired model cannot be revived. Unlinked [V] |
| Champion and challenger | `backend/crates/services/qip-frontier-ai/src/evaluation.rs` | TESTED | The challenger is preferred only when ready and strictly better on the Brier score; a tie keeps the champion; disagreement is kept as a research signal. Unlinked |
| Corpus rights | `backend/crates/services/qip-frontier-ai/src/corpus.rs` | TESTED | Training refuses an unlicensed or excluded document |
| Local trainer | `backend/crates/services/qip-training/src/local.rs` | TESTED | Ridge regression and boosted stumps, scored on a holdout in time |
| Hosted training port | `backend/crates/services/qip-training/src/vertex.rs` | TESTED | A REST client; a job state is reported only when read from the service. Nothing is applied |
| Hosted model choice | `backend/crates/services/qip-language-providers/src/huggingface.rs` | TESTED | A configuration string, recorded on each completion |
| Promotion after a trial | `docs/adr/`, record 0436 | DOCUMENTED | Accepted: a training pipeline is promoted only after a recorded simulation or paper trial |

Searched [V]:

- `grep -rn 'ModelClass::Foundation' --include=*.rs backend/crates`, outside
  the registry file, prints two lines in the crate's own test. No production
  code registers a hosted language model as a card.
- `grep -rnE 'pub struct (EvaluationSet|GoldenSet|EvalSet|DomainSuite|RoleFit)'`
  prints one type, `RoleFitEvaluation`, in the unlinked crate. It holds a
  suite's name, score and sample size, not the suite.
- `grep -rln 'qip-frontier-ai' --include=Cargo.toml backend` prints the
  workspace manifest and the crate's own, so its admission cannot be consulted
  on the path that runs.

## 3. Design

```mermaid
stateDiagram-v2
    [*] --> Candidate: named with a pinned version
    Candidate --> Evaluated: run on the pinned set for a task class
    Evaluated --> Refused: fails the set, the terms review or the red team
    Evaluated --> Shadow: admitted for that task class
    Shadow --> Challenger: output recorded and not acted on
    Challenger --> Champion: strictly better than the champion and authorized
    Challenger --> Retired: a tie or worse
    Champion --> Champion: re-evaluated on schedule
    Champion --> Displaced: a challenger is promoted
    Displaced --> Champion: rollback, if it still passes
    Displaced --> Retired: expiry
    Champion --> Retired: expiry, drift, failed re-evaluation or withdrawal
    Refused --> [*]
    Retired --> [*]
```

**One registry.** The stages and the clearance of `qip-ai`'s registry are
kept; the admission terms written for hosted models are added to it as
requirements of the kind. Which crate holds the result is `Q-196`.

| Requirement | Rented language model | Model fitted in-tree |
|---|---|---|
| Identity | Provider and pinned version; a floating alias is refused | Artifact digest |
| Evaluation | A run on the pinned set of each task class it will serve | A holdout in time, with a named benchmark |
| Baseline | A rule, or the small tier, on the same set | The naive forecast |
| Safety | Open red-team findings block; the numeric guard applies | A resource budget before the hot lane |
| Terms | Provider terms and retention read (`R-27`); the classes it may read go to the reader policy of [24](24-Data-Governance.md) | Training data licensed and not excluded |
| Owner and expiry | An owner, an expiry and a re-evaluation date | The same |
| Rollback | The version it displaced stays admitted | The displaced parent is recorded |

**Evaluation sets.** Small, pinned, held out.

| Rule | Detail |
|---|---|
| One per task class and per forecast target | The class list is [31](31-Model-Routing.md)'s; forecast targets are [11](11-World-Models.md)'s |
| Built from real work | Items the owner has corrected or confirmed; which items the owner reviews is chosen to be informative, not random |
| Pinned by digest and versioned | A run names the set version; changing a set is L5 |
| Held out | Never in a prompt, an example bank or a training corpus (`F54`). A marker string makes a leak detectable |
| Scored by code where possible | A judging model must be of another family than the candidate, and its agreement with the owner is itself measured |
| Honest about size | At 100 items and a pass rate of 0.9 the standard error is `sqrt(0.9 x 0.1 / 100) = 0.03`. The difference of two such runs has standard error `0.042`, so a gap under about `0.085` is noise [E] |
| Refreshed slowly | A share of items rotates each quarter; both versions are run once to bridge |

**Promotion and retirement.**

| Step | Rule |
|---|---|
| Shadow | The candidate runs on live work for a stated period; its output is recorded and not acted on |
| Promotion | Strictly better than the champion on the pinned set beyond the noise bound, not worse on cost per accepted item, and not worse on the replay cases of [32](32-Continuous-Learning.md). A tie keeps the champion |
| Retirement | Expiry, drift, a failed re-evaluation, value below cost, an open red-team finding, or withdrawal by the provider (`F50`). It needs no authority |
| Rollback | The displaced version returns only at the digest or pinned version it was admitted with, if it last passed its evaluation and has not drifted: what the card registry's `rollback` and `reactivate` already require. A version retired for cause returns only by a new admission |

**What would reopen training of own weights.** All five, recorded.

| Condition | Evidence |
|---|---|
| A measured gap | A task class whose pinned set no rented tier passes at an acceptable cost per item |
| A corpus with rights | A manifest of licensed, non-excluded documents |
| A small open-weight base | v14.0 section 52.5: no large general model is trained |
| A cost and a ceiling | The wall-clock time and cost of a named job from a committed run on existing capacity, and a monthly ceiling the owner holds (ADR 0706) |
| Parity at lower cost | The tuned small model matches the larger rented one on the pinned set at a lower cost per accepted item |

| Version | What runs |
|---|---|
| A | The registry and evaluation sets as records; sets as files with digests in the one object store. Shadow comparisons run by hand. Tables wait on `OD-19`. No training |
| B | Scheduled re-evaluation; a shadow period on every version change; sets per owned company |
| C | Own weights for one task class if the five conditions hold; rented accelerators for a job a test has justified ([05](05-Target-Architecture.md)) |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.ai.model-admitted.v1` | `svc.ai.evals` | model version id, kind, provider, pinned version, task classes, evaluation run id, terms review ref, owner, expiry | `svc.ai.gateway`, `svc.obs.audit` |
| `evt.ai.evaluation-run-recorded.v1` | `svc.ai.evals` | run id, set id and digest, model version id, configuration, pass rate and interval, cost per item, baseline result | `svc.ai.gateway`, `svc.res.lab` |
| `evt.ai.model-promoted.v1` | `svc.ai.evals` | model version id, task class, displaced version id, evaluation run id, shadow period, authorizer | `svc.ai.gateway`, `svc.obs.audit`, `svc.know.memory` |
| `evt.ai.model-retired.v1` | `svc.ai.evals` | model version id, reason, successor | `svc.ai.gateway`, `svc.obs.audit` |

| Path | Purpose | Level | Fields |
|---|---|---|---|
| `GET /v1/ai/models` | List model versions and their states | L1 | kind, state, task class; rows |
| `POST /v1/ai/models` | Propose a version for admission | L2 | kind, provider, pinned version or digest, owner, expiry; id |
| `POST /v1/ai/models/{id}/promotion` | Promote a challenger for a task class | L4 | task class, evaluation run id, shadow period; the promotion row |
| `POST /v1/ai/models/{id}/retirement` | Retire a version with its reason | L3 | reason, successor; the row |
| `GET /v1/ai/evaluation-sets` | List sets with versions and digests | L1 | task class; rows without items |
| `POST /v1/ai/evaluation-runs` | Run a version on a set | L2 | set id, model version id, configuration; run id |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `ai.model_version` | id, kind, provider, pinned_version, artifact_digest, state, owner, admitted_at, expires_at, rollback_to, terms_review_ref | `svc.ai.evals` | internal |
| `ai.evaluation_set` | id, task_class, version, digest, item_count, marker, created_at | `svc.ai.evals` | confidential |
| `ai.evaluation_run` | id, set_id, set_digest, model_version_id, configuration, pass_rate, interval_low, interval_high, cost_per_item, baseline_pass_rate, ran_at | `svc.ai.evals` | internal |
| `ai.promotion` | id, model_version_id, task_class, displaced_version_id, evaluation_run_id, shadow_from, shadow_to, authorization_id, at | `svc.ai.evals` | internal |

Not redeclared: the call record and routing table ([31](31-Model-Routing.md)),
learning changes and drift signals ([32](32-Continuous-Learning.md)),
calibration ([08](08-Metacognition.md)). `svc.ai.training` owns nothing while
it is deferred.

## 5. Brief coverage

| Item (brief section 13) | Decision | Where |
|---|---|---|
| Champion/challenger testing | IMPROVE: the rule exists in the unlinked crate; it moves into the one registry with a noise bound | Section 3 |
| Model degradation detection | IMPROVE: scheduled re-evaluation on the pinned set, with the forward score of [32](32-Continuous-Learning.md) | Section 3 |
| EVALUATE | ADD: evaluation sets and runs | Sections 3 and 4 |
| DEPLOY | IMPROVE: shadow, then promotion with the displaced version kept | Section 3 |
| MONITOR | IMPROVE: expiry, re-evaluation, withdrawal by the provider | Section 3 |

The other steps and sources are tabled in [32](32-Continuous-Learning.md) and
the other capabilities in [33](33-Scientific-Discovery.md).

## 6. Controls and authorization

| Action | Level | Control |
|---|---|---|
| Read the registry, sets (without items) and runs | L1 | Set items are confidential and readable by the scorer only |
| Propose a version; run an evaluation | L2 | Inside the model budget of [93](93-FinOps.md) |
| Admit to shadow; retire | L3 | Shadow output is never acted on; retirement is by rule and needs no approver |
| Promote a version a decision reads | L4 | Independent authorizer; the clearance is minted at one site |
| Change a set, a threshold, the noise bound or the promotion rule | L5 | A change to an independent evaluation control: the owner, every time |
| Start a training job or rent an accelerator | L5 | New spending authority, and an ADR under the terms of ADR 0706 |

- **Protected:** evaluation sets, thresholds and the promotion rule. A model,
  an agent or the proposer of a change cannot edit what judges it.
- **Financial control:** a model version changes advice and paper positions
  only. No version, however scored, gains authority to place an order.
- **Failure handling:** a provider changes or withdraws a version (`F50`):
  the pinned identity no longer matches, admission fails and the class falls
  back to the displaced version. A leaked set (`F54`): its runs are void and
  the set is rebuilt. A hallucinated figure (`F48`): the numeric guard, not
  the registry, stops it.

## 7. Cost and value

- **Drivers:** evaluation runs, shadow calls, and the owner's minutes spent
  labelling items.
- **Unit of cost:** dollars per evaluation run, and owner minutes per set.
- **Arithmetic [E]:** assume 100 items of 3,000 input and 500 output tokens
  [A]. On the balanced tier of `R-25` a run costs `0.3 x 2 + 0.05 x 10 = 1.10`
  dollars, or 0.55 in a batch (`R-26`). Three configurations over eight task
  classes are 24 runs, about 13 dollars, near 18% of the 75 dollar monthly
  model line in [93](93-FinOps.md). Affordable quarterly and on a version
  change; not affordable nightly.
- **Value hypothesis [A]:** a pinned set per class lets a cheaper tier be
  adopted on evidence, which is where [31](31-Model-Routing.md)'s saving
  comes from.
- **Stop condition:** a set that has changed no admission, route or
  retirement in two quarters is merged or dropped. Own weights stop at the
  ceiling if parity has not been reached.

## 8. Validation

Existing tests are in section 2. The design adds:

| Test | A mutation that must fail it |
|---|---|
| `a_model_version_named_by_a_floating_alias_is_refused_admission` | Accepting any non-empty version string |
| `a_version_is_not_called_for_a_task_class_it_has_no_evaluation_run_for` | Checking admission without the class |
| `a_challenger_inside_the_noise_bound_of_the_champion_is_not_promoted` | Comparing point estimates only |
| `a_promotion_without_a_recorded_shadow_period_is_refused` | Defaulting the period to zero |
| `an_evaluation_item_found_in_a_prompt_voids_the_runs_that_used_its_set` | Removing the marker check |
| `a_version_retired_for_cause_returns_only_by_a_new_admission` | Letting a rollback skip the last-evaluation check |

| Measure | Threshold | Why |
|---|---|---|
| Model calls served by an admitted, unexpired version | 100% | Anything else is an ungoverned model |
| Task classes with a pinned set | 100% of classes routed to a model | A class without a set cannot be routed on evidence |
| Versions past their re-evaluation date | 0 | Degradation is found on schedule or not at all |
| Promotions later reversed | Baseline first | The noise bound is too loose if this is high |

## 9. Risks and open questions

| Risk | Consequence | Mitigation |
|---|---|---|
| Sets too small to separate versions | Promotions on noise | The size arithmetic of section 3; a tie keeps the champion |
| The set leaks into prompts (`F54`) | Scores rise, quality does not | Marker, restricted readership, void on detection |
| The owner cannot label enough items | Sets go stale | `Q-197`; review only the items that are informative |
| A provider retires the pinned version | A class loses its champion | The displaced version stays admitted; expiry dates are tracked |
| Two registries persist | An ungoverned path remains | `Q-196` decided before the gateway is wired |

| Id | Question | Who answers | Blocks |
|---|---|---|---|
| Q-196 | Is admission for hosted models folded into the `qip-ai` card registry, or kept as a second record keyed by provider version? | An ADR, on an engineering recommendation | The one registry; Phase 14 |
| Q-197 | Who labels evaluation items, and how many owner minutes a quarter may the sets consume? | The owner | Every evaluation set; Phase 14 |
| Q-198 | Is the noise bound two standard errors of the difference, or a fixed margin per task class? | The owner, as an L5 rule | Promotion; Phase 14 |
| Q-199 | What measured gap and what monthly ceiling would reopen training of own weights under ADR 0706? | The owner | Own weights; Phase 24 |
