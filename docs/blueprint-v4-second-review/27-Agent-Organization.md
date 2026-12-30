# 27 — Agent Organization

Which of the brief's responsibilities are done by a deterministic service,
which have a model read or draft inside one, and which few are roster
roles. How a role runs, hands off and stops is in
[28](28-Agent-Orchestration.md); panels are in
[13](13-Collective-Intelligence.md); the gateway is in [31](31-Model-Routing.md).

## 1. Verdict

- **The brief describes a company of nine departments; one developer
  needs three roles.** Of its 79 responsibilities, 46 are deterministic
  services, 15 are services in which a model reads or drafts, 4 are roster
  or development roles, 4 are the owner's, 8 wait for a later Version and
  2 are not built. A department is not an agent.
- **The existing roster outgrew its own description.** `roster()` builds
  31 manifests; the crate's text says eighteen [V]. Only 10 hold the
  language-model capability; 21 are computations wearing manifests [V].
  Nothing bounds the count [V]. Class `IMPROVE`, priority `P1`.
- **Two manifest types exist**, one in a crate no program links [V].
- **Recommendation for `Q-112`:** hold the investment roster at its 31 until
  each has a record, retire by measured contribution, and cap new-mission roles at three in
  Version A: reader, author, challenger. A fourth is an L5 request.
- **What should not be built:** an executive agent, a role per
  responsibility, agents that create agents, or a credential, mailbox or
  memory store per agent.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| The roster | `backend/crates/agents/qip-investment-agents/src/manifests.rs` | IMPLEMENTED, TESTED | 31 manifests built; "Eighteen" in the text [V]. 18 research, 6 adversarial, 2 construction, 2 control, 1 each coordination, execution and learning [V] |
| Model use inside it | The same file | IMPLEMENTED | 10 of 31 are granted `CallLanguageModel` [V]; the analysts' own text says a model is used "for narrative only" |
| The manifest | `backend/crates/libs/qip-agents/src/manifest.rs` | IMPLEMENTED, TESTED | 14 fields [V]; six of the brief's fifteen attributes have none ([28](28-Agent-Orchestration.md)); a lapsed review stops the role |
| Roster validation | `backend/crates/libs/qip-agents/src/governance.rs` | IMPLEMENTED, TESTED | Start-up is blocked by an invalid manifest, a lapsed authorisation or an escalation cycle. No size bound: a search for a cap found nothing [V] |
| A second manifest type | `backend/crates/services/qip-frontier-ai/src/agentic.rs` | IMPLEMENTED, TESTED | Four roles, eleven tool names; named in no other crate's manifest [V] |
| A proposal never creates an agent | ADR 0158, decision 8 (Accepted 2026-10-19) | DOCUMENTED | "A specialist proposal creates a research gap and never an agent" |
| Exact work cannot reach a model | `backend/crates/services/qip-cost-router/src/context.rs`, `Determinism::Required` | IMPLEMENTED, TESTED | A property of the types |
| A development fleet and development roles | ADR 0102 (Proposed); `.github/workflows/fleet.yml`; thirteen roles in `.claude/agents/` | Written | Tooling that changes the repository, not platform agents. The project rule: one primary, two subagents, none delegating |
| Anything deployed for this purpose | — | Not VERIFIED IN PRODUCTION | TESTED means a test exists; none was run here |

## 3. Design

### 3.1 The test for a role

A responsibility becomes a roster role only if all four hold (`BP4-D07`,
`BP4-D23`). Otherwise it is a service: cheaper, exact and replayable.

| Question | If no |
|---|---|
| Is the input unstructured text that no parser can read? | A service |
| Is the output a typed record or a draft that a service or a person checks? | Not built: unchecked output is not admitted |
| Would a wrong answer be caught before any act? | A service, or the owner |
| Does a measured task set show it beating the rule-based baseline? | Retired at its review |

```mermaid
flowchart TB
    O["The owner: objectives, approvals, every outside act"] --> K["svc.sec.authority"]
    K --> S["Deterministic services: arithmetic, state machines, checks, ledgers"]
    subgraph ROSTER["The roster, capped"]
        R1["Reader: text into a typed record"]
        R2["Author: a draft with its evidence"]
        R3["Challenger: findings against a request"]
    end
    S -->|"a brief and a budget"| R1
    S -->|"a brief and a budget"| R2
    R1 -->|"typed output, checked"| S
    R2 -->|"draft"| R3
    R3 -->|"challenge record"| O
```

### 3.2 The roles

| Role | Purpose | Model tier | Returns | Checked by |
|---|---|---|---|---|
| Reader | Turn a document, a listing or a message into a typed record with a citation per field. An amount comes back as a place, and code reads it there ([50](50-Financial-Due-Diligence.md) section 3.3) | Small; balanced after a failed check | A schema instance or a refusal | The service that asked; `svc.data.documents` reconciles |
| Author | Draft a memo, a digest, a request or a change, with its evidence | Balanced; large for a memo [A] | A draft with evidence links | The challenger, then the owner |
| Challenger | Argue against a request ([85](85-Independent-Challenge.md)) | A tier, and where admitted a vendor, different from the author's (`Q-18`) | Findings with severity | Scored against outcomes |
| Investment roster, held at 31 | The 31 manifests of the paper cycle | Narrative only | Hypotheses and findings | The existing desk and veto path |

The judge is not a role: it is the tests of `svc.eng.factory`. The
thirteen development roles change the repository from a development tool
and are not on this roster. Tiers are ceilings; routing under a ceiling
belongs to [31](31-Model-Routing.md). Version A: 31 held and three new
roles, the cap a constant asserted by a test. Versions B and C: the same
rule; a reader per document family only if measured, at L5.

## 4. Contracts

Tables are declared as designed and depend on `OD-19`. Panels belong to
[13](13-Collective-Intelligence.md); runs to [28](28-Agent-Orchestration.md).

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.ai.roster-changed.v1` | `svc.ai.agents` | role id, change (added, capability changed, ceiling changed, suspended, retired, review lapsed), manifest digest, approval id, roster size, cap | `svc.id.principals`, `svc.sec.authority`, `svc.obs.audit` |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/ai/roster` | Roles with kind, state, review date and record | L1 | group and state filters |
| `GET /v1/ai/roster/{role}` | One role's manifest, digest and history | L1 | — |
| `PUT /v1/ai/roster/{role}` | Request that a role be added, changed or retired | L5; a suspension is L3 | the manifest; returns 202 and the request id |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `ai.agent_role` | id, group, kind, purpose, tier_ceiling, state, owner, reviewed_at, review_interval, manifest_digest | `svc.ai.agents` | internal |
| `ai.agent_manifest` | role_id, version, digest, the fifteen attributes, approval_id, effective_from | `svc.ai.agents` | internal |

## 5. Brief coverage

| The brief says | Decision |
|---|---|
| "Design specialized agent capabilities." | Three roles beside the existing roster, each defined by a typed output and the service that checks it |
| "Determine which responsibilities require autonomous agents and which are better implemented as deterministic services." | The table below: every responsibility, with its kind and where it runs |
| "Prevent recursive delegation, resource exhaustion and unlimited agent creation." | The roster is compiled in and capped (here); depth one, budgets and stop rules are in [28](28-Agent-Orchestration.md) |

One table, in the brief's nine groups and words; items that share a
decision share a row. `service` is deterministic; `service, model reads`
has a reader or author step inside a service that checks the result.

| The brief's responsibility | Group | Kind | Runs in | Note |
|---|---|---|---|---|
| Executive orchestration | EXECUTIVE MANAGEMENT | service | `svc.ctl.scheduler`, `svc.ctl.workflow` | State machines; a model that directs models is the recursion [28](28-Agent-Orchestration.md) forbids |
| Strategic planning; Objective management | EXECUTIVE MANAGEMENT | owner | `svc.res.lab`, `svc.obs.slo` | The owner decides; the author drafts scenario plans and the platform measures. Objectives are protected |
| Economic intelligence | EXECUTIVE MANAGEMENT | service | `svc.data.ingest`, `svc.know.graph` | Official series with their vintages |
| Resource allocation | EXECUTIVE MANAGEMENT | service | `svc.acct.capital`, `svc.acct.finops` | Arithmetic and budgets; moving money is L5 |
| Performance management | EXECUTIVE MANAGEMENT | service | `svc.obs.telemetry`, `svc.ai.evals` | Measures with thresholds |
| Data discovery | GLOBAL INTELLIGENCE | service, model reads | `svc.data.catalog`, `svc.data.procure` | Candidates proposed for a person |
| Global research | GLOBAL INTELLIGENCE | service, model reads | `svc.res.lab` | A digest from licensed sources |
| Economic analysis | GLOBAL INTELLIGENCE | service | `svc.sim.twin` | Scenarios, not forecasts |
| Geopolitical analysis | GLOBAL INTELLIGENCE | not built | — | No Version A decision turns on it [A] |
| Scientific research | GLOBAL INTELLIGENCE | service | `svc.res.lab`, `svc.res.sandbox` | Hypotheses and a trial ledger |
| Technology research | GLOBAL INTELLIGENCE | service, model reads | `svc.res.radar` | The radar's rules decide |
| Opportunity discovery | GLOBAL INTELLIGENCE | service, model reads | `svc.acq.sourcing` | The reader extracts listings from alert mail |
| Data acquisition | DATA OPERATIONS | service | `svc.data.procure`, `svc.data.ingest` | A case per source |
| Account administration | DATA OPERATIONS | service | `svc.id.accounts` | The owner registers |
| Connector development | DATA OPERATIONS | service, model reads | `svc.eng.factory` | A change like any other; the judge decides |
| Data engineering; Data validation | DATA OPERATIONS | service | `svc.data.store`, `svc.data.quality` | Layers and promotion rules, never a model's opinion |
| Data governance | DATA OPERATIONS | service | `svc.sec.guard`, `svc.data.catalog` | Classes and licence records |
| Model discovery | AI AND MACHINE LEARNING | service, model reads | `svc.res.radar` | — |
| Model development; Model training | AI AND MACHINE LEARNING | later | `svc.ai.training` | `DEFER` in [102](102-Service-Catalog.md) |
| Model evaluation; Model optimization | AI AND MACHINE LEARNING | service | `svc.ai.evals`, `svc.ai.gateway` | Fixed sets and scores; routing by measured quality per dollar |
| Feature engineering | AI AND MACHINE LEARNING | service | `svc.res.sandbox` | Code under test |
| Quantum research | AI AND MACHINE LEARNING | service | `svc.qnt.lab` | A classical baseline every time |
| Experiment management | AI AND MACHINE LEARNING | service | `svc.res.lab` | The trial ledger |
| Quantitative research; Technical research | INVESTMENT MANAGEMENT | service | `svc.fin.strategies`, `svc.sim.backtest` | Arithmetic and backtests |
| Fundamental research | INVESTMENT MANAGEMENT | roster role | `svc.ai.agents` | The existing roster's analysts |
| Portfolio management | INVESTMENT MANAGEMENT | service | `svc.fin.portfolio` | — |
| Capital allocation; Treasury management | INVESTMENT MANAGEMENT | service | `svc.acct.capital`, `svc.risk.enterprise` | The hurdle and the pools |
| Strategy validation | INVESTMENT MANAGEMENT | service | `svc.sim.backtest`, `svc.ai.evals` | Then challenged |
| Financial execution monitoring | INVESTMENT MANAGEMENT | service | `svc.fin.paper`, `svc.risk.market` | Simulated only |
| Deal origination | PRIVATE EQUITY AND ACQUISITIONS | owner | `svc.acq.relationships` | The platform drafts; the owner contacts |
| Acquisition sourcing | PRIVATE EQUITY AND ACQUISITIONS | service, model reads | `svc.acq.sourcing` | — |
| Acquisition screening; Business valuation | PRIVATE EQUITY AND ACQUISITIONS | service | `svc.acq.screening`, `svc.acq.valuation` | Criteria and methods over extracted facts |
| Financial due diligence | PRIVATE EQUITY AND ACQUISITIONS | service, model reads | `svc.acq.diligence`, `svc.data.documents` | With an accountant (`OD-13`) |
| Operational due diligence; Technology due diligence; Commercial due diligence | PRIVATE EQUITY AND ACQUISITIONS | service, model reads | `svc.acq.diligence` | The owner visits and asks |
| Acquisition financing | PRIVATE EQUITY AND ACQUISITIONS | service | `svc.acq.financing` | Coverage and covenants are arithmetic |
| Investor research; Lender research | PRIVATE EQUITY AND ACQUISITIONS | service, model reads | `svc.acq.relationships` | No outreach (`OD-14`) |
| Transaction modeling; Deal structuring | PRIVATE EQUITY AND ACQUISITIONS | service | `svc.acq.financing`, `svc.acq.structuring` | Counsel decides the terms |
| Integration planning; Portfolio operations | PRIVATE EQUITY AND ACQUISITIONS | later | `svc.ops.company` | Version B |
| Business transformation; Exit planning | PRIVATE EQUITY AND ACQUISITIONS | later | `svc.ops.transformation`, `svc.ops.holdco` | Version B; exits in Version C |
| Product discovery; Product development | BUSINESS DEVELOPMENT | later | `svc.ops.ventures`, `svc.eng.factory` | Version B; built only for a venture that passed its kill rules |
| Market research; Commercial opportunity analysis | BUSINESS DEVELOPMENT | service, model reads | `svc.ops.ventures` | — |
| Business model development | BUSINESS DEVELOPMENT | owner | `svc.ops.ventures` | — |
| Sales operations | BUSINESS DEVELOPMENT | not built | — | People in an owned company, not an agent |
| Revenue analytics; Pricing intelligence; Customer retention analysis | BUSINESS DEVELOPMENT | service | `svc.ops.company` | Analysis over the company's own records |
| Enterprise architecture | ENGINEERING | service | `svc.eng.factory` | Records and fitness functions; the owner accepts them |
| Software engineering; Code review | ENGINEERING | development role | `svc.eng.factory`, `svc.eng.quality` | Outside the runtime; an independent reviewer. Under ADR 0124 record-keeping changes pass unreviewed and the agent merges its own green pull request; [84](84-Autonomous-SDLC.md) proposes that another identity merges (`Q-320`) |
| Data engineering | ENGINEERING | service | `svc.data.store` | As under DATA OPERATIONS |
| Platform engineering; DevOps; Release management | ENGINEERING | service | `svc.eng.factory` | Reviewed plans, the pipeline and canary, after the judge of `svc.eng.quality` has passed the change; L4 |
| Site reliability engineering | ENGINEERING | service | `svc.obs.slo`, `svc.eng.healing` | Runbooks |
| Testing | ENGINEERING | service | `svc.eng.quality` | Mutation-verified |
| Performance engineering; Technical debt management | ENGINEERING | service | `svc.eng.factory` | Fitness budgets |
| Financial risk | GOVERNANCE | service | `svc.risk.market`, `svc.risk.enterprise` | Never routed to a model |
| Compliance | GOVERNANCE | service | `svc.sec.policy`, `svc.data.catalog` | Counsel for judgement |
| Financial auditing | GOVERNANCE | service | `svc.acct.ledger`, `svc.obs.audit` | An accountant reviews |
| Independent validation | GOVERNANCE | roster role | `svc.risk.challenge` | The challenger |
| Security monitoring; Identity governance | GOVERNANCE | service | `svc.sec.guard`, `svc.obs.telemetry`, `svc.id.principals` | — |
| Change authorization | GOVERNANCE | service | `svc.sec.authority` | The owner approves |

The fifteen attributes "for every agent" are in [28](28-Agent-Orchestration.md), section 5.

## 6. Controls and authorization

| Act | Level | Note |
|---|---|---|
| Read the roster | L1 | — |
| Run a role on a brief | The level of the calling act | Inside the role's grant and budget |
| Suspend a role | L3 | It only narrows |
| Add, change or retire a role; raise a ceiling, a budget or the cap | L5 | "Agent permission changes" |
| Create a role at run time | No class exists | The roster is compiled in |

- **Financial controls:** each role's financial budget is a line under
  the model category of [93](93-FinOps.md); at its ceiling work stops.
- **Classification:** manifests are internal; a role reads a class only
  where [24](24-Data-Governance.md) admits its tier for that class.
- **Failure:** a role unavailable or over budget returns "not done"; the
  case waits and deterministic services continue.

## 7. Cost and value

| | |
|---|---|
| Cost drivers | Model tokens by tier (`R-25`; the arithmetic is in [13](13-Collective-Intelligence.md) and [93](93-FinOps.md)); the owner's time to review manifests; merging two manifest types |
| Unit | Cost per accepted output, per role; roles per review hour |
| Value hypothesis | A model is paid for only where no parser can read the input; every other responsibility is exact, cheap and replayable |
| Stop condition | A role below its accepted-output bar for two review intervals is retired, not retuned. If model spend grows faster than accepted outputs (`F56`), no new brief is issued until it is explained |

## 8. Validation

Kept (it exists; none was run here): `determinism_required_work_cannot_reach_the_gateway`
in `backend/crates/services/qip-frontier-ai/tests/gateway.rs`. The cap and count tests are named in [13](13-Collective-Intelligence.md).

To add: `no_principal_can_register_a_role_at_run_time`,
`a_manifest_missing_any_of_the_fifteen_attributes_is_refused`,
`every_role_names_its_typed_output_and_the_service_that_checks_it`,
`the_author_and_the_challenger_never_share_a_role_or_an_instruction`,
`one_manifest_type_exists_in_the_workspace`,
`a_role_past_its_review_date_does_not_run`.

| Measure | Threshold |
|---|---|
| Roster size | At or under the cap; never rising without an approval id |
| Responsibilities served with no model call | The 46 marked `service`, each with a test that would fail if a model were added |
| Accepted outputs per role | A bar set per role at its first review [A]; below it twice, retired |

Mutations: add a thirty-fifth manifest (the cap test must fail); grant the reader an authority capability (the manifest check must).

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| Services are renamed agents, as 21 of 31 were | A roster nobody can review | The four questions of section 3.1; the cap |
| Proposer and challenger share a blind spot (`F52`) | A bad proposal passes | Different instructions, tier and, where admitted, vendor |
| Model spend grows faster than output (`F56`) | Work stops at the ceiling | Cost per accepted output, per role |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-161 | Are the 21 manifests that hold no language-model capability kept as manifests, for their audit trail and capability checks, or re-registered as plain services so that the roster counts only roles that use a model? The proposal is to keep them and count them apart | Owner, with `Q-112` | Phase 2 for the cap; Phase 14 for retirement |
| Q-162 | Which manifest type survives: the one in `qip-agents`, or the one in `qip-frontier-ai`? The proposal is the first, extended with the six missing attributes, with the second folded into the gateway's tool policy | The ADR that wires the gateway (`Q-54`) | Phase 14 |
| Q-163 | Is the development fleet of ADR 0102 accepted, declined or left proposed? It is development tooling with its own ceiling, and is not on this roster either way | Owner | Phase 13 |
