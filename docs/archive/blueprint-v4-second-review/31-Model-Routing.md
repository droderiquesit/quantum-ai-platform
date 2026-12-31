# 31 — Model Routing

Which model, if any, answers a piece of work, at what effort, under which
budget and with what record left behind. Approaches are judged in
[30](30-Advanced-AI.md), admitted versions are in [82](82-Model-Evolution.md),
the money is in [93](93-FinOps.md), data classes in [24](24-Data-Governance.md).

## 1. Verdict

- **Honest finding: the repository has three routing mechanisms and nothing
  joins them.** `qip-cost-router` places a decision on nine rungs using
  constants its own source calls "a stated assumption, not a measurement".
  `qip-frontier-ai` holds a gateway with admission, failover and spend caps,
  is named in no other crate's manifest and calls simulated providers. The one
  real hosted call runs through `qip-language-providers`, budgeted in tokens
  with no price attached. The platform cannot say what a model call cost in
  dollars, or whether a cheaper tier would have done. **CONSOLIDATE, P0.**
- **One gateway, `svc.ai.gateway`, routing by task class** (`BP4-D11`): a
  hand-set table from task class to tier and effort, corrected by measured
  quality per dollar on a pinned evaluation set. **IMPROVE, P0** for the call
  record, the budget stop and the data-class refusal; **P1** for caching and
  batches; **P2** for replacing the rung constants with measurements.
- **Cheap levers first, in this order:** no model where a rule does the work,
  structured outputs, cached prefixes, batches, lower effort on one tier. A
  cascade comes last, and only where code can check the cheap answer. **ADD, P1.**
- **Do not build** a learned router, a per-request difficulty classifier, a
  self-hosted serving stack or a third-party proxy layer (`R-24`). Each needs
  call volume and labelled outcomes the platform does not have. **DEFER, PX.**
- **KEEP, P0: exact work never reaches a model.** The cost router's
  `Determinism::Required` arm returns a type that cannot name a model rung.

## 2. What exists today

Nothing below is verified in production. Nothing runs today, so no process has
an outbound path to a model provider.

| Thing | Path | State | Note |
|---|---|---|---|
| Nine-rung ladder | `backend/crates/services/qip-cost-router/src/tier.rs` | TESTED | From `deterministic_code` to `solver`; cost, latency and resolving power per rung are constants, priced from 0.000001 to 12.00 currency units [V]; linked by `qip-kernel` |
| Rung selection | `backend/crates/services/qip-cost-router/src/router.rs` | TESTED | Cheapest usable rung; asks affordable, then fast enough, then strong enough; the default ceiling is 5% of the value at stake [V] |
| Exact-work rule | the same file, `Router::determine` | TESTED | Returns `DeterministicRouting`, which has no field a model tier fits in |
| Decision context | `backend/crates/services/qip-cost-router/src/context.rs` | IMPLEMENTED | Value at stake, time budget, required confidence, determinism, market conditions. No data class, and the router never sees the prompt |
| Benefit join | `backend/crates/services/qip-cost-router/src/benefit.rs` | IMPLEMENTED | Spend per rung joined to reputation: hit rate and cost per correct call. Keyed by rung, not by model version |
| Model gateway | `backend/crates/services/qip-frontier-ai/src/gateway.rs` | TESTED | Cheapest admitted offer per role, failover past a degraded provider, one usage entry per call. One blended price per thousand tokens; token counts are what the caller states; unlinked [V] |
| Spend caps | `backend/crates/services/qip-frontier-ai/src/usage.rs` | TESTED | Per agent and per strategy; cumulative, with no period. A party with no cap is refused |
| Hosted adapter | `backend/crates/services/qip-language-providers/src/huggingface.rs` | TESTED | The one provider (ADR 0037: accepted for the development lane, proposed for the platform lane). Reads token usage from the provider's answer and refuses an answer that carries none [V] |
| Run budget | `backend/crates/libs/qip-agents/src/runtime.rs` | TESTED | Charges an estimate before the call and the difference after it. In tokens, not money |
| Numeric guard | `backend/crates/libs/qip-ai/src/language.rs` | TESTED | A number a calculation depends on may not come from a model |
| Boundary suite | `backend/crates/tests/qip-acceptance/tests/model_gateway_boundary.rs` | TESTED | Six tests: the adapter is built only in a composition root, a model is invoked only through the agent runtime, the organisation convenes only after the cost router places the decision |
| Development fleet sizing | `docs/adr/`, record 0102 | DOCUMENTED | A proposed record: up to forty tasks under a 25 dollar a day ceiling, above the recommended Version A budget (`OD-06`, [93](93-FinOps.md)) |

TESTED means a test exists; none was run for this review. Searched and not
found [V]: cached prefixes, batch submission and an effort setting (a
`grep -rniE` for `prompt.?cach`, `cache_control`, `batch api` and `effort` over
the gateway, the cost router, the adapter and the language port printed
nothing); a dollar price per token on the path that runs (`grep -rlE 'cost_per_1k'`
names the unlinked gateway and its test only); a caller of that gateway
(`grep -rln 'qip-frontier-ai' --include=Cargo.toml backend` prints the workspace
manifest and the crate's own). Each crate has its own `Determinism` enum.

## 3. Design

One decision point. A refusal is recorded, never substituted silently ([93](93-FinOps.md)).

```mermaid
flowchart TD
    C["Caller: an agent run or a service"] --> D{"Must the answer be exact?"}
    D -->|"yes"| X["Deterministic code, no model"]
    D -->|"no"| P{"May any tier read this data class?"}
    P -->|"no"| R1["Refuse and record"]
    P -->|"yes"| B{"Budget left for this class and period?"}
    B -->|"no"| R2["Refuse and record"]
    B -->|"yes"| T["Routing table: tier and effort for the task class"]
    T --> Q{"Can the answer wait?"}
    Q -->|"yes"| BA["Batch queue"]
    Q -->|"no"| CA["Call with a cached prefix"]
    BA --> U["Usage as the provider reports it"]
    CA --> U
    U --> L["Call record and cost entry"]
    L --> E["Scored on the class evaluation set"]
    E --> T
```

**What is consolidated.** Placement stays in `qip-cost-router`: the kernel
links it and it holds the structural rule for exact work. Three properties of
the unlinked gateway move onto the path that runs: admission by role and
pinned version ([82](82-Model-Evolution.md)), refusal of a party with no cap,
and one usage entry per call. A tier has three prices (input, cached input,
output). One `Determinism` enum survives. Link or merge is `Q-177`.

**The six inputs** of the brief, what measures each, and what is missing.

| Input | Measured by | Effect on the route | Missing today |
|---|---|---|---|
| Accuracy | Pass rate on the task class's pinned evaluation set ([82](82-Model-Evolution.md)); downstream check failures; owner corrections | The cheapest configuration that clears the class threshold wins; a tie goes to the cheaper | Resolving power per rung is a constant, 0.50 to 0.99 [V], not a measurement |
| Complexity | The task class, input size in tokens, whether the output schema is fixed | Sets the starting tier; not judged per request | No task class on a call |
| Privacy | The input's data class against the tier's reader policy ([24](24-Data-Governance.md), `OD-12`, `R-27`) | A tier that may not read the class is not a candidate; no candidate means refusal | No data class in the decision context [V] |
| Cost | Provider-reported tokens times the tier's three prices; cache and batch discounts (`R-26`) | Ranks the candidates that pass | One blended price, in the unlinked gateway only [V] |
| Latency | Measured time to an accepted answer per class | Interactive work excludes the batch queue; a deadline excludes slow tiers | Latency per rung is a constant |
| Economic value | Value at stake where a decision names one; otherwise a ceiling per accepted item for the class | A route costing more than its share of the value is refused (5% by default [V]) | Value is exact for a paper position and a guess for a memo [A] |

**The routing table**, set by hand; a row is an assumption [A] until its evaluation set has run.

| Task class | First route | Escalation | Never |
|---|---|---|---|
| Authoritative arithmetic: balances, accounting, transactions, risk limits | Deterministic code | None | Any model |
| Regular extraction from a fixed form | A rule or regular expression | Small tier with a structured output | Free text passed onward |
| Classification and triage | Small tier; the batch queue where it can wait | Balanced tier, low effort | Large tier |
| Extraction from irregular documents | Small tier, structured output, then deterministic reconciliation to totals | Balanced tier on a failed reconciliation | An unreconciled figure |
| Drafting and summarising | Balanced tier, low effort | Higher effort on the same tier | A panel |
| Analysis with money behind it: deal memo, diligence finding, thesis | Balanced tier, higher effort | Large tier; a panel only by the rule in [13](13-Collective-Intelligence.md) | Frontier tier without a recorded reason |
| Independent challenge ([85](85-Independent-Challenge.md)) | A model family other than the proposer's, where one is admitted (`Q-18`) | None | The proposer's own configuration |

**Effort before cascade, and when a cascade pays.** A cascade is cheaper
than a direct call when the escalated share is below `1 - cheap / dear`. On
`R-25`'s output prices the small tier costs 0.50 and the balanced tier 10
dollars per million tokens, so the threshold is `1 - 0.05 = 0.95` [E]: on
price alone a cascade nearly always wins. Price is not the binding constraint.
Escalation needs a check that is free and can be trusted, and a cache belongs
to one model (`R-26`), so an escalated call pays for its prefix again. Hence:
cascade only where code checks acceptance (a schema, a reconciliation);
elsewhere hold one tier and move the effort setting, which keeps the cache.

**Caching and batches** belong to the gateway, not to callers.

| Lever | Rule | Arithmetic on published terms |
|---|---|---|
| Cached prefix | Stable material first (instructions, schema, reference documents), volatile material last; one prefix per task class | A 20,000 token prefix used 50 times inside one cache lifetime on the balanced tier: uncached, 1.0 million input tokens at 2 dollars is 2.00. Cached, one write at 1.25 times (0.05) plus 49 reads at a tenth (0.196) is about 0.25, a saving near 88% of input cost [E] (`R-25`, `R-26`). Whether the hosted route passes these terms through is `Q-175` |
| Batch | Anything that can wait: nightly classification, re-scoring, evaluation runs | Half price (`R-26`); the discounts stack [V] |
| Structured output | A schema on every call whose result code will read | Removes the repair call; the saving is unmeasured [U] |
| Output ceiling | A maximum output length per task class | Output is priced at five times input on every tier of `R-25` [V] |

**Budgets.** Five nested limits; the innermost that is reached stops the work.

| Limit | Held by | At the limit |
|---|---|---|
| Month, by category | The budget table of [93](93-FinOps.md) | The gateway refuses the next call |
| Task class, by period | The routing table | That class stops; others continue |
| Party (agent, strategy, company) | The cap; a party with none is refused | The party's calls are refused |
| Run | The agent runtime's token budget | The run ends with what it has |
| Call | The output ceiling | The answer is cut and marked so |

At the 80 threshold of the budget event in [93](93-FinOps.md) deferrable
classes move to the batch queue and panels are refused, as recorded changes.
At 100 the gateway refuses. Exact work is unaffected at both.

| Version | What runs |
|---|---|
| A | A module in the one process. One hosted provider. The routing table and call record are designed as tables and wait on `OD-19`; until then they are journal records. No self-hosted model, no learned router |
| B | A second provider if a trigger in section 7 has fired (`Q-09`). Budgets per owned company. Routing regret sampled monthly |
| C | A small self-hosted model for one task class, only if it beats the rented small tier per accepted item on a committed measurement |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.ai.model-call-recorded.v1` | `svc.ai.gateway` | call id, task class, tier, model version id, effort, input, cached and output tokens as reported, cost, latency, data class, run or decision id, cache and batch flags | `svc.acct.finops`, `svc.ai.evals`, `svc.obs.audit` |
| `evt.ai.model-call-refused.v1` | `svc.ai.gateway` | call id, party, task class, reason (exact work, data class, budget, no admitted model, timeout) | `svc.obs.audit`, `svc.ai.agents` |
| `evt.ai.routing-policy-changed.v1` | `svc.ai.gateway` | task class, old and new tier and effort, evidence run id, authorizer | `svc.obs.audit`, `svc.ai.evals` |

| Path | Purpose | Level | Fields |
|---|---|---|---|
| `GET /v1/ai/calls` | List call records | L1 | task class, tier, period; call rows with cost and outcome |
| `GET /v1/ai/routing-policy` | Read the routing table | L1 | none; one row per task class with its evidence run |
| `PUT /v1/ai/routing-policy/{task_class}` | Change a class's tier, effort, ceiling or batch rule | L3 | tier, effort, output ceiling, evidence run id; the new row |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `ai.model_call` | call_id, at, task_class, tier, model_version_id, effort, input_tokens, cached_tokens, output_tokens, cost, latency_ms, data_class, run_id, decision_id, prompt_digest, outcome | `svc.ai.gateway` | internal |
| `ai.routing_policy` | task_class, tier, effort, output_ceiling, cache_rule, batch_allowed, class_ceiling, evidence_run_id, valid_from | `svc.ai.gateway` | internal |

The call record holds a digest of the prompt, not the prompt. Each call posts
one cost entry in the cost table of [93](93-FinOps.md), cited and not
redeclared. The reader policy belongs to [24](24-Data-Governance.md).

## 5. Brief coverage

| Brief section 12 directive | Decision | Where |
|---|---|---|
| "Design intelligent model routing based on accuracy, complexity, privacy, cost, latency and economic value." | IMPROVE: all six are inputs to one decision point; privacy and measured accuracy are the two that do not exist today | Section 3, the six inputs |
| "Use deterministic calculations for authoritative financial balances, accounting, transactions and risk controls." | KEEP: structural in `qip-cost-router`; the first branch of the diagram and the first row of the routing table | Sections 2 and 3 |

## 6. Controls and authorization

| Action | Level | Control |
|---|---|---|
| Read call records and the routing table | L1 | None beyond the reader's own class |
| Make a call inside every budget | L2 | Cap, run budget, class ceiling, data class check |
| Change a class's route inside the same budget | L3 | An evidence run, verified by `svc.ai.evals` and not by the caller; a dearer tier needs the run to show the cheaper one fails; reversible by restoring the earlier row |
| Route a class to the frontier tier, or add a provider | L4 | Independent authorizer; a provider also needs a terms review and an egress route |
| Raise any budget or cap; change which tier may read a data class | L5 | The owner, every time. An agent cannot raise the envelope it spends from |

- **Protected:** the determinism rule, the reader policy, the budget ceilings
  and the evaluation thresholds. None has a setter an agent can reach.
- **Financial control:** bill what ran. The cost entry is written from the
  provider's usage, and a call without usage is refused, not estimated.
- **Data:** call records are internal; a prompt is stored outside them,
  under the class of its most restricted input.
- **Failure handling:** provider down (`F49`): deferrable work queues, exact
  work continues, nothing is rerouted silently. Version changed (`F50`): the
  class stops until re-evaluated. Runaway agent (`F51`): the run budget ends
  it. Confidential input to a retaining tier (`F57`): refused. Compromised
  dependency (`F61`): no proxy library sits in the path.

## 7. Cost and value

- **Drivers:** output tokens (five times the input price on `R-25` [V]),
  uncached prefixes, repair calls after malformed output, panels, and effort.
- **Unit of cost:** dollars per accepted item, per task class. Accepted means
  the downstream check passed or the owner did not correct it.
- **Envelope:** the runtime model line of the recommended scenario in
  [93](93-FinOps.md), with and without caching. No price is added here.
- **Value hypothesis [A]:** class routing with caching and batches more than
  halves cost per accepted item against one balanced tier called uncached.
- **Second provider (`Q-09`), recommendation:** not in Version A. Add one when
  a measured trigger fires: unavailability stopped scheduled work beyond a
  limit the owner sets; a class fails its evaluation set on every tier; a data
  class has no permitted tier; or challenge needs another family (`Q-18`).
  Each provider costs an adapter, a credential, an egress route and a review.
- **Stop condition:** if cost per accepted item for a class rises two periods
  running (`F56`), the class returns to its earlier route. If no route has
  changed on evidence in two quarters, regret sampling stops as overhead.

## 8. Validation

Existing tests are in section 2. The design adds these; the data-class refusal test is in [24](24-Data-Governance.md).

| Test | A mutation that must fail it |
|---|---|
| `a_model_call_with_no_task_class_is_refused_before_dispatch` | Defaulting a missing class to a general one |
| `the_cost_entry_is_written_from_the_provider_reported_usage_and_never_from_the_estimate` | Removing the usage read from the adapter, or letting the estimate stand in |
| `a_call_at_the_class_ceiling_is_refused_and_leaves_no_usage_entry` | Checking the ceiling after dispatch |
| `a_cheaper_tier_replaces_a_dearer_one_only_with_an_evaluation_run_attached` | Accepting a route change with an empty evidence id |
| `an_escalation_happens_only_after_a_deterministic_check_refused_the_cheap_answer` | Escalating on the cheap model's own stated confidence |
| `a_batch_result_never_blocks_the_decision_core` | Waiting on the batch queue inside a cycle |

| Measure | Threshold | Why |
|---|---|---|
| Model calls carrying a task class and provider-reported usage | 100% | Anything less is unbilled or unroutable work |
| Reconciliation of call records to the provider's invoice | Within 2% per month [A] | The difference is a row, per [93](93-FinOps.md) |
| Routing regret: 50 sampled calls per class re-run one tier down | The cheaper tier passes on fewer than 20% [A]; above that the route moves down | Detects a class that is over-served |
| Cached input share on classes with a stable prefix | Baseline first, then a floor | The cheapest lever is the easiest to lose |
| The main model vendor switched off for 72 hours, every quarter | At least 80% of the work goes on, and the queue empties afterwards | v14.0 section 55.4 sets the pace and the first review the measure. What depends on one vendor is unknown until it is gone |

## 9. Risks and open questions

| Risk | Consequence | Mitigation |
|---|---|---|
| Rung constants read as measurements | Routes justified by numbers nobody measured | Label them assumptions in every report until replaced (`Q-176`) |
| The evaluation set is too small to separate two tiers | A cheaper route adopted on noise | No route change below the sample size [82](82-Model-Evolution.md) sets |
| Caching terms differ on the hosted route | The saving in section 3 does not arrive | Measure before designing prompts around it (`Q-175`) |
| One provider | Model work stops when it does (`F49`) | Queue, exact fallback, and the triggers of section 7 |
| A cheap tier passes its set and fails in use | Silent quality loss | Downstream checks and owner corrections feed the pass rate |

| Id | Question | Who answers | Blocks |
|---|---|---|---|
| Q-174 | What are the hosted provider's measured availability and time to an accepted answer per task class, from the Version A machine? | A measurement in Phase 1 | The second-provider trigger; Phase 1 |
| Q-175 | Does the hosted route pass through cached prefixes and batch submission, and at which discount? | The engineer, by a committed test call | Prompt layout and the batch queue; Phase 1 |
| Q-176 | Which rung constants are replaced by measured values first, and what sample size permits changing one? | `svc.ai.evals`, then the owner | Trust in the benefit report; Phase 14 |
| Q-177 | Is `qip-frontier-ai` linked by the deep-brain root, or are its admission and cap rules merged into the path that runs? | An ADR, on an engineering recommendation | The consolidation; Phase 1 |
