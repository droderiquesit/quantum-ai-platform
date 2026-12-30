# 30 — Advanced AI

The twenty-nine approaches and sixteen tools the brief asks to be evaluated,
each with the verdict of [100](100-Technology-Selection.md) and the
measurement that would change it. Routing is in [31](31-Model-Routing.md),
admission in [82](82-Model-Evolution.md), experiments in [33](33-Scientific-Discovery.md).

## 1. Verdict

- **Honest finding: this is mostly a list of things not to build.** Fourteen
  of the twenty-nine approaches are HOLD or ASSESS. Six more are trials that
  wait on something the platform lacks: a sandbox, a deal document, an owned
  company, an evaluation set. And no language-model approach has ever been
  compared with its simple baseline on a pinned set, because no pinned set
  exists ([82](82-Model-Evolution.md)). **DEFER, PX**, for the fourteen.
- **Four are worth doing first, and all four already have code in the tree:**
  statistical forecasting as the scored baseline, conformal prediction for
  honest intervals, Bayesian inference for small samples, and rented
  foundation and small language models behind typed checks. They need no new
  dependency, no sandbox and no data the platform lacks, and they are what
  every later approach has to beat. **IMPROVE, P1.**
- **KEEP, P1:** the neuro-symbolic pattern (a model proposes, code refuses
  what it cannot bound), mathematical optimization, the world model and the
  evolution engine under its trial count.
- **Do not build** reinforcement learning in any of its four forms, graph
  neural networks, self-hosted or self-trained models, or a second agent
  runtime. None has a simulator, a label count or a volume here that would
  let it be told apart from noise.
- **Tools:** one KEEP, one TRIAL, six ASSESS, eight HOLD. No tool is adopted
  by this document.

## 2. What exists today

TESTED means a test exists; none was run here. Nothing is verified in production.

| Thing | Path | State | Note |
|---|---|---|---|
| Hosted language model | `backend/crates/services/qip-language-providers/src/huggingface.rs` | TESTED | One provider, one adapter ([31](31-Model-Routing.md)) |
| Model proposes, code checks | `backend/crates/libs/qip-ai/src/language.rs` | TESTED | `NumericGuard` and `OutputSchema`: a figure a calculation depends on cannot come from a model |
| Retrieval | `backend/crates/libs/qip-ai/src/retrieval.rs` | TESTED | Lexical and vector scoring; the embedder is a hashing embedder, not a learned model |
| Fitted models | `backend/crates/services/qip-training/src/local.rs` | TESTED | Ridge regression and boosted stumps with a holdout in time |
| Conformal intervals | `backend/crates/services/qip-training/src/conformal.rs` | TESTED | `a_conformal_interval_covers_the_requested_share_of_fresh_outcomes` [V] |
| Bayesian update | `backend/crates/services/qip-reasoning-engine/src/bayes.rs` | TESTED | A hypothesis's confidence must follow from this arithmetic over its evidence |
| Constraint solver | `backend/crates/services/qip-reasoning-engine/src/constraint.rs` | TESTED | Bounded backtracking; refuses a problem beyond its enumeration limit |
| Optimization | `backend/crates/libs/qip-numerics/src/` | TESTED | `lp.rs` simplex, `qp.rs` quadratic programming, `anneal.rs` simulated annealing |
| Evolution engine | `backend/crates/services/qip-evolution/src/` | TESTED | A typed grammar, a mutator, champion against challenger on one out-of-sample window |
| World model | `backend/crates/services/qip-world-model/src/` | TESTED | See [11](11-World-Models.md) |
| Exploration budget | `backend/crates/services/qip-capital/src/exploration.rs` | IMPLEMENTED | Capital for information gain; the one file a search for bandit and reinforcement terms finds [V] |

Searched and not found [V], by `grep -rliE` over `backend/crates`: graph
neural networks, attention or transformer layers, active learning, genetic
programming, multimodal or character-recognition code, and
mixture-of-experts. No specification file for a model checker is tracked.
`qip-frontier-ai` holds evaluation, distillation and grounding code that no
other crate links ([31](31-Model-Routing.md)).

## 3. Design

**One door.** "Compare advanced AI approaches against simpler, less
expensive conventional approaches." Here that is a gate, not advice: an
approach is adopted for one task class at a time, and only on a recorded
comparison.

```mermaid
flowchart TD
    T["A named task or decision"] --> R{"Does a rule or a statistic already do it?"}
    R -->|"yes"| K["That rule is the baseline"]
    R -->|"no"| S["Write the simple baseline first"]
    K --> E["Pinned evaluation set and a registered experiment"]
    S --> E
    E --> C{"Better than the baseline beyond noise, and worth its cost?"}
    C -->|"no"| N["Negative result kept, verdict unchanged"]
    C -->|"yes"| V["Replicated, then authorized"]
    V --> A["Adopted for that task class only"]
```

**The ladder.** The cheapest rung that does the task is the answer.

| Rung | Example | Climb only when |
|---|---|---|
| A rule or regular expression | A date on a fixed form | The input stops being regular |
| A statistic or a regression | Seasonal mean; ridge regression | The forecast score does not beat the naive forecast |
| Boosted trees on designed features | Tabular screening | A regression leaves measured error on the table |
| Rented small tier with a typed output | Classification, field extraction | The rule's error is the larger cost |
| Rented balanced tier | Drafting, analysis | The small tier fails the class's pinned set |
| A tuned small model | None today | The five conditions of [82](82-Model-Evolution.md) |
| A model trained from scratch | Never in this plan | No condition is foreseen |

**The first four.**

| Approach | Why first | What it makes possible |
|---|---|---|
| Statistical forecasting | The numerics exist; every forecast needs a baseline to be scored against ([11](11-World-Models.md)) | Any later forecaster can be shown to add something, or not |
| Conformal prediction | 122 lines exist with a test; distribution-free; fits ADR 0005's confidence as arithmetic | Intervals whose coverage can be checked against [08](08-Metacognition.md)'s band |
| Bayesian inference | Deals and owned companies give a handful of outcomes; a prior with a stated source beats a frequency of two in five | Decisions under small samples that say how small |
| Foundation and small language models, rented, behind typed checks | The adapter, the guard and the schema exist; the gateway of [31](31-Model-Routing.md) makes the cost visible | Reading, extraction and drafting at a known cost per accepted item |

**Not now, and what would reopen each group.**

| Group | Approaches | Reason | Reopened by |
|---|---|---|---|
| Learning by acting | The four kinds of reinforcement learning | It needs a simulator whose error forward is measured and small (`F04`) and very many episodes; a market simulator is overfitted first | A simulator calibrated on real fills, which paper trading cannot produce |
| Learning on graphs | Graph neural networks | The graph is small and labels are few | Thousands of labelled nodes [A], and graph features in boosted trees shown to fall short |
| Owning the model | Self-hosted, self-trained, tuned models; continual learning of weights | A fixed cost against a variable one, with no measured volume or privacy case | A month of call records, or a data class with no permitted tier (`OD-12`) |
| Searching formula space | Genetic programming; meta-learning; automated machine learning | Each multiplies trials; the trial ledger is the scarce resource ([33](33-Scientific-Discovery.md)) | A result that survives deflation at the lifetime count and replicates |

| Version | What runs |
|---|---|
| A | The first four, in the one process, through the one gateway. Trials only through the gateway or, if `OD-17` is accepted, in the sandbox |
| B | Causal and multimodal trials once an owned business and its documents exist; one observability tool if the event log proves insufficient |
| C | A self-hosted small model or a tuned one, only on [82](82-Model-Evolution.md)'s conditions |

## 4. Contracts

This document owns no event, path or table. Model calls and routes are
declared in [31](31-Model-Routing.md), versions and evaluation in
[82](82-Model-Evolution.md), experiments in [33](33-Scientific-Discovery.md).

## 5. Brief coverage

The verdict column quotes [100](100-Technology-Selection.md) unchanged.

| Approach (brief section 12) | Verdict | Simpler baseline | What measurement would change it |
|---|---|---|---|
| Foundation models | ADOPT | A rule or regular expression where the input is regular | Cost per accepted item above the rule's for a class |
| Open-source models | TRIAL | The hosted small tier at its published price (`R-25`) | Passes a class's pinned set at a lower cost per accepted item: ADOPT. Fails on two classes: HOLD |
| Self-hosted models | HOLD | Rented inference | A month of call records putting rented cost above a machine's fixed cost, or a data class with no permitted tier |
| Small language models | ADOPT | Keyword rules | Keyword rules pass a class's set that the small tier fails |
| Mixture-of-experts | HOLD | Model routing ([31](31-Model-Routing.md)) | None: an internal property of rented models, never a build item |
| Financial language models | ASSESS | A general model with a careful prompt | Beats the general balanced tier on the platform's own extraction and analysis sets beyond the noise bound, at no higher cost (`Q-171`) |
| Specialized domain models | ASSESS | A general model with a careful prompt | The same test, per domain |
| Graph neural networks | HOLD | Graph features in a regression or boosted trees | A labelled graph large enough, and the feature approach shown to fall short |
| Transformers | ADOPT as rented, HOLD to train | None stated | To train: the five conditions of [82](82-Model-Evolution.md) |
| Statistical forecasting | ADOPT | The naive forecast: last value, seasonal mean | It is not dropped; what changes is which method is the baseline for a target |
| Multimodal AI | TRIAL | Text extraction, then deterministic reconciliation | On scanned statements, more documents reconcile to their totals than by the text path, beyond noise |
| Neuro-symbolic AI | TRIAL | A typed form filled by a person | Checker refusals and owner corrections per item, against the form |
| Causal AI | TRIAL | A before-and-after comparison with a stated control | A claim survives its refutation runs ([09](09-Causal-Intelligence.md)) and changes a decision the comparison would not |
| World models | IMPROVE existing | The existing bitemporal graph | A learned latent model stays held until the existing one fails a forecast target against its baseline |
| Reinforcement learning | HOLD | Rules sized by proof ([37](37-Strategy-Factory.md)) | A simulator with measured forward error; not expected |
| Offline reinforcement learning | HOLD | Rules sized by proof | Many thousands of logged decisions with outcomes; the platform has none [A] |
| Hierarchical reinforcement learning | HOLD | Rules sized by proof | As the row above |
| Multi-agent reinforcement learning | HOLD | Rules sized by proof | As the row above |
| Meta-learning | HOLD | Reusing prompts and procedures that scored well | A family of dozens of similar tasks with labelled outcomes [A] |
| Active learning | TRIAL | Random sampling for review | Fewer owner minutes per point of evaluation-set accuracy than random sampling |
| Continual learning | ASSESS | A periodic re-fit with a frozen comparison copy | Own weights exist, and the frozen copy shows forgetting ([32](32-Continuous-Learning.md)) |
| Evolutionary computation | KEEP, bounded | Grid or random search with the same trial budget | Survivors per trial no better than random search at an equal budget: retire it |
| Genetic programming | HOLD | The typed strategy grammar that exists | Results that survive deflation at the lifetime trial count and replicate |
| Automated machine learning | ASSESS | A regularized regression | The sandbox is accepted and a tabular target beats ridge regression beyond noise |
| Bayesian inference | ADOPT | A frequency table with an interval | It is not dropped; a result that moves with the prior is reported as prior-driven |
| Probabilistic programming | TRIAL | Closed-form conjugate updates | A question across several companies or deal types where partial pooling changes a decision |
| Conformal prediction | ADOPT | Reported standard errors | Coverage outside the band of [08](08-Metacognition.md): recalibrate, do not drop |
| Mathematical optimization | ADOPT | A sorted list and a rule | The optimized allocation does not beat the ranked list on realized outcome |
| Formal software verification | ASSESS | Property-based tests | A model check of the authority state machine finds a state the tests missed (`Q-172`) |

| Tool (brief section 12) | Verdict | Where it would run | Instead, and what would change the verdict |
|---|---|---|---|
| Hugging Face | KEEP | A, B, C | The one hosted provider (ADR 0037) and the hub for open weights. Changes on [31](31-Model-Routing.md)'s second-provider triggers |
| PyTorch | ASSESS | Sandbox | Rented models. A tune justified by a measured gap ([82](82-Model-Evolution.md)) |
| JAX | HOLD | Nowhere | Only as a dependency of a sampler, if that trial is adopted |
| vLLM | ASSESS | C | Rented inference. Self-hosting justified by the measurement in the approaches table |
| SGLang | HOLD | Nowhere | The same slot as the row above; choose one, then |
| Ollama | TRIAL | The owner's machine | Local experiments at no marginal cost; never a server component |
| llama.cpp | ASSESS | A | The rented small tier. A quantized model beats it per classified item on the Version A machine |
| Ray | HOLD | Nowhere | A workload that no longer fits one machine |
| DeepSpeed | HOLD | Nowhere | Large-scale training, which is not planned |
| MLflow | ASSESS | B | The trial ledger. Sandbox experiments outgrow it |
| LiteLLM | HOLD | Nowhere | The in-tree gateway. Compromised on the package index (`R-24`) |
| LangGraph | HOLD | Nowhere | `qip-agents`: agent graphs are explicit state machines in the existing runtime, and a second runtime splits authority |
| AutoGen | HOLD | Nowhere | `qip-agents`: conversational delegation is the pattern [28](28-Agent-Orchestration.md) forbids |
| CrewAI | HOLD | Nowhere | The same as the row above |
| Langfuse | ASSESS | B | The event log and the telemetry drain. Their records prove insufficient |
| Arize Phoenix | ASSESS | B | The same slot as the row above; at most one is chosen |

[100](100-Technology-Selection.md) adds two rows the brief does not list,
both ADOPT: structured outputs, and batches with prompt caching (`R-26`).

## 6. Controls and authorization

| Action | Level | Control |
|---|---|---|
| Read verdicts and comparisons | L1 | None |
| Trial an approach through the gateway or the sandbox | L2 | Inside the model and trial budgets; a registered experiment |
| Adopt an approach for one task class | L3 or L4 | The promotion rule of [82](82-Model-Evolution.md): L4 where a decision reads the output |
| Add a crate, a package or a tool | L4 | An allow-list line and its ADR (ADR 0109); for Python, the rule `OD-17` would create |
| Buy or rent hardware; start training; move a HOLD to a build | L5 | New spending authority: the owner, every time |

- **Protected:** the comparison rule and the verdict register. An agent may
  propose a trial; it cannot adopt a tool or widen its own permissions.
- **Financial control:** no approach here gains authority over money. Exact
  figures stay with deterministic code ([31](31-Model-Routing.md)).
- **Failure handling:** a hallucinated figure (`F48`) is stopped by the guard.
  A provider outage (`F49`) or a changed model (`F50`) is handled at the
  gateway and the registry. A compromised package (`F61`) is why HOLD is the
  default for every tool that sits in the call path.

## 7. Cost and value

- **Drivers:** model calls, the owner's attention, and for every tool a
  supply chain to watch and a version to patch.
- **Unit of cost:** dollars per accepted item for an approach on a task
  class; developer hours per quarter for a tool.
- **Value hypothesis [A]:** the first four cost no new dependency and make
  the other twenty-five measurable. Their value is the comparisons they
  enable, before any gain of their own.
- **Attention is the binding limit.** One developer can keep about two trials
  honest at once [A] (`Q-173`).
- **Stop condition:** a trial that has not beaten its baseline in two
  quarters returns to HOLD with its negative result recorded. An ASSESS row
  with no measured gap behind it stays unassessed and costs nothing.

## 8. Validation

Tests that exist: the conformal test in section 2;
`a_model_supplied_number_is_rejected_by_numeric_guard` in the tests of
`qip-frontier-ai`; `the_contract_layer_names_no_cloud_vendor_model_or_data_api`
in `model_gateway_boundary.rs`. The design adds:

| Test | A mutation that must fail it |
|---|---|
| `an_approach_is_not_adopted_for_a_task_class_without_a_baseline_run_on_the_same_set` | Accepting a candidate run alone |
| `a_trial_past_two_quarters_without_a_result_is_returned_to_hold` | Dropping the review date |
| `a_tool_in_the_call_path_is_refused_unless_its_verdict_is_keep_or_adopt` | Reading the verdict from the request |

| Measure | Threshold | Why |
|---|---|---|
| Adopted approaches with a recorded baseline comparison | 100% | The door has no side entrance |
| Trials open at once | At most two [A] | Attention |
| Trials closed with a recorded result, positive or negative | 100% | A trial that fades away teaches nothing |

## 9. Risks and open questions

| Risk | Consequence | Mitigation |
|---|---|---|
| Adoption because a thing is new | Cost and complexity without a measured gain | The door; negative results kept |
| A tool's supply chain (`R-24`, `F61`) | Hostile code beside credentials | HOLD by default; the sandbox has neither credentials nor network |
| Spend grows faster than output (`F56`) | The budget stops work | Cost per accepted item per class ([31](31-Model-Routing.md)) |
| Verdicts go stale | A HOLD outlives its reason | Each row names the measurement that changes it |

| Id | Question | Who answers | Blocks |
|---|---|---|---|
| Q-170 | Which open-weight families does the hosted provider offer under terms the owner has read? | The owner, on the engineer's list | The open-source trial; Phase 14 |
| Q-171 | Does a domain-tuned financial model beat the general balanced tier on the platform's own extraction set? | An experiment in [33](33-Scientific-Discovery.md) | Two ASSESS verdicts; Phase 24 |
| Q-172 | Is a formal specification of the authority state machine worth its cost against property tests? | The engineer, with [86](86-Autonomy-Authorization.md)'s owner | The verification verdict; Phase 2 |
| Q-173 | How many trials may be open at once? The recommendation is two | The owner | The pace of every TRIAL row; Phase 14 |
