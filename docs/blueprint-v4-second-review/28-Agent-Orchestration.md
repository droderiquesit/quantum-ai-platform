# 28 — Agent Orchestration

How a role runs: who may start it, what it may hand off, what it may
spend and what ends it. Which roles exist is in
[27](27-Agent-Organization.md); panels are in
[13](13-Collective-Intelligence.md); the gateway and its caps are in
[31](31-Model-Routing.md).

## 1. Verdict

- **The budget half is built; the delegation half is not.** A run budget
  of five dimensions is charged before each call and an overrun is an
  error [V]. But no delegation depth exists anywhere in the runtime, and
  the check that a helper's capabilities are a subset of its caller's is
  called only from a test [V]. Class `IMPROVE`, priority `P1`.
- **Orchestration is code, not an agent.** Multi-step work is a state
  machine in `svc.ctl.workflow`. No role plans for other roles, and
  nothing starts a run but a case step or a schedule entry.
- **Depth is one.** A run may hand off to a helper; a helper cannot.
  The helper holds no more than its caller and spends out of its
  caller's budget, never in addition to it.
- **Every run ends for a recorded reason**: a checked output, an
  escalation, an error, a refusal or a named stop rule.
- **What should not be built:** conversational delegation between agents,
  a planner agent, self-started or self-rescheduling runs, a second agent
  runtime, or automatic retries beyond the three attempts that exist.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| A run budget charged before the call | `backend/crates/libs/qip-agents/src/budget.rs`, `runtime.rs` | IMPLEMENTED, TESTED | Wall time, tool calls, model calls, tokens, cost. "Exceeding a budget is an error, not a warning" [V]. Research preset: 5 minutes, 200 tool calls, 12 model calls, 60,000 tokens, 0.50 dollars [V] |
| Capabilities in four tiers | `backend/crates/libs/qip-agents/src/capability.rs` | IMPLEMENTED, TESTED | A closed enumeration of 28: 12 observation, 5 computation, 4 production, 7 authority [V] |
| A subset check for delegation | The same file, `CapabilitySet::is_subset_of` | IMPLEMENTED | Its only callers are two lines of `backend/crates/libs/qip-agents/tests/agents.rs` [V] |
| A delegation depth | — | Absent | Search of `backend/crates/libs/qip-agents/src` for "depth": no match [V] |
| Escalation that must terminate | `backend/crates/libs/qip-agents/src/governance.rs` | IMPLEMENTED, TESTED | An escalation cycle blocks start-up |
| Run records, journaled | `runtime.rs`; `backend/crates/runtime/qip-kernel/src/agent_journal.rs` | IMPLEMENTED, TESTED | Succeeded, escalated, failed or refused; an audit trail of 1,024 entries in memory and a topic on the event log [V] |
| A bounded backlog | `runtime.rs`, `AgentBacklog` | IMPLEMENTED | Three attempts; a full backlog refuses and counts [V] |
| Fetched content untrusted by type until validated; a specialist proposal is a gap and not an agent | ADR 0158 (Accepted 2026-10-19) | IMPLEMENTED | `complete_over_untrusted` in `runtime.rs` |
| The rule for development sessions | `CLAUDE.md` | DOCUMENTED | "One primary agent, two subagents at most, none delegating" |

TESTED means a test exists; none was run here. Nothing is VERIFIED IN PRODUCTION.

## 3. Design

### 3.1 A run

A run is one role, one brief, one budget and one deadline, started by a
case step or a schedule entry and attributed to a principal
([19](19-Identity-Architecture.md)).

```mermaid
stateDiagram-v2
    [*] --> Requested
    Requested --> Refused: unknown role, lapsed manifest, no grant or no budget
    Requested --> Running: budget reserved
    Running --> Running: a tool or model call, charged before it is made
    Running --> Waiting: one handoff to a helper
    Waiting --> Running: the helper returned or its deadline passed
    Running --> Succeeded: a typed output passed its check
    Running --> Escalated: the role's escalation rule fired
    Running --> Stopped: a stop rule fired
    Running --> Failed: an error
    Refused --> [*]
    Succeeded --> [*]
    Escalated --> [*]
    Stopped --> [*]
    Failed --> [*]
```

### 3.2 Limits

| Limit | Version A | Held by | At the limit |
|---|---|---|---|
| Delegation depth | 1 | A field on the run; a helper's context has no handoff call | Refused |
| Handoffs per run | 3 [A] | A counter on the run | Refused |
| A helper's capabilities | A subset of its caller's; never a production or authority capability | The subset check, at the handoff | Refused |
| A helper's budget | Carved from what its caller has left | The budget ledger | Refused |
| Wall time, tool calls, model calls, tokens, cost | The role's preset | A charge before each call | The run ends with what it has |
| Concurrent runs | 4 [A]; one per case | `svc.ctl.scheduler` | Queued in the bounded backlog; refused when it is full |
| Attempts | 3, as today [V] | The backlog | Dropped and counted |
| Roles | The roster of [27](27-Agent-Organization.md) | Compiled in | No call creates one |

Budgets nest, and the inner one can only be smaller: the month by
category ([93](93-FinOps.md)), the party's cap and the task class
([31](31-Model-Routing.md)), the run, the helper, the call.

### 3.3 Handoffs and stop rules

A handoff passes a question, the evidence it cites and a carved budget.
It never passes the caller's whole context: a helper that reads outside
content returns a typed result marked untrusted, and what was injected
into one context does not travel to the next (`F37`).

| Stop rule | Fires when |
|---|---|
| Budget | Any of the five dimensions is exhausted |
| Deadline | The run's or the case's deadline passes |
| No progress | The same call with the same arguments is made twice, or a fixed number of steps add no accepted output [A] |
| Limit | Depth, handoffs or attempts would be exceeded |
| Refusal | The authority kernel or the gateway refuses: data class, exact work, no grant |
| Stop switch | The stop is engaged ([86](86-Autonomy-Authorization.md)) |
| Lapse | The manifest's review date passes during the run |

A stopped run returns what it has, marked partial. Resuming is a new run
with a new budget.

| | Version A | Version B | Version C |
|---|---|---|---|
| Orchestration | State machines in the one process | A durable workflow engine is `ASSESS` in [100](100-Technology-Selection.md) | The same |
| Depth | One | One. Changing it means changing `BP4-D23`, at L5, on a measured task set | The same |

## 4. Contracts

Tables are declared as designed and depend on `OD-19`. A run's cost is
the sum of its call records in [31](31-Model-Routing.md), joined on the
run id; it is not stored twice.

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.ai.agent-run-completed.v1` | `svc.ai.agents` | run id, role, manifest digest, parent run id, depth, brief digest, status (succeeded, escalated, failed, refused, stopped), stop rule where one fired, counters against budget, finding reference | `svc.ctl.workflow`, `svc.ai.evals`, `svc.obs.audit` |
| `evt.ai.handoff-recorded.v1` | `svc.ai.agents` | handoff id, from run, to role, question digest, capability subset, budget carved, deadline, outcome (accepted, refused and why, returned, timed out) | `svc.obs.audit` |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/ai/runs` | Runs with role, status, counters, parent and stop rule | L1 | role, status, case and date filters |
| `GET /v1/ai/runs/{id}` | One run with its accesses, handoffs and lineage | L1 | — |
| `POST /v1/ai/runs` | Start a run of a role on a brief | The level of the calling act; L2 at most for a role | role, brief, case or schedule id, preset; the run id or the refusal out |
| `POST /v1/ai/runs/{id}/stop` | Stop one run | L3; any principal | reason |
| `GET /v1/ai/handoffs` | Handoffs with subset, budget and outcome | L1 | run filter |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `ai.agent_run` | id, role_id, manifest_digest, parent_run_id, depth, case_id, brief_digest, status, stop_rule, started_at, finished_at, wall_ms, tool_calls, model_calls, tokens, finding_ref | `svc.ai.agents` | internal; confidential when the brief is |
| `ai.run_access` | run_id, at, capability, resource, allowed | `svc.ai.agents` | internal |
| `ai.handoff` | id, from_run_id, to_role_id, question_digest, capability_subset, budget, deadline, outcome, result_ref | `svc.ai.agents` | internal; confidential when the brief is |

## 5. Brief coverage

| The brief says | Decision |
|---|---|
| "Prevent recursive delegation, resource exhaustion and unlimited agent creation." | The limits of section 3.2: depth one held by the type of a helper's context, nested budgets charged before the call, and a roster no call can extend |

The brief's "For every agent define". `Today` is the manifest in
`backend/crates/libs/qip-agents/src/manifest.rs` [V].

| The brief's attribute | Today | Decision |
|---|---|---|
| Purpose | `purpose` | `KEEP` |
| Inputs | No field | `ADD`: the typed brief it accepts and the data classes it may read |
| Outputs | No field | `ADD`: the schema it returns. Free text nobody checks is not an output |
| Tools | `capabilities` | `KEEP`: a closed list |
| Dependencies | No field | `ADD`: the services and sources a run needs; a missing one refuses the run at the start |
| Model requirements | `models` | `IMPROVE`: task classes and a tier ceiling; routing is [31](31-Model-Routing.md) |
| Memory | Two capabilities, to read and to write research memory; no scope by type | `ADD`: the memory types it may read, and whether it may propose a lesson ([26](26-Institutional-Memory.md)) |
| Permissions | `capabilities` | `KEEP` the four tiers. A new role holds observation and computation and the one production capability its output needs; no new role holds an authority capability |
| Resource budgets | `budget`: wall time, tool calls, model calls, tokens | `KEEP`: charged before the call |
| Financial budgets | `budget`: cost | `KEEP`, tied to a budget category of [93](93-FinOps.md) |
| Execution frequency | No field | `ADD`: a case step or a schedule entry; never self-started |
| Performance metrics | No field | `ADD`: accepted outputs, cost per accepted output, the score of its forecasts or findings |
| Failure handling | `escalation`: return partial, delegate, require a person | `KEEP`; "delegate" is bounded by depth one |
| Escalation criteria | `escalation`, `escalates_to` | `KEEP`: escalation must terminate |
| Termination conditions | Budget exhaustion; a lapsed review | `IMPROVE`: the stop rules of section 3.3, each recorded |

Frameworks, verdicts of [100](100-Technology-Selection.md) unchanged.

| Technology | Verdict | Used in | Why, for this platform | What is used instead |
|---|---|---|---|---|
| LangGraph | HOLD | — | Agent graphs are explicit state machines in the existing runtime; a second runtime in another language splits authority | `qip-agents` |
| AutoGen | HOLD | — | Conversational delegation is the pattern [28](28-Agent-Orchestration.md) forbids | `qip-agents` |
| CrewAI | HOLD | — | Same | `qip-agents` |

## 6. Controls and authorization

| Act | Level | Note |
|---|---|---|
| Start a run | The level of the calling act | A new role's own capabilities stop at L2: read, compute, draft |
| Hand off to a helper | Inside the caller's capabilities and budget | No new authority is created |
| Stop a run | L3 | Any principal |
| Change a limit of section 3.2 or a preset | L5 | "Agent permission changes"; a larger preset is also "New spending authority" |
| Resume a stopped run | A new run | Not automatic beyond the three attempts |

- **Financial controls:** the nesting of section 3.2. A run that cannot
  be charged cannot call.
- **Classification:** a brief takes the class of its most restricted
  input and a helper inherits it. Run records hold digests, not content.
- **Failure:** fail closed. With the authority kernel or the gateway
  unreachable no run starts and a running one stops at its next call.

## 7. Cost and value

| | |
|---|---|
| Cost drivers | Tokens per run times runs; each handoff is a new context and is paid for again. Prices are `R-25`; no figure is derived here |
| Unit | Cost per accepted output; share of runs ended by a stop rule; handoffs per run |
| Value hypothesis | A bounded worst case: one run cannot spend more than its preset, nor a day more than its category |
| Stop condition | If more than one run in ten [A] ends by a stop rule in a month, that class of brief is withdrawn until its role or its brief is corrected. A task that seems to need depth two becomes two steps of a state machine; the limit is not a setting |

## 8. Validation

Kept (they exist; none was run here): the subset assertions in
`backend/crates/libs/qip-agents/tests/agents.rs`;
`an_over_cap_call_is_refused_before_dispatch_and_leaves_no_usage_entry` in
`backend/crates/services/qip-frontier-ai/tests/gateway.rs`.
[13](13-Collective-Intelligence.md) already names `a_helper_cannot_delegate`.

To add: `a_handoff_whose_capabilities_exceed_the_callers_is_refused`,
`a_helpers_budget_is_carved_from_its_callers_and_never_added`,
`a_run_that_repeats_one_call_with_the_same_arguments_is_stopped`,
`no_run_starts_without_a_case_step_or_a_schedule_entry`,
`every_terminal_run_names_its_status_and_the_rule_that_ended_it`,
`the_stop_switch_ends_every_run_at_its_next_call`,
`a_full_backlog_refuses_and_counts_instead_of_growing`,
`a_helper_receives_the_question_and_its_evidence_and_nothing_else`.

| Measure | Threshold |
|---|---|
| Greatest depth observed | 1 |
| Spend above a run's preset | 0 |
| Runs with no case or schedule entry | 0 |
| Runs ended by a stop rule | Under 10% a month [A] |

Mutations: remove the depth field's check (the handoff tests must fail);
make a helper's budget additive (the carve-out test must fail).

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| A loop or runaway task burns budget (`F51`) | Up to the run's budget | The no-progress rule; charges before calls; nested budgets |
| Injected text travels through a handoff (`F37`) | A helper acts on it | A handoff passes a question and evidence, not a context; untrusted by type |
| An agent attempts an act above its authority (`F53`) | Escalation | No new role holds an authority capability; a helper holds a subset and nothing that publishes |
| Escalations exhaust the owner (`F85`) | Requests go unread | `Q-166` |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-164 | What are the Version A limits: three handoffs per run, four concurrent runs and the existing presets as they stand? All three are assumptions until a task set is measured | Owner, on engineering's measurement | Phase 2 for the class; Phase 14 for the values |
| Q-165 | The run budget has a cost dimension, and [31](31-Model-Routing.md) reports that the runtime charges a model call in tokens. Which governs when they disagree? The proposal is both: the run stops at whichever is reached first | Engineering, in the ADR that wires the gateway | Phase 14 |
| Q-166 | When a run escalates to a person, where does it land and how many may wait? The proposal is the approvals inbox with a daily cap, so that escalation cannot exhaust the owner | Owner, with [95](95-Mobile-Command-Center.md) | Phase 15 |
