# Blueprint v4: independent review, redesign and expansion

**Status: advice, dated 2026-12-30. The owner rejected its change of purpose on the same day** ([owner decisions](../blueprint/owner-decisions-2026-12-30.md)). What was taken from it is listed in v14.0 §75; the rest is kept as a record. Nothing here is in force. The architecture of record remains the accepted
decision records and [the existing blueprints](../blueprint/README.md), which this review did not change. The name
follows the request; the newest earlier blueprint is v14.0, and this set builds on it.

Short of time? Read [the mobile summary](mobile-summary.md), then [the master page](116-Master-Blueprint.md).

| Working file | Holds |
|---|---|
| [mobile-summary.md](mobile-summary.md) | The 26 points asked for |
| [audit-progress.md](audit-progress.md) | What was done, checked and not checked |
| [decision-register.md](decision-register.md) | Proposals waiting for the owner |
| [requirements-matrix.md](requirements-matrix.md) | Every line of the brief and where it is answered (generated) |
| [next-session.md](next-session.md) | Handoff and the next prompt |
| [source-brief.txt](source-brief.txt) | The brief, word for word |
| `tools/` | `deal_model.py`, `opex.py`, `scorecard.py`, `trace.py`: rerun them, do not trust the copies in the text |

## Start here

| Document | Built today |
|---|---|
| 00 [Executive summary](00-Executive-Summary.md) | a trading research system, never deployed |
| 01 [Platform mission](01-Platform-Mission.md) | v14.0 purpose: growth of wealth under five locks |
| 02 [Audit of the existing architecture](02-Existing-Architecture-Audit.md) | this document describes what is built |
| 03 [Gap analysis](03-Gap-Analysis.md) | findings about the current tree |
| 04 [Enterprise architecture](04-Enterprise-Architecture.md) | the trading and research half |
| 05 [Target architecture and three versions](05-Target-Architecture.md) | parts marked in the table |
| 06 [Business capabilities](06-Business-Capabilities.md) | see the map |

## Intelligence

| Document | Built today |
|---|---|
| 07 [Intelligence architecture](07-Intelligence-Architecture.md) | parts, see the status column |
| 08 [Metacognition](08-Metacognition.md) | Brier scoring and a self-model exist; they score synthetic prices |
| 09 [Causal intelligence](09-Causal-Intelligence.md) | two separate engines exist and are not connected |
| 10 [Counterfactual intelligence](10-Counterfactual-Intelligence.md) | trade alternatives only, in `qip-twin` |
| 11 [World models](11-World-Models.md) | in-process market world model |
| 12 [Strategic intelligence](12-Strategic-Intelligence.md) | nothing beyond written plans |
| 13 [Collective and swarm intelligence](13-Collective-Intelligence.md) | panel of rule-based agents in `qip-agents` |

## Data, accounts and knowledge

| Document | Built today |
|---|---|
| 14 [Global data intelligence](14-Global-Data-Intelligence.md) | 8 catalogued sources, 1 real by default; 7 connectors |
| 15 [Data discovery](15-Data-Discovery.md) | off by default; assesses a committed list only |
| 16 [Data procurement](16-Data-Procurement.md) | licence gate exists; no buying |
| 17 [Account management](17-Account-Management.md) | venue and source registrations only |
| 18 [Email management](18-Email-Management.md) | outbound draft outbox only |
| 19 [Identity architecture](19-Identity-Architecture.md) | portal sign-in through Identity Platform and an access proxy; the API uses fixed bearer tokens with roles |
| 20 [Secrets management](20-Secrets-Management.md) | file-based secrets, Secret Manager design, no key downloads, secret scan |
| 21 [Custom data feed engine](21-Custom-Data-Feeds.md) | seven hand-written connectors in Rust |
| 22 [Value of information](22-Value-of-Information.md) | a heuristic score in the curriculum code |
| 23 [Data architecture](23-Data-Architecture.md) | event log, bitemporal records, many storage adapters |
| 24 [Data governance](24-Data-Governance.md) | licence gate, secret scan, retention bounds |
| 25 [Knowledge graph](25-Knowledge-Graph.md) | in-process graph; no store |
| 26 [Institutional memory](26-Institutional-Memory.md) | event log, decision records, handoff notes |

## Agents, models, learning

| Document | Built today |
|---|---|
| 27 [Agent organization](27-Agent-Organization.md) | 31 manifests, 30 assembled; rules in Rust and templates, ten or so may use the model gate, which is off |
| 28 [Agent orchestration](28-Agent-Orchestration.md) | in-process runtime with manifests, budgets and one model gate, off by default |
| 29 [Decision intelligence](29-Decision-Intelligence.md) | decision records exist for trades |
| 30 [Advanced AI](30-Advanced-AI.md) | statistical models and a boosted-stump learner; one hosted language model adapter, off by default |
| 31 [Model routing](31-Model-Routing.md) | cost router with rungs, one hosted adapter behind one gate, off by default; a separate development gateway |
| 32 [Continuous learning](32-Continuous-Learning.md) | test-then-train, drift detection, champion and challenger; data mostly synthetic |
| 33 [Scientific discovery](33-Scientific-Discovery.md) | hypothesis registry, trial ledger, deflated Sharpe ratio; two copies of the ledger |
| 34 [Digital twins and simulation](34-Digital-Twins.md) | market twin in `qip-twin`; a 337-line business twin called only by a test |
| 35 [Mathematical intelligence](35-Mathematical-Intelligence.md) | in-tree statistics, regressions, hidden Markov model, annealing |
| 36 [Quantum architecture](36-Quantum-Architecture.md) | QAOA on a statevector simulator to 24 qubits, annealing, classical baselines; vendor client never constructed |

## Investing, risk and books

| Document | Built today |
|---|---|
| 37 [Strategy factory](37-Strategy-Factory.md) | built, wired, seven gate stages; synthetic prices by default |
| 38 [Backtesting](38-Backtesting.md) | event-driven backtester, bitemporal guard, deflated Sharpe ratio |
| 39 [Paper trading](39-Paper-Trading.md) | simulated broker and exchange, reconciliation, paper ceiling enforced in several places |
| 40 [Portfolio management](40-Portfolio-Management.md) | paper positions and strategy allocation |
| 41 [Capital management](41-Capital-Management.md) | paper capital only |
| 42 [Financial risk engine](42-Financial-Risk.md) | 24 limit kinds, six autonomy levels, kill switch, expected shortfall that can fire; trading only |
| 43 [Financial execution](43-Financial-Execution.md) | simulated broker and exchange; no named broker for orders |
| 44 [Financial accounting](44-Financial-Accounting.md) | double entry per currency in `qip-ledgerd`; no legal entity, no chart of accounts, no close |

## Buying a company

| Document | Built today |
|---|---|
| 45 [Private equity architecture](45-Private-Equity-Architecture.md) | nothing |
| 46 [Business acquisition engine](46-Business-Acquisition-Engine.md) | nothing |
| 47 [Deal origination and screening](47-Deal-Origination.md) | nothing |
| 48 [Business discovery](48-Business-Discovery.md) | nothing |
| 49 [Business valuation](49-Business-Valuation.md) | credit and covenant types for issuers; a reference model ships with this set |
| 50 [Financial due diligence](50-Financial-Due-Diligence.md) | nothing |
| 51 [Commercial due diligence](51-Commercial-Due-Diligence.md) | nothing |
| 52 [Operational due diligence](52-Operational-Due-Diligence.md) | nothing |
| 53 [Technology due diligence](53-Technology-Due-Diligence.md) | nothing for targets; the repository's own scanners are reusable |
| 54 [Legal and regulatory due diligence](54-Legal-Due-Diligence.md) | nothing |
| 55 [Acquisition financing](55-Acquisition-Financing.md) | covenant types for issuers (`qip-financial`); a reference model ships with this set |
| 56 [Lender discovery](56-Lender-Discovery.md) | nothing |
| 57 [Investor discovery](57-Investor-Discovery.md) | nothing |
| 58 [Transaction structuring](58-Transaction-Structuring.md) | nothing |
| 59 [Negotiation support](59-Negotiation-Intelligence.md) | nothing |

## Owning, growing, selling

| Document | Built today |
|---|---|
| 60 [Business transformation](60-Business-Transformation.md) | nothing |
| 61 [Post-acquisition planning](61-Post-Acquisition-Planning.md) | nothing |
| 62 [Portfolio company operations](62-Portfolio-Company-Operations.md) | nothing; multi-entity books do not exist in the tree |
| 63 [Business scaling and entrepreneurial intelligence](63-Business-Scaling.md) | nothing |
| 64 [Mergers and combinations](64-Mergers-and-Acquisitions.md) | nothing |
| 65 [Roll-up strategies](65-Roll-Up-Strategies.md) | nothing |
| 66 [Private equity fund investing](66-Private-Equity-Fund-Investing.md) | fund-commitment types exist in `qip-financial` for research; no fund evaluation tool |
| 67 [Holding company management](67-Holding-Company-Management.md) | nothing |
| 68 [Exit strategies](68-Exit-Strategies.md) | nothing |
| 69 [Capital recycling](69-Capital-Recycling.md) | nothing |

## Revenue and capital

| Document | Built today |
|---|---|
| 70 [Business creation, build against buy](70-Business-Creation.md) | partial: a paper product-resale simulation exists in the kernel |
| 71 [Revenue generation](71-Revenue-Generation.md) | partial: draft outbox only |
| 72 [Enterprise capital allocation](72-Enterprise-Capital-Allocation.md) | strategy and regional cell allocator only, in `qip-capital` |
| 73 [Opportunity cost and doing nothing](73-Opportunity-Cost.md) | a stand-aside option exists in trade reasoning |

## Engineering and evolution

| Document | Built today |
|---|---|
| 74 [Capability expansion](74-Capability-Expansion.md) | requirement register with 1,584 rows |
| 75 [Autonomous evolution](75-Autonomous-Evolution.md) | development guard, evidence rule; no self-change in the product |
| 76 [Autonomous engineering](76-Autonomous-Engineering.md) | coding agents in cloud sessions, 13 roles, 20 skills, seven required checks |
| 77 [Autonomous bug repair](77-Autonomous-Bug-Repair.md) | CI repair skill, incident skill, manual rollback |
| 78 [Autonomous feature development](78-Autonomous-Feature-Development.md) | feature and slice skills in the repository |
| 79 [Technology intelligence](79-Technology-Intelligence.md) | dependency advisories in CI |
| 80 [Architecture optimization](80-Architecture-Optimization.md) | architecture tests refuse some drift |
| 81 [Autonomous testing](81-Autonomous-Testing.md) | large suite, mutation rule, seven required checks |
| 82 [Model evolution](82-Model-Evolution.md) | forecaster registry with champion and challenger |
| 83 [Self-healing](83-Self-Healing.md) | supervisor and restart logic; healing blueprint in v14.0 §55; nothing deployed |
| 84 [Autonomous software life cycle](84-Autonomous-SDLC.md) | branches, seven checks, canary for one service, manual rollback |
| 85 [Independent challenge](85-Independent-Challenge.md) | review roles for code; no challenge of decisions |
| 86 [Autonomy and authorization](86-Autonomy-Authorization.md) | six trading autonomy levels, operator identity on changes |

## Running it

| Document | Built today |
|---|---|
| 87 [Cloud infrastructure](87-Cloud-Infrastructure.md) | 32,198 lines of Terraform for Google Cloud, four environments, never applied |
| 88 [Network architecture](88-Network-Architecture.md) | private network and single egress proxy designed, never applied |
| 89 [Security architecture](89-Security-Architecture.md) | egress design, signed images, scans, allow-list, agent guard; never deployed or attacked |
| 90 [Compliance and governance](90-Compliance-Governance.md) | licence gate, paper boundary, decision records |
| 91 [Observability and reliability](91-Observability-SRE.md) | twelve alert policies in Terraform on metrics marked as not existing |
| 92 [Disaster recovery](92-Disaster-Recovery.md) | six local drills; central plane keeps nothing durable; never restored for real |
| 93 [FinOps and economic management](93-FinOps.md) | cost router and budgets for a paper runtime; no real bill recorded |
| 94 [Development efficiency](94-Development-Efficiency.md) | `CLAUDE.md`, settings, agents, skills, hooks, `scripts/bootstrap-cloud.sh`, `scripts/validate.sh` all exist |
| 95 [Mobile command center](95-Mobile-Command-Center.md) | 75-page portal installable on a phone, kill switch on every page; no inbox, no push |
| 96 [Improvement scheduler](96-Improvement-Scheduler.md) | loops inside the runtimes; scheduled CI jobs |
| 97 [Failure scenarios](97-Failure-Scenarios.md) | a few are covered by tests or drills in the trading half |
| 98 [Performance metrics](98-Performance-Metrics.md) | latency and strategy measures only |

## Reference and plan

| Document | Built today |
|---|---|
| 99 [Architecture scorecard](99-Architecture-Scorecard.md) | n/a |
| 100 [Technology selection](100-Technology-Selection.md) | see each row |
| 101 [Architecture decisions](101-Architecture-Decisions.md) | 335 accepted or proposed records in `docs/adr` |
| 102 [Service catalog](102-Service-Catalog.md) | existing services exist; new ones marked |
| 103 [API contracts](103-API-Contracts.md) | 67 routes with a generated OpenAPI 3.1 document, without response bodies |
| 104 [Event schemas](104-Event-Schemas.md) | hash-chained envelopes for trading events |
| 105 [Database design](105-Database-Design.md) | adapters for many stores; no ordinary SQL database in use |
| 106 [Repository structure](106-Repository-Structure.md) | one repository, 78 manifests |
| 107 [Implementation roadmap](107-Implementation-Roadmap.md) | phase 0 is this review |
| 108 [Prioritized backlog](108-Prioritized-Backlog.md) | nothing started |
| 109 [Testing strategy](109-Testing-Strategy.md) | house rules exist and stay |
| 110 [Readiness to operate](110-Production-Readiness.md) | not ready; nothing deployed |
| 111 [Requirements traceability](111-Requirements-Traceability.md) | generated matrix and this summary |
| 112 [Research and references](112-Research-References.md) | n/a |
| 113 [Open questions](113-Open-Questions.md) | n/a |
| 114 [Architecture diagrams](114-Architecture-Diagrams.md) | n/a |
| 115 [Executive recommendations and the forty questions](115-Executive-Recommendations.md) | n/a |
| 116 [Master blueprint v4](116-Master-Blueprint.md) | see [document 02](02-Existing-Architecture-Audit.md) |

## Whose view was taken where

One reviewer wrote this set. The brief asks for the view of many roles. They were used as sets of questions, not as
independent people, and no licensed professional took part.

| Roles | Questions answered mainly in |
|---|---|
| Chief Executive Officer, Chief Operating Officer, Portfolio Operations Director, Business Transformation Director | 01, 60 to 63, 115 |
| Chief Technology Officer, Principal Enterprise Architect, Principal Software Architect, Principal Platform Engineer | 02, 04, 05, 100 to 106 |
| Chief Artificial Intelligence Officer, Principal Machine Learning Engineer, Chief Research Scientist | 07 to 13, 27 to 33, 82 |
| Chief Data Officer, Principal Data Engineer | 14 to 16, 21 to 26 |
| Chief Quantum Computing Scientist | 36 |
| Chief Investment Officer, Principal Quantitative Researcher | 35, 37 to 40, 72 |
| Chief Financial Officer, Chief Risk Officer | 41 to 44, 93, 97 |
| Chief Information Security Officer | 19, 20, 88, 89 |
| Private Equity Managing Partner, Investment Banking Managing Director, Mergers and Acquisitions Director, Corporate Development Director, Business Acquisition Specialist | 45 to 54, 58, 59, 64, 65 |
| Commercial Lending Specialist, Capital Markets Specialist, Venture Capital Partner | 55 to 57, 66 |
| Principal Site Reliability Engineer | 83, 91, 92 |
| Independent Technical Auditor | 02, 03, 85, 99, 110 |
