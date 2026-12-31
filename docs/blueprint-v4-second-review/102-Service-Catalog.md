# 102 — Service Catalog

The one list of logical services. Every other document names a service by the
identifier declared here. Contracts are in [103](103-API-Contracts.md), events
in [104](104-Event-Schemas.md), tables in [105](105-Database-Design.md) and
code placement in [106](106-Repository-Structure.md).

## 1. Verdict

- **A logical service is a boundary of responsibility, not a process.** This
  catalogue has 58 of them because the brief spans 52 subjects. Version A runs
  all that it needs in **one process with one database**. A service becomes
  its own crate, and later its own deployable, only when a measurement says
  so ([05](05-Target-Architecture.md)).
- **34 of the 58 exist in some form today** as crates under `backend/crates/`.
  **24 are classed `ADD`**, and 11 of those are in the acquisition and
  portfolio-operations planes. Those planes gained their first code on the day
  of this review: a valuation screen in `qip-private-markets`
  ([02](02-Existing-Architecture-Audit.md)).
- **Four new crates, and one that now exists, carry the new services in
  Version A.** Four is a deliberate ceiling. The workspace has 79 crates and
  no income; the answer to a new mission is not thirty more.
- **Nothing in the catalogue can place a live order.** The financial execution
  plane contains the simulator and an advisory service that produces a
  document for a person. There is no venue credential, adapter or network path
  in any version of this design.

## 2. The planes

The brief asks for sixteen planes to be kept logically separate. A plane is a
trust boundary: a service may call a plane to its right only through the
contract in [103](103-API-Contracts.md), and nothing in the reader path can
reach the accounting or authority services except through an approval.

```mermaid
flowchart TB
    subgraph OUT["Untrusted outside"]
        W["Web, mail, documents, vendors"]
    end
    subgraph READ["Reader zone"]
        DATA["Data plane"]
        GUARD["Security plane: guard"]
    end
    subgraph THINK["Builder and mind zone"]
        RES["Research plane"]
        AIT["AI training plane"]
        INF["Inference plane"]
        SIM["Simulation plane"]
        QNT["Quantum research plane"]
        ENG["Engineering plane"]
    end
    subgraph DOMAIN["Domain planes"]
        ACQ["Acquisition research plane"]
        OPS["Portfolio operations plane"]
        FIN["Financial execution plane, simulated"]
    end
    subgraph TRUST["Kernel zone"]
        RISK["Independent risk plane"]
        ACCT["Accounting plane"]
        AUTH["Security plane: authority"]
        IDP["Identity plane"]
    end
    CTL["Control plane"]
    OBS["Observability plane"]
    OWNER["Owner"]

    W --> GUARD --> DATA
    DATA --> RES
    DATA --> ACQ
    DATA --> FIN
    RES --> INF
    INF --> ACQ
    INF --> OPS
    INF --> FIN
    SIM --> FIN
    SIM --> ACQ
    ACQ --> RISK
    OPS --> RISK
    FIN --> RISK
    RISK --> AUTH
    AUTH --> ACCT
    OWNER -->|"approves protected actions"| AUTH
    CTL --> READ
    CTL --> THINK
    CTL --> DOMAIN
    IDP --> AUTH
    OBS -.->|"reads all, writes none"| TRUST
    ENG -.->|"changes code through the judge"| CTL
```

| Plane | Zone (v14.0 section 58.4) | Holds | Never holds |
|---|---|---|---|
| Control plane | Kernel-adjacent | Schedules, case state, the command center | Credentials in the clear |
| Identity plane | Kernel | Principals, the account registry, the secret broker | Free text from outside |
| Data plane | Reader | Sources, feeds, documents, layers, knowledge | Secrets, payment or order rights |
| Research plane | Builder | Hypotheses, experiments, the sandbox | Credentials, an open network |
| AI training plane | Builder | Fitting and shrinking models | Production data without a licence record |
| Inference plane | Builder | The gateway, agents, evaluations | Authority to act |
| Simulation plane | Builder | Twins and backtests | Real money types |
| Quantum research plane | Builder | The simulator and the entry test | A vendor job without a classical baseline |
| Financial execution plane | Money, simulated | Strategies, portfolios, the paper broker | A venue credential |
| Acquisition research plane | Builder | Deals, valuations, financing models, diligence | The power to send anything outside |
| Portfolio operations plane | Money, read-only at first | Owned-company indicators and plans | Write access to a company's systems before `OD-01` and Door 1 |
| Independent risk plane | Kernel | Limits, enterprise exposure, the challenge record | Code written by the plane it judges |
| Engineering plane | Builder | Change requests, the judge, repair | The judge's private tests |
| Security plane | Kernel | The authority kernel, policy, the guard | Anything the system wrote and the owner did not sign (authority kernel) |
| Accounting plane | Kernel | The books, capital pools, cost attribution | A record that can be edited |
| Observability plane | Kernel-adjacent | Telemetry, the audit log, objectives | Write access to what it observes |

## 3. The catalogue

`Exists` lists crates in the workspace today. `Verdict` uses the brief's eight
classes. `Pkg A` is where the service lives in Version A. `Max level` is the
highest autonomy level any action of the service may reach without the owner
([86](86-Autonomy-Authorization.md)); every service may also raise an L5
request, which only the owner can grant.

### Control, identity and security

| Service | Purpose | Exists | Verdict | Pkg A | Max level | Schema |
|---|---|---|---|---|---|---|
| `svc.ctl.scheduler` | Runs what [96](96-Improvement-Scheduler.md) schedules; records every run and its cost | Cycle scheduling inside `qip-kernel` | ADD | `qip-hq` | L3 | `ctl` |
| `svc.ctl.workflow` | Long-running cases as explicit state machines: deal, diligence, procurement, account | — | ADD | `qip-hq` | L3 | `ctl` |
| `svc.ctl.command` | The command center's backend: dashboards, approvals inbox, the stop switch | `qip-api`, `qip-web`, `frontend/portal` | CONSOLIDATE | `qip-api` | L1 | — |
| `svc.id.principals` | Who is acting: owner, agent, service, and what role they hold | Roles in `qip-api` and `qip-compliance` | IMPROVE | `qip-authority` | L1 | `id` |
| `svc.id.accounts` | The registry and lifecycle of every external account | — | ADD | `qip-registry` | L3 | `id` |
| `svc.id.secrets` | Uses a credential on a caller's behalf without revealing it | `qip_core::secret` file indirection | IMPROVE | `qip-authority` | L3 | `id` |
| `svc.id.mail` | Mailboxes and aliases; inbound mail as a feed | — | ADD | `qip-registry` | L3 | `id` |
| `svc.sec.authority` | The authority kernel: the protected-action list, approvals, spending authority, the stop switch | Gates in `qip-lifecycle`; ceilings in `qip-compliance`; `qip-survival` | CONSOLIDATE | `qip-authority` | none: it grants | `gov` |
| `svc.sec.policy` | Role and attribute decisions for everything that is not protected | `qip-compliance` | KEEP | `qip-authority` | L1 | `gov` |
| `svc.sec.guard` | Treats every outside byte as hostile: injection, poisoning, provenance | `qip-web-trust`, `qip-compliance` | IMPROVE | existing | L3 | `data` |

### Data and knowledge

| Service | Purpose | Exists | Verdict | Pkg A | Max level | Schema |
|---|---|---|---|---|---|---|
| `svc.data.catalog` | Sources and their committed licence records | `qip-data-finder` | KEEP | existing | L3 | `data` |
| `svc.data.ingest` | Connectors and custom feeds | `qip-ingest-fabric`, `qip-market-ingestion`, `qip-chain` | KEEP | existing | L3 | `data` |
| `svc.data.documents` | Parse, extract, reconcile and cite a document | — | ADD | `qip-ingest-fabric` | L3 | `data` |
| `svc.data.quality` | Promotes data through the nine layers or quarantines it | Validation inside the ingestion crates | IMPROVE | existing | L3 | `data` |
| `svc.data.store` | PostgreSQL, object storage, Parquet | `qip-storage`, `qip-mesh` | IMPROVE | `qip-storage` | L1 | all |
| `svc.data.voi` | What each source cost and which decisions it changed | — | ADD | `qip-registry` | L2 | `data` |
| `svc.data.procure` | A procurement case from need to renewal | — | ADD | `qip-registry` | L3, purchase is L5 | `data` |
| `svc.know.graph` | Entities, relations and their validity in time | `qip-world-model`, `qip-entity-resolution` | IMPROVE | existing | L3 | `know` |
| `svc.know.memory` | The ten memory types and hybrid retrieval | Four memories described in v14.0, partly in `qip-agents` | ADD | `qip-world-model` | L3 | `know` |

### Research, intelligence and simulation

| Service | Purpose | Exists | Verdict | Pkg A | Max level | Schema |
|---|---|---|---|---|---|---|
| `svc.res.lab` | Hypotheses, experiments and the trial ledger | `qip-lifecycle`, `qip-evidence`, `qip-expansion` | KEEP | existing | L2 | `res` |
| `svc.res.radar` | Technology discovery and the radar | — | ADD | `qip-hq` | L2 | `res` |
| `svc.res.sandbox` | Runs an analysis in a container with no credentials and no network, and returns evidence | — | ADD by ADR | `research/` | L2 | `res` |
| `svc.ai.training` | Fits and shrinks models | `qip-training` | DEFER | — | L2 | `ai` |
| `svc.ai.gateway` | One door to every model: routing, budgets, caching, failover, records | `qip-frontier-ai`, `qip-cost-router`, `qip-language-providers`, `qip-ai` | KEEP | existing | L3 | `ai` |
| `svc.ai.agents` | The agent runtime and roster | `qip-agents`, `qip-investment-agents` | IMPROVE | existing | L3 | `ai` |
| `svc.ai.evals` | Evaluation sets, the model registry, promotion and retirement | Scoring in `qip-prediction`; gates in `qip-lifecycle` | IMPROVE | existing | L3 | `ai` |
| `svc.sim.twin` | Twins and scenario simulation | `qip-twin`, `qip-simulation-engine` | KEEP | existing | L2 | `sim` |
| `svc.sim.backtest` | Backtests with costs and bias controls | `qip-simulation-engine`, `qip-quant`, `qip-strategy` | KEEP | existing | L2 | `sim` |
| `svc.qnt.lab` | Quantum experiments, each with its classical baseline | `qip-quantum`, `qip-quantum-profit` | DEFER | existing | L2 | `res` |

### Markets and money

| Service | Purpose | Exists | Verdict | Pkg A | Max level | Schema |
|---|---|---|---|---|---|---|
| `svc.fin.strategies` | The strategy factory | `qip-evolution`, `qip-strategy`, `qip-quant`, `qip-opportunity-engine`, `qip-reasoning-engine`, `qip-prediction` | KEEP | existing | L2 | `fin` |
| `svc.fin.portfolio` | Construction and sizing | `qip-portfolio-engine`, `qip-optimization-engine`, `qip-portfolio` | KEEP | existing | L2 | `fin` |
| `svc.fin.paper` | Simulated execution and reconciliation | `qip-execution-engine`, `qip-brokers`, `qip-routing`, `qip-orderbook` | KEEP | existing | L3, simulated only | `fin` |
| `svc.fin.advisory` | Writes a trade ticket for the owner to place by hand, and records what the owner reports | — | ADD, gated by `OD-08` | `qip-enterprise` | L2 to draft; placing is the owner's act | `fin` |
| `svc.risk.market` | Market limits checked before an order object exists | `qip-risk`, `qip-risk-engine`, `qip-survival` | KEEP | existing | tightens alone, never loosens | `risk` |
| `svc.risk.enterprise` | Liquidity, leverage, concentration and covenant headroom across every pool | — | ADD | `qip-enterprise` | tightens alone, never loosens | `risk` |
| `svc.risk.challenge` | Argues against every material decision and records the argument | Gates in `qip-lifecycle` | ADD | `qip-lifecycle` | L2 | `risk` |
| `svc.acct.ledger` | The books: double entry, real and simulated money as different types | `qip-ledgerd`, `qip-portfolio`, `qip-treasury`, `qip-desk-ship`, `qip-financial`; the close, tax and cost rules of `qip-money-engine` are connected here (`BL-023`), and its own ledger is not | KEEP | existing | L3, real entries need Door 2 | `acct` |
| `svc.acct.capital` | The eight capital pools and the rule that moves money between them | `qip-capital`, `qip-capital-fabric`; the daily report of `qip-daily-mandate`, whose quota ends with `OD-20` | IMPROVE | `qip-enterprise` | L2 to propose; a move is L5 | `acct` |
| `svc.acct.finops` | Cost by cause and budgets that stop work | Cost records in `qip-cost-router` | IMPROVE | `qip-hq` | L3 | `acct` |

### Acquisitions and owned companies

| Service | Purpose | Exists | Verdict | Pkg A | Max level | Schema |
|---|---|---|---|---|---|---|
| `svc.acq.sourcing` | Takes in opportunities from lawful channels; removes duplicates | — | ADD | `qip-private-markets` | L3 | `acq` |
| `svc.acq.screening` | Applies the criteria and the red flags; scores and explains | — | ADD | `qip-private-markets` | L3 | `acq` |
| `svc.acq.valuation` | Normalizes earnings; values by twelve methods; states the maximum sustainable price | One of the twelve: the price the debt can carry, in `qip-private-markets` | IMPROVE | `qip-private-markets` | L2 | `acq` |
| `svc.acq.diligence` | The work plan, request lists, the data-room index and the findings register | — | ADD | `qip-private-markets` | L2 | `acq` |
| `svc.acq.financing` | Builds capital stacks; computes coverage and covenants; applies lender rules; stresses | Coverage, a fee schedule with a last valid day and six bad cases, in `qip-private-markets` | IMPROVE | `qip-private-markets` | L2 | `acq` |
| `svc.acq.structuring` | Models price mechanics, protections and negotiation ranges | — | ADD | `qip-private-markets` | L2 | `acq` |
| `svc.acq.relationships` | The registry of brokers, sellers, lenders, investors and advisers; drafts, never sends | — | ADD | `qip-registry` | L2 to draft; contact is L5 | `acq` |
| `svc.acq.pipeline` | The deal state machine and the investment memo | — | ADD | `qip-private-markets` | L3; an offer is L5 | `acq` |
| `svc.ops.company` | The operating system of an owned company: indicators, cadence, covenants | — | ADD | `qip-enterprise` | L2 | `ops` |
| `svc.ops.transformation` | Value-creation initiatives with a baseline, an owner and a measured result | — | ADD | `qip-enterprise` | L2 | `ops` |
| `svc.ops.holdco` | Entities, consolidation, intercompany and shared services | — | ADD | `qip-enterprise` | L2 | `ops` |
| `svc.ops.funds` | Evaluates funds as a limited partner; tracks commitments and calls | — | ADD | `qip-enterprise` | L2 | `ops` |
| `svc.ops.ventures` | Build, buy, partner, invest, license or reject; revenue lines with kill rules | Route records proposed in v14.0 section 58.5 | ADD | `qip-enterprise` | L2 | `ops` |

### Engineering and observability

| Service | Purpose | Exists | Verdict | Pkg A | Max level | Schema |
|---|---|---|---|---|---|---|
| `svc.eng.factory` | Change requests, canary and release. It never holds the judge | `qip-release-assurance`, the fleet of ADR 0102, CI | IMPROVE | CI and `qip-cli` | L3; material change is L4 | `eng` |
| `svc.eng.healing` | Detects, diagnoses and repairs inside a runbook | Fault detection and fixed runbook actions | IMPROVE | `qip-hq` | L3 | `eng` |
| `svc.eng.quality` | The judge, under its own identity: tests, planted faults and independent verification | 13,291 test functions; manual mutation procedure | KEEP | CI | L3 | `eng` |
| `svc.obs.telemetry` | Traces, metrics and logs | `qip-observability`, `qip-telemetry-drain` | KEEP | existing | L1 | `obs` |
| `svc.obs.audit` | The hash-chained record of every decision and action | `qip-events`, `qip-streaming`, `qip-fabricd` | KEEP | existing | append only | `obs` |
| `svc.obs.slo` | Objectives, error budgets and alerts | SLO types in `qip-observability` | IMPROVE | `qip-hq` | L3 | `obs` |

## 4. The four proposed crates

Every name below is proposed, not present. Each needs the ADR named in
[101](101-Architecture-Decisions.md) before a line is written.

| Crate | Group | Holds | Why it is its own crate | Rough size [E] |
|---|---|---|---|---|
| `qip-authority` | `libs` | `svc.sec.authority`, `svc.sec.policy`, `svc.id.principals`, `svc.id.secrets` | It must be small enough to read in a day (v14.0 targets under 5,000 lines), owned by the owner alone in `CODEOWNERS`, and linked by everything that acts | Under 5,000 lines |
| `qip-registry` | `services` | `svc.id.accounts`, `svc.id.mail`, `svc.acq.relationships`, `svc.data.procure`, `svc.data.voi` | Everything that describes an outside party lives in one place with one set of privacy rules | 6,000 to 10,000 |
| `qip-enterprise` | `services` | The five `svc.ops.*` services, `svc.risk.enterprise`, `svc.acct.capital` additions, `svc.fin.advisory` | The owned-company domain and the enterprise view of money | 10,000 to 20,000 |
| `qip-hq` | `apps` | The Version A composition root; hosts `svc.ctl.scheduler`, `svc.ctl.workflow`, `svc.res.radar`, `svc.eng.healing`, `svc.acct.finops`, `svc.obs.slo` | A root whose dependency list is short enough to assert in a test, so "lean" is structural and not a promise | 3,000 to 6,000 |

An earlier draft proposed a fifth, for the seven `svc.acq.*` services other
than relationships. The first review's valuation
screen merged as `qip-private-markets` on the same day, and the plan of record
puts acquisition and its financing there, so the seven go into that crate and
no second one is proposed. One domain, deterministic arithmetic, no input or
output of its own: the reasons are the same. It would grow by 15,000 to 25,000
lines [E].

The size column is the reviewer's estimate from the scope of each document in
this set. It exists to make one point: the whole new mission is planned at
roughly 40,000 to 65,000 lines, that growth included, which is under 5% of the
1,413,248 lines the workspace already has [V].

## 5. Rules every service obeys

1. **One owner of a fact.** A service owns its schema. No other service
   writes it. A second copy of a fact the event log already holds is a defect
   (`.claude/rules/architecture/00-boundaries.md`).
2. **Money is `Decimal`.** Statistics may be floating point, and the crossing
   point is stated where it happens (`.claude/rules/domains/core-rust.md`).
3. **Real and simulated money are different types.** One can never be added
   to the other (v14.0 section 58.5).
4. **Refuse, do not clamp.** An invalid input is an error that names what to
   do instead.
5. **No service reads the environment.** Configuration is read in the
   composition root.
6. **A model never decides a deterministic check.** Coverage, limits,
   balances and eligibility rules are arithmetic.
7. **Every outside byte passes `svc.sec.guard` and carries provenance.**
8. **Every action is requested at a level.** The authority kernel grants or
   refuses; an agent cannot raise its own level.

## 6. Failure handling by plane

| If this plane stops | The rest | Recovery |
|---|---|---|
| Data | Continues on the last promoted layer; freshness alarms fire; no new decisions on stale inputs past their stated age | Replay from the raw layer |
| Inference | Deterministic services continue; model-assisted steps queue | Failover inside the gateway; then wait |
| Acquisition research | Nothing else is affected | Restart; cases resume from their recorded state |
| Financial execution, simulated | Paper trading pauses; the books are unaffected | Reconcile, then resume |
| Independent risk | **New risk stops everywhere** (v14.0 section 66.2) | Restore, re-run limits on the whole book, then lift the stop |
| Accounting | **Everything that books stops** | Restore from the hash chain; verify the chain before resuming |
| Security: authority | **Every action above L1 stops** | The owner restores it; nothing self-heals this service |
| Observability | Work continues for a bounded time, then stops: a process nothing can see is not operated | Restore the drain |
| Control | Scheduled work stops; nothing is lost | Restart; missed runs are recorded as missed, never silently skipped |

## 7. Validation

- `bp4.py check` refuses any `qip-…` name in this set that is neither an
  existing crate nor declared in section 4, and counts the proposed ones.
- The lean closure is to be held by an acceptance test once `qip-hq` exists:
  the crates it links are an allow-list, in the manner of `lane_placement.rs`.
- Two points stay open, indexed in [113](113-Open-Questions.md):

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-05 | Is `svc.sec.authority` extracted from the existing gates in the capital, treasury and governance crates, or written fresh and the old gates pointed at it? Extraction keeps tested behaviour; a fresh kernel is easier to keep under 5,000 lines | The solution-architect session that writes the ADR for `qip-authority` | Phase 2 |
| Q-06 | Which is the one operator interface: the server-rendered `qip-web` or the portal? Two interfaces for one operator drift | Owner, on a recommendation in [95](95-Mobile-Command-Center.md) | Phase 1 |
