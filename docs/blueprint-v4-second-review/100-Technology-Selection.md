# 100 — Technology Selection

One verdict for every technology the brief names, and for the ones the review
adds. Other documents cite a row here; they do not re-decide. Vocabulary
(`ADOPT`, `TRIAL`, `ASSESS`, `HOLD`, `RETIRE`, `KEEP`) is defined in the
[README](README.md).

## 1. Verdict

- This document gives 163 verdicts, counting a technology once for each
  section of the brief that names it and including the review's additions.
  **46 are adopt, keep or improve, 17 are trial, 36 are assess and 64 are
  hold.** A "hold" is not a judgement
  that the technology is poor. It means this platform, at this size, has no
  measured need that the simpler thing in the last column does not already
  meet.
- **The repository's instinct runs the other way from the brief's.** The brief
  lists platforms to evaluate; the workspace has spent two years writing its
  own HTTP stack, storage engine, broker, numerics and quantum simulator
  ([02](02-Existing-Architecture-Audit.md)). Both are ways of acquiring
  machinery ahead of need. The selection rule below is meant to stop both.
- **Three additions matter more than any item on the brief's list**: a
  relational database for the new domains (PostgreSQL), a governed research
  sandbox for the scientific Python libraries the brief asks about, and
  hardware-backed owner approval for protected actions. Each needs an ADR
  ([101](101-Architecture-Decisions.md)).
- **One item is refused on evidence**: LiteLLM, compromised on the package
  index twice in 2026 (`R-24` in [112](112-Research-References.md)), where an
  in-tree gateway already exists.

## 2. The selection rule

A technology is adopted only when all six hold. The questions are in the
order that eliminates most candidates soonest.

```mermaid
flowchart TD
    N["A named need with a number"] --> Q1{"Does something already in the tree meet it"}
    Q1 -->|yes| K["KEEP what exists, HOLD the candidate"]
    Q1 -->|no| Q2{"Can one person operate it"}
    Q2 -->|no| H["HOLD until Version C"]
    Q2 -->|yes| Q3{"Licence, supply chain and data terms acceptable"}
    Q3 -->|no| H2["HOLD, record why"]
    Q3 -->|yes| Q4{"Does it decide, book or authorize"}
    Q4 -->|yes| A1["Rust, allow-list, ADR per ADR 0109"]
    Q4 -->|no| A2["Research sandbox or infrastructure"]
    A1 --> T["TRIAL with a budget, a metric and an end date"]
    A2 --> T
    T --> M{"Metric met inside the budget"}
    M -->|yes| AD["ADOPT"]
    M -->|no| R["RETIRE, record the lesson"]
```

| # | Test | What fails it |
|---|---|---|
| 1 | A need with a number | "We might need it"; a capability with no user |
| 2 | Nothing in the tree already meets it | A second engine beside a working one |
| 3 | One person can operate it | A cluster, a control plane, a JVM estate |
| 4 | Licence, supply chain, data terms | A source-available licence that forbids the use; a compromised package; terms that forbid automation |
| 5 | The right zone | Anything that decides, books or authorizes stays in Rust behind the allow-list; analysis may live in the sandbox |
| 6 | Reversible | A choice that cannot be undone without a migration is taken last |

Licence notes below are the reviewer's general knowledge, class **[A]**. They
are re-read at adoption, which is step 4 of the discovery process in
[79](79-Technology-Intelligence.md). No price is quoted in this document.

## 3. Identity and secrets (brief section 6)

| Technology | Verdict | Used in | Why, for this platform | What is used instead |
|---|---|---|---|---|
| HashiCorp Vault | HOLD | — | Dynamic secrets and a seal to operate for one person; source-available licence [A] | Google Secret Manager |
| OpenBao | ASSESS | C | Open fork of the above [A]; a candidate only if secrets must leave the cloud provider | Google Secret Manager |
| Azure Key Vault | HOLD | — | No Azure estate exists | — |
| AWS Secrets Manager | HOLD | — | No AWS estate exists | — |
| Google Secret Manager | ADOPT | A B C | Already the design: secrets reach a process as files (ADR 0024); keyless from a workload identity | — |
| Keycloak | HOLD | C | An identity provider for many people. There is one owner | Sign-in through an existing provider and an identity-aware proxy |
| Workload identity | KEEP | A B C | In place: federation only, no downloaded keys (`.claude/rules/01-security-and-safety.md`) | — |
| OAuth | ADOPT | A B C | Delegated, scoped, revocable access to accounts the owner already has (mail, accounting) | — |
| OIDC | KEEP | A B C | In place for CI federation; the owner's sign-in uses the same standard | — |
| Passkeys and hardware keys (added) | ADOPT | A B C | A protected action needs an approval the system cannot forge. v14.0 already names the owner's hardware key | — |

## 4. Data feeds (brief section 7)

| Technology | Verdict | Used in | Why, for this platform | What is used instead |
|---|---|---|---|---|
| Scrapy | HOLD | — | A crawling framework for a platform whose legal posture forbids most crawling (`R-21`, `R-22`) | The governed scraper in `scripts/scraper/` for permitted pages |
| Playwright | TRIAL | A B | Already installed for interface tests. Renders a page only where the terms allow and no interface exists; never to defeat a check | — |
| Crawlee | HOLD | — | Overlaps the two rows above | — |
| Airbyte | HOLD | — | A platform of many containers for a handful of sources [A] | Typed connectors |
| dlt | ASSESS | B | A small library for pulling an owned company's systems into files and tables; sandbox only | Typed connectors |
| Apache NiFi | HOLD | — | A flow platform on the JVM; far beyond the workload | — |
| Custom feed development | ADOPT | A B C | Small typed connectors in `qip-ingest-fabric`, `qip-market-ingestion` and `qip-data-finder`, each behind a committed licence record (ADR 0157) | — |
| Inbound mail as a feed (added) | ADOPT | A | Marketplace alerts and broker lists arrive by mail to an address the owner controls. It is the one lawful listing channel that needs no scraping | — |

## 5. Data and processing (brief section 9)

| Technology | Verdict | Used in | Why, for this platform | What is used instead |
|---|---|---|---|---|
| Kafka | HOLD | C | No measured throughput needs a log cluster | A transactional outbox table and the hash-chained journal |
| Redpanda | HOLD | C | Same need, same answer; source-available licence [A] | As above |
| Flink | HOLD | — | Stream processing at a scale that is not present | Scheduled jobs |
| Spark | HOLD | — | Batch at a scale that is not present | DuckDB on one machine |
| Iceberg | ASSESS | C | A table format earns its place when several engines write one lake | Parquet files and a manifest table |
| Delta Lake | HOLD | — | At most one table format; Iceberg is the candidate | — |
| PostgreSQL | ADOPT | A B C | The system of record for accounts, deals, valuations, financing, companies and approvals. The workspace has no relational store today (`qip-storage` module documentation), and that is a decision, not an oversight: ADR 0113 and ADR 0707 refuse a PostgreSQL client. ADOPT here recommends superseding them for the new domains (`OD-19`) | The journal with projections, if the owner declines |
| TimescaleDB | ASSESS | B | Only if time series inside PostgreSQL become a measured problem [A] | Partitioned tables |
| ClickHouse | ASSESS | C | When analytics outgrow one machine | DuckDB |
| DuckDB | ADOPT | A B C | Embedded analytics over Parquet with no server; sandbox and scheduled reports | — |
| Redis | HOLD | — | An in-tree client exists. Version A needs no cache | Process memory and PostgreSQL |
| Object storage | KEEP | A B C | Immutable raw layer, archives, backups; the adapter exists | — |
| Airflow | HOLD | — | A scheduler heavier than the schedule | Timers and a job table |
| Dagster | ASSESS | B | When scheduled data assets pass about thirty [E] and lineage between them is the daily question | Timers and a job table |
| Temporal | ASSESS | B C | Durable workflows with human waits fit diligence and closing. Version A models them as explicit state machines, which are cheaper and already auditable | State machines in PostgreSQL |
| dbt | ASSESS | B | When there are enough analytical models to version and test | SQL files with assertions |
| OpenMetadata | HOLD | — | A metadata platform for a large estate | The source catalogue and a dataset table |
| DataHub | HOLD | — | Same | As above |
| Great Expectations | HOLD | — | Validation is typed checks at ingestion plus SQL assertions | As stated |
| Parquet (added) | ADOPT | A B C | The file format of every layer after raw | — |

## 6. Knowledge and retrieval (brief section 10)

| Technology | Verdict | Used in | Why, for this platform | What is used instead |
|---|---|---|---|---|
| Neo4j | HOLD | — | A second database to run and license for a graph of thousands to low millions of edges [E] | Entity and edge tables |
| Memgraph | HOLD | — | Same; source-available licence [A] | As above |
| PostgreSQL | ADOPT | A B C | Entities, edges with validity intervals, recursive queries | — |
| pgvector | ADOPT | A B | Embeddings stored beside the rows they describe; one database to back up and restore | — |
| Qdrant | ASSESS | C | When vector search misses a stated latency target at measured volume | pgvector |
| Milvus | HOLD | — | A distributed vector database; beyond any foreseeable need here | — |
| Hybrid retrieval | ADOPT | A B C | Full-text, vector and metadata filters fused by rank; the default reader | — |
| Graph retrieval | TRIAL | B | Entity-anchored multi-hop questions (who lends to, brokers for, owns). Kept only if it beats hybrid retrieval on a fixed question set | Hybrid retrieval |
| Retrieval-augmented generation | ADOPT | A B C | Every generated claim cites a document and a span, or it is not shown | — |

## 7. Artificial intelligence approaches (brief section 12)

The brief asks that each advanced approach be compared with a simpler, cheaper
one. The last column is that comparison, and it is the default until the
advanced approach beats it on a recorded test.

| Approach | Verdict | Why, for this platform | Simpler baseline it must beat |
|---|---|---|---|
| Foundation models | ADOPT | Rented, through the gateway, for reading, extraction, drafting and analysis | A rule or a regular expression, where the input is regular |
| Open-source models | TRIAL | Through the existing hosted adapter, for bulk and private work | The hosted small tier at its published price (`R-25`) |
| Self-hosted models | HOLD | A fixed cost for hardware against a variable cost per token; no volume or privacy case is measured | Rented inference |
| Small language models | ADOPT | Classification, routing and field extraction at volume | Keyword rules |
| Mixture-of-experts | HOLD | An internal property of models that are rented, not something to build | Model routing ([31](31-Model-Routing.md)) |
| Financial language models | ASSESS | Domain-tuned models are worth a test on the platform's own tasks | A general model with a careful prompt |
| Specialized domain models | ASSESS | Same test | As above |
| Graph neural networks | HOLD | Neither the graph size nor the label count supports one | Graph features in a regression or boosted trees |
| Transformers | ADOPT as rented, HOLD to train | Training from scratch has no case | — |
| Statistical forecasting | ADOPT | The baseline every forecast is scored against; the numerics exist in-tree | The naive forecast (last value, seasonal mean) |
| Multimodal AI | TRIAL | Scanned statements, tables in documents, photographs of premises in diligence | Text extraction then deterministic reconciliation |
| Neuro-symbolic AI | TRIAL | The pattern already used: a model proposes, a typed checker or solver refuses what it cannot bound | A typed form filled by a person |
| Causal AI | TRIAL | Operational questions in an owned business; explanations of strategy results ([09](09-Causal-Intelligence.md)) | A before-and-after comparison with a stated control |
| World models | IMPROVE existing | `qip-world-model` exists. Learned latent world models are held | The existing bitemporal graph |
| Reinforcement learning | HOLD | Needs a faithful simulator and many episodes; overfits a market simulator | Rules sized by proof ([37](37-Strategy-Factory.md)) |
| Offline reinforcement learning | HOLD | Research only | As above |
| Hierarchical reinforcement learning | HOLD | Research only | As above |
| Multi-agent reinforcement learning | HOLD | Research only | As above |
| Meta-learning | HOLD | No task family large enough | Reusing prompts and procedures that scored well |
| Active learning | TRIAL | The scarce label is the owner's minute. Choose what the owner reviews | Random sampling for review |
| Continual learning | ASSESS | For own weights, later. Until then it means updating memory and calibration, not weights | Periodic re-fit with a frozen comparison copy |
| Evolutionary computation | KEEP, bounded | `qip-evolution` exists. Every candidate is counted in the trial ledger | Grid or random search with the same trial budget |
| Genetic programming | HOLD | A generator of overfitted formulas without strict deflation | The typed strategy grammar that exists |
| Automated machine learning | ASSESS | Tabular baselines in the sandbox | A regularized regression |
| Bayesian inference | ADOPT | Small-data questions: deal outcomes, valuation ranges, calibration | A frequency table with an interval |
| Probabilistic programming | TRIAL | Hierarchical models in the sandbox; results enter as evidence | Closed-form conjugate updates |
| Conformal prediction | ADOPT | Distribution-free intervals for forecasts and for extraction confidence; cheap; fits confidence as arithmetic (ADR 0005) | Reported standard errors |
| Mathematical optimization | ADOPT | Allocation, capital stacks, scheduling | A sorted list and a rule |
| Formal software verification | ASSESS | For the authority kernel's small state machine | Property-based tests |

## 8. Artificial intelligence tools (brief section 12)

| Technology | Verdict | Used in | Why, for this platform | What is used instead |
|---|---|---|---|---|
| Hugging Face | KEEP | A B C | The one hosted provider the platform has (ADR 0037), and the hub for open weights | — |
| PyTorch | ASSESS | sandbox | When a fine-tune is justified by a measured gap | Rented models |
| JAX | HOLD | — | Only as a dependency of a sampler, if that trial is adopted | — |
| vLLM | ASSESS | C | A serving engine if self-hosting is ever justified | Rented inference |
| SGLang | HOLD | — | The same slot as the row above; choose one, then | — |
| Ollama | TRIAL | owner's machine | Local experiments at no marginal cost. Not a server component | — |
| llama.cpp | ASSESS | A | Small quantized models on the Version A machine, if they beat the rented small tier per classified item | Rented small tier |
| Ray | HOLD | — | Distributed compute for a workload that fits one machine | — |
| DeepSpeed | HOLD | — | Large-scale training is not planned | — |
| MLflow | ASSESS | B | If sandbox experiments outgrow the in-tree trial ledger | The trial ledger |
| LiteLLM | HOLD | — | Compromised on the package index twice in 2026 (`R-24`); a gateway exists in `qip-frontier-ai` | The in-tree gateway |
| LangGraph | HOLD | — | Agent graphs are explicit state machines in the existing runtime; a second runtime in another language splits authority | `qip-agents` |
| AutoGen | HOLD | — | Conversational delegation is the pattern [28](28-Agent-Orchestration.md) forbids | `qip-agents` |
| CrewAI | HOLD | — | Same | `qip-agents` |
| Langfuse | ASSESS | B | If prompt, token, cost and verdict records in the event log prove insufficient | The event log and the telemetry drain |
| Arize Phoenix | ASSESS | B | The same slot; choose at most one | As above |
| Structured outputs (added) | ADOPT | A B C | Extraction returns a schema or fails; nothing free-form reaches a table | — |
| Batches and prompt caching (added) | ADOPT | A B C | Half price for work nobody waits on, and cheap re-reads of a stable prefix (`R-26`) | — |

## 9. Mathematics and quantum (brief section 15)

| Technology | Verdict | Used in | Why, for this platform | What is used instead |
|---|---|---|---|---|
| PyMC | TRIAL | sandbox | Hierarchical Bayesian models for small samples | Conjugate updates in-tree |
| Stan | ASSESS | sandbox | The reference sampler, with a heavier toolchain | PyMC |
| NumPyro | ASSESS | sandbox | Faster sampling at the price of another array stack | PyMC |
| DoWhy | TRIAL | sandbox | Identification and refutation as a routine | Hand-written comparisons |
| EconML | ASSESS | sandbox | Heterogeneous effects, when the data volume supports them | Stratified comparisons |
| Optuna | TRIAL | sandbox | Search with a fixed, recorded trial budget | Grid search |
| OR-Tools | TRIAL | B | Integer scheduling and assignment in an owned business; capital allocation with indivisible deals | A ranked list |
| CVXPY | TRIAL | sandbox | Convex prototypes for portfolios and capital stacks | `qip-numerics` |
| DEAP | HOLD | — | The workspace has its own evolution engine | `qip-evolution` |
| pymoo | ASSESS | sandbox | Only when a real decision needs a frontier of trade-offs | A weighted score, weights stated |
| QuantLib | ASSESS | sandbox | Needed only if rate or option instruments enter the book | Amortization arithmetic in-tree |
| LEAN | HOLD | — | A second backtesting engine beside the in-tree simulator | `qip-simulation-engine` |
| vectorbt | ASSESS | sandbox | Fast screening of ideas before the in-tree backtester | A spreadsheet-sized test |
| IBM Quantum | ASSESS | C | Only through the entry test of v14.0 section 56.3 | The classical baseline (ADR 0006) |
| Amazon Braket | HOLD | — | Needs an estate that does not exist | — |
| Azure Quantum | HOLD | — | Same | — |
| D-Wave | HOLD | — | The published benchmark leaves little room (`R-28`) | A classical solver |
| PennyLane | HOLD | — | Quantum machine learning has no case here | — |
| Qiskit | ASSESS | sandbox | Only if the entry test authorizes a hardware run | `qip-quantum` |
| Cirq | HOLD | — | The same slot as the row above | — |
| Classical simulators | KEEP | A B C | The in-tree statevector simulator | — |
| GPU alternatives | ASSESS | C | When a classical baseline is the measured bottleneck. It is not | One processor |

## 10. Delivery (brief section 37)

| Technology | Verdict | Used in | Why, for this platform | What is used instead |
|---|---|---|---|---|
| GitHub | KEEP | A B C | In place | — |
| GitHub Actions | KEEP, improve | A B C | In place; the pull-request path is too expensive ([80](80-Architecture-Optimization.md)) | — |
| Claude Code | KEEP | A B C | The delivery engine; its cost is measured in `docs/claude/CLOUD_SESSIONS.md` | — |
| OpenHands | HOLD | — | A second coding agent means a second permission model and no measured gain | Claude Code |
| SWE-agent | HOLD | — | Same | Claude Code |
| Kubernetes | HOLD | C | A control plane to operate. Deferred until several services need independent scaling | One process, then a few |
| Terraform | KEEP | A B C | In place, pinned to 1.9.8; source-available licence [A] | — |
| OpenTofu (added) | ASSESS | — | Only if the licence above becomes a constraint | Terraform |
| Argo CD | HOLD | C | Meaningful only once Kubernetes exists | The deploy workflow |
| Kargo | HOLD | — | Promotion tooling for stages that do not exist | The deploy workflow |
| Feature flags | ADOPT | A B C | Typed configuration read at the composition root, and release flags in a table. No flag service | — |
| OpenTelemetry | KEEP | A B C | The wire format the telemetry drain already speaks | — |
| Property-based and mutation testing tools (added) | ASSESS | A | Mutation verification is mandatory and done by hand today | The manual procedure |

## 11. Infrastructure (brief section 40)

| Technology | Verdict | Used in | Why, for this platform | What is used instead |
|---|---|---|---|---|
| Azure | HOLD | — | No estate, no reason to start one | Google Cloud |
| AWS | HOLD | — | Same | Google Cloud |
| Google Cloud | KEEP | A B C | The project, the federation and thirty-five Terraform modules exist. Version A uses the smallest footprint of it | — |
| Dedicated servers | ASSESS | A | The cheapest steady compute (`R-30`), at the price of a new account and no keyless identity. The cost fallback | One small virtual machine |
| Local AI infrastructure | ASSESS | owner's machine | Experiments only; never a dependency | Rented inference |
| Hybrid cloud | HOLD | — | Two estates to secure for no measured gain | One estate |
| GPU providers | HOLD | B | Rented by the hour for one justified run, then released | Rented inference |
| Kubernetes | HOLD | C | As in section 10 | — |
| Serverless computing | TRIAL | A B | Scheduled jobs that scale to zero fit bursty batch work; the database stays on | Timers on the one machine |
| Docker | KEEP | A B C | One image per binary; the image workflow exists | — |
| Terraform | KEEP | A B C | As in section 10 | — |
| Crossplane | HOLD | — | Needs Kubernetes, and the controllers-only design of ADR 0114 already chose another route | Terraform |
| GitHub Actions | KEEP | A B C | As in section 10 | — |
| Argo CD | HOLD | C | As in section 10 | — |
| OpenTelemetry | KEEP | A B C | As in section 10 | — |
| Prometheus | HOLD | — | A second metrics stack beside the existing drain | The telemetry drain |
| Grafana | HOLD | — | Same | The command center and the existing store's own views |
| Datadog | HOLD | — | A per-host and per-volume service that the bootstrap budget cannot carry [A] | As above |
| An identity-aware tunnel or proxy (added) | TRIAL | A | The command center has no public listener; the owner reaches it through an identity check | — |

## 12. Mobile cloud development (brief section 42)

Measured facts are from `docs/claude/CLOUD_SESSIONS.md` (2026-12-30) [V].

| Technology | Verdict | Why, for this platform |
|---|---|---|
| RTK | HOLD | Not installed. It folds the `test result:` lines that the governance rules require to be quoted |
| Context Mode | HOLD | Not installed; no measured gain over the existing halving of standing text |
| Serena | HOLD | Measured at 8.9 and 16.8 seconds to start, about 3 GB and 74 packages; not enabled |
| Context7 | KEEP | The only server in `.mcp.json`. It receives a library name and a question, never repository code |
| Playwright | KEEP | Pre-installed; behaviour a person would notice |
| Semgrep | ASSESS | Only for a class of defect that the existing code scanning and the linter both miss |
| ccusage | KEEP | On demand through `scripts/session-usage.sh` |
| Lefthook | HOLD | The agent hooks and `scripts/validate.sh` already gate; cloud sessions do not run local Git hooks dependably |
| GitHub Actions | KEEP | As in section 10 |

## 13. What the review adds that the brief did not list

| Addition | Verdict | Why |
|---|---|---|
| A governed research sandbox in Python | ADOPT by ADR | Sections 7 to 9 are mostly Python libraries. Rewriting them in-tree is the over-building this review criticizes. The sandbox has no credentials and no authority; its outputs enter as evidence that the Rust side validates (`BP4-D09`) |
| A PostgreSQL client crate | ADOPT by ADR | Refused today by ADR 0707. Needs the superseding ADR that record names, then its own client ADR under ADR 0109 (`BP4-D08`, `OD-19`) |
| Document extraction with reconciliation | TRIAL | Text extraction, optical recognition for scans, and a model that says where a figure stands and never what it is, each checked by arithmetic: a balance sheet that does not balance is rejected ([50](50-Financial-Due-Diligence.md)) |
| Public registries and statistics as data | ADOPT | EDGAR within its access rule (`R-23`), official economic series, business registries. They are lawful, free and under-used ([14](14-Global-Data-Intelligence.md)) |
| Read-only accounting integrations | ASSESS in B | An owned company's ledger, read through delegated access, is the first portfolio-company feed ([62](62-Portfolio-Company-Operations.md)) |
| Model checking for the authority kernel | ASSESS | A state machine small enough to check exhaustively should be ([86](86-Autonomy-Authorization.md)) |

## 14. Validation and review

- Every `ASSESS` and `TRIAL` row is an entry on the radar in
  [79](79-Technology-Intelligence.md) with an owner, a metric and a date.
- A row moves to `ADOPT` only with a recorded trial result. A row with no
  result after two quarters moves to `HOLD`.
- `bp4.py check` verifies that each technology the brief names appears in the
  document its section maps to; those documents cite this table.
- Unknowns that affect a verdict are the questions below, indexed with every
  other open question in [113](113-Open-Questions.md).

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-20 | What do the Version A database, object store and host cost on the day they are adopted? Only two host prices were read (`R-30`) | Owner, from the providers' price pages at adoption | Phase 1 |
| Q-21 | What are the free-tier limits of the managed runtime the Terraform targets (`R-44`)? They decide whether Version A can run at no infrastructure cost | Owner, from the provider's price page | Phase 1 |
| Q-22 | What does the developer subscription cost, and what are its session limits (`R-43`)? It is the largest fixed cost of the bootstrap budget | Owner, from the invoice | Phase 0 |
| Q-23 | Is the licence of every `ADOPT` and `TRIAL` component still the one assumed here? Several data projects have changed licence in recent years | The session that admits each component, quoting the licence file in its ADR | The ADR for each component |
| Q-24 | Do the retention terms of each model tier permit the documents it is meant to read (`R-27`, `OD-12`)? | Owner, with counsel for documents under a confidentiality agreement | Phase 4 |
