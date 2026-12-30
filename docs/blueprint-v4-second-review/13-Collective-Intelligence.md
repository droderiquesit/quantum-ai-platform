# 13 — Collective Intelligence

How several members answer one question, how their answers are combined,
and what the platform does when they disagree. Swarm and organizational
intelligence are settled here. The roster and its roles are in
[27](27-Agent-Organization.md); orchestration is in
[28](28-Agent-Orchestration.md); the record the weights read is in
[08](08-Metacognition.md).

## 1. Verdict

- **A panel exists, and it is better governed than most.** Its analysts
  compute from data and none asks a model for its opinion. Its critics get
  the same dossier and never each other's verdicts. A meta brain re-weighs
  findings by each author's resolved record in the regime. A split panel
  already shrinks the size.
- **Three defects.** The roster builds 31 manifests while the crate's own
  text says eighteen [V], and nothing caps it. Every record the weights read
  is of simulated outcomes. And no member has a measured contribution or a
  cost: v14.0 describes payment by contribution and lists it as missing, so
  no member has ever been retired for adding nothing.
- **Class `IMPROVE`, priority `P1`.** Aggregate by each member's scored
  record, never by counting votes. Treat disagreement as a reason to slow
  down. Cap the roster. Hold delegation to depth one (`BP4-D23`).
- **A persona is not a member.** Several prompts over one rented model share
  that model's errors [A]. Independence comes from different evidence, then
  different methods, then a different model. For the acquisition plane a
  panel is at most three roles: author, challenger and one specialist
  reader.
- **Swarm intelligence is `PX` as named.** Behaviour that emerges from many
  simple agents cannot be specified, attributed to a member or tested. What
  can be measured in it is bounded search with every trial counted, which
  `qip-evolution` already does.
- **Do not build**: debate loops between personas, voting, a member for each
  capability, agents that create agents, or a market among agents in
  anything convertible to money.

## 2. What exists today

`TESTED` means a test exists; none was run for this document.

| Thing | Path | State | Note |
|---|---|---|---|
| Roster of manifests | `backend/crates/agents/qip-investment-agents/src/manifests.rs` | TESTED | `roster` builds 31 [V]. `the_coordinator_decides_nothing`, `the_veto_is_held_only_by_control_agents_that_propose_nothing` |
| The roster validated as a set | `backend/crates/libs/qip-agents/src/governance.rs` | TESTED | An invalid or expired roster does not start: `an_expired_roster_does_not_start` |
| Analysts that compute | `backend/crates/agents/qip-investment-agents/src/analysts.rs` | TESTED | "No analyst asks a language model what it thinks" |
| A budget charged before work | `backend/crates/libs/qip-agents/src/budget.rs` | TESTED | Exceeding it is an error |
| A delegated task cannot exceed its delegator | `backend/crates/libs/qip-agents/src/capability.rs` | TESTED | Depth is not bounded |
| Re-weighing by record in the regime | `backend/crates/agents/qip-investment-agents/src/meta_brain.rs` | TESTED | An unmeasured member gets no weight. It is a finding beside the panel's balance, not the aggregate |
| Score per forecaster and regime | `backend/crates/services/qip-learning-engine/src/tournament.rs` | TESTED | Disagreement bar 0.4; at most 4,096 forecasters [V] |
| Forecast market in synthetic credits | `backend/crates/services/qip-learning-engine/src/forecast_market.rs` | TESTED | Paid against the aggregate, so repeating the crowd earns nothing. No conversion to money |
| Eight independent critics | `backend/crates/services/qip-learning-engine/src/verifier.rs` | TESTED | Quorum of five [V]. An abstention is never read as survival |
| A split panel shrinks the size | `backend/crates/services/qip-survival/src/confidence.rs` | TESTED | `a_split_panel_shrinks_the_size_of_the_thesis_it_split_on` |
| A population of world models | `backend/crates/services/qip-world-model/src/federation.rs` | TESTED | Arbitration always records the disagreement |
| A panel as a priced rung | `backend/crates/services/qip-cost-router` | TESTED | `a_tier_costing_more_than_the_value_at_stake_is_refused_with_the_reason_named` |
| Bounded search over a grammar | `backend/crates/services/qip-evolution` | TESTED | The measurable remainder of a swarm |
| Contribution by leaving one out; retirement | v14.0 sections 52 and 58.2 | DOCUMENTED | Listed there as missing |
| A cap on the roster | — | Absent | A search found no bound on the number of manifests |
| A panel for anything but an investment thesis | — | Absent | |

## 3. Design

```mermaid
flowchart TB
    Q["Question with a resolution rule"] --> V{"Worth more than a panel costs?"}
    V -->|"no"| ONE["One member, or a deterministic answer"]
    V -->|"yes"| M["Members answer alone, from one dossier"]
    M --> W["Weight each answer by its member's scored record here"]
    M --> D["Disagreement: spread of the weighted answers"]
    D --> B{"Past the bar?"}
    B -->|"no"| AGG["Aggregate; the unmeasured weigh zero"]
    B -->|"yes"| SLOW["Slow down: name the crux, fetch what settles it, shrink the size"]
    W --> AGG
    SLOW --> AGG
    AGG --> F["One forecast in the ledger, and one row for each member"]
    F --> S["The outcome scores every member and the aggregate"]
    S -->|"weights"| W
    S -->|"nothing added for two periods"| RET["Member retired"]
```

### 3.1 The rules

| Rule | Design | Why |
|---|---|---|
| Members answer alone | One dossier each; no member sees another's answer or the author's reasoning | Copied errors do not average out. The critics already work this way |
| Aggregate by record | Weight is the member's skill against the baseline in this category and regime, shrunk by sample. An unmeasured member weighs zero and is named | A vote counts the confident and the reliable alike |
| The aggregate earns its place | The weighted panel is used only where it has beaten its best single member on resolved questions (v14.0 layer M2). Elsewhere the best member answers alone | A panel that does not beat its best member is only a cost |
| Disagreement slows the decision | Past the bar: state the crux; ask `svc.data.voi` for the cheapest evidence that would settle it; shrink through the governor; for L4 and L5 the split goes into the challenge record | Disagreement among competent members is information about the question |
| Agreement is checked too | Members that share a model or a source count as one opinion | Correlated agreement is the commoner failure |
| The roster is capped | A member needs a class of question, an evaluation set and a budget. At the cap, one enters only when one leaves | `BP4-D23` |
| Delegation depth is one | A member may call a tool or one helper. A helper cannot delegate, and holds a subset of its caller's capabilities | Each level multiplies cost and loses attribution |
| Contribution is measured | The aggregate's score with the member left out, on resolved questions | A member with no positive contribution for two periods is retired (v14.0 section 52) |
| An agent only where judgement over unstructured input is needed | Everything else is a function | `BP4-D23` |

### 3.2 Swarm and organizational intelligence

| Capability | Decision | What is kept |
|---|---|---|
| Swarm intelligence | `PX` as named, class `RESEARCH`. It would have to beat random search at the same trial budget in the sandbox before it is reconsidered | The capped, trial-counted search in `qip-evolution` |
| Organizational intelligence | `KEEP`. It is the roster's structural rules, not a faculty | Whoever proposes cannot approve; the veto belongs to members that propose nothing; the reviewer publishes nothing; the coordinator decides nothing |

| Version | Panel |
|---|---|
| A | The investment roster held at its present size and ranked by record. New planes use author, challenger and at most one reader |
| B | Leave-one-out contribution and retirement; a second model vendor for the challenger if one is admitted (`Q-18`) |
| C | Rosters per company, each under the same cap and rules |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.ai.panel-convened.v1` | `svc.ai.agents` | session id, question, members, model tier of each, dossier digest, budget | `svc.acct.finops`, `svc.obs.audit` |
| `evt.ai.panel-disagreed.v1` | `svc.ai.agents` | session id, spread, bar, crux, evidence requested | `svc.risk.challenge`, `svc.data.voi`, `svc.fin.portfolio` |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/ai/panels` | Sessions with each member's answer, weight and later score | L1 | question, member and date filters |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `ai.panel_session` | id, question, members, weights, spread, aggregate_forecast_id, member_forecast_ids, cost, convened_at | `svc.ai.agents` | internal; confidential when the question is a deal |

Each member's answer is a row of the forecast ledger in
[11](11-World-Models.md); the session holds their identifiers and copies no
forecast. The roster's own tables are declared in
[27](27-Agent-Organization.md).

## 5. Brief coverage

| Capability | What this document adds to the master table |
|---|---|
| Collective intelligence | The rules of section 3.1 |
| Swarm intelligence | The reframing and the `PX` verdict of section 3.2 |
| Organizational intelligence | The structural rules that are kept |

The ten attributes of each are rows of the master table in
[07](07-Intelligence-Architecture.md). Verdicts quoted from
[100](100-Technology-Selection.md):

| Technology | Verdict | Use here |
|---|---|---|
| LangGraph | HOLD | Not used; the in-tree runtime is `qip-agents` |
| AutoGen | HOLD | Not used |
| CrewAI | HOLD | Not used |
| Multi-agent reinforcement learning | HOLD | Not used |
| Evolutionary computation | KEEP, bounded | The search that remains of a swarm |

## 6. Controls and authorization

| Action | Level | Note |
|---|---|---|
| Read sessions and records | L1 | |
| Convene a panel inside its budget | L2 | The budget is charged before work |
| Lower a member's weight; retire a member | L3 | By rule, on the record |
| Raise a weight | none | Computed; it has no setter |
| Add a member, or change the cap or the disagreement bar | L5 | A new member is a permission change; the bar is an evaluation control |
| A member contacts anyone or acts outside the platform | none | No member holds such a capability |

No member may raise its own level, approve what it proposed or edit the
record it is scored on. A member reading a deal document must run on a tier
the owner accepted for confidential text (`OD-12`). If the gateway fails,
the deterministic members still answer and the session records who was
absent; an absent member is never counted as agreeing.

## 7. Cost and value

- **Cost drivers**: tokens times members. From `R-25`, a member on the
  balanced tier that reads 20,000 tokens and writes 2,000 costs
  0.02 × 2 + 0.002 × 10 = 0.06 dollars, so five cost 0.30 [E]. Under the
  ceiling of 50 dollars a month in `R-31` that is about 166 panel questions
  a month and nothing else [E]. Thirty-one members as personas would cost
  1.86 dollars a question [E]: the reason today's computing analysts must
  not become personas.
- **Value hypothesis**: weighting by record removes the loud and wrong, and
  disagreement is the cheapest warning the platform has that a question is
  harder than it looks.
- **Stop condition**: where the weighted panel has not beaten its best
  member after 200 resolved questions, the panel is not convened for that
  category. A member retired twice is not proposed again.

## 8. Validation

- Existing, by name: the tests in section 2, and
  `the_adversarial_reviewer_is_independent_and_publishes_nothing`,
  `an_agent_outside_the_roster_does_not_assemble`.
- To write: `a_member_with_no_resolved_record_in_the_category_weighs_zero_and_is_named`,
  `a_panel_past_the_disagreement_bar_never_sizes_above_the_unanimous_case`,
  `two_members_on_one_model_and_one_source_count_as_one_opinion`,
  `a_helper_cannot_delegate`,
  `a_roster_above_its_cap_does_not_start`,
  `the_manifest_count_in_the_crate_text_equals_the_roster_built`.
- Measures: the weighted panel against its best member, with a standard
  error; each member's leave-one-out contribution; cost per session; the
  share of sessions past the bar, and what happened in them.
- A mutation that gives an unmeasured member an even weight must fail the
  first test; one that lets a split panel keep its size must fail the
  second.

## 9. Risks and open questions

Scenarios are developed in [97](97-Failure-Scenarios.md).

| Risk | Effect | Control |
|---|---|---|
| Members share a model and agree | Confidence with one opinion behind it | Counted as one; independence by evidence and method first |
| Weights follow luck on a small sample | The lucky member dominates | Shrinkage by sample; a minimum count before any weight |
| The roster grows again | Cost and unattributed findings | The cap; contribution; the count test above |
| Disagreement is averaged away | A hard question looks settled | The spread is recorded and acts on the size |
| Slowing down becomes never deciding | Paralysis | A deadline on each question; the crux and the missing evidence are named |
| Weights learned on simulated outcomes are carried to real ones | Unearned trust | Records are kept per money kind and are not pooled |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-112 | What is the roster cap, and are the present 31 manifests reduced to it, or held and retired one by one by measured contribution? The proposal is to hold and retire | Owner, on the recommendation in [27](27-Agent-Organization.md) | The roster rule |
| Q-113 | Past the disagreement bar on an L4 or L5 question, does the owner see the split itself or only the challenge record that contains it? | Owner | The approvals inbox in [95](95-Mobile-Command-Center.md) |
