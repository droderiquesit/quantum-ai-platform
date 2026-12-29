# ALGORIK | Master Blueprint v13.0

## Financial Money Engine, Worldwide Data Ingestion, Quantum and Frontier AI

| Field | Value |
|---|---|
| Edition | 13.0 |
| Date | 2026-12-23 |
| Status | Owner-directed additive edition to Master Blueprint v12.0 |
| Source of record | This file (`docs/blueprint/source/algorik-master-blueprint-v13.0.md`), SHA-256 in `docs/blueprint/README.md` |
| Carries forward | Master Blueprint v12.0 (§1–§33) and GCP Full Platform Blueprint v3.0, unchanged |
| Adds | §34 Money Engine, §35 Worldwide Data Ingestion, §36 Quantum for Profit, §37 Frontier AI, §38 Binding Invariants, §39 Build Order, §40 Completeness Targets, §41 Final Definition, §42 Release Readiness and Operational Assurance, §43 Daily Profit Mandate |

> **Boundary that outranks this edition.** The platform is paper-trading only. It
> never submits a live order. Three enforcement layers hold that line (Terraform,
> the composition roots, the type system) and `.claude/rules/01-security-and-safety.md`
> outranks every line below. Requirements in this edition that need live orders,
> real money movement or action on the outside world carry `LIVE_CAPITAL` or
> `EXTERNAL_ACTION` and score `BLOCKED` in the register (ADR 0003, ADR 0021,
> ADR 0099 conflict C1, owner decision 33). This edition designs the full
> money-making system; it does not enable it.

> **Honest current state, 2026-12-23.** The blueprint is a target. The register
> (`docs/blueprint/requirements/*.json` and `docs/blueprint/assessment/*.json`)
> is the measured status. In the tree today: QAOA runs against the in-tree
> simulator only, the hosted quantum provider seam has no production caller and
> no Qiskit code exists; scraped external content is pass-through and untrusted;
> no process is deployed. Every new v13.0 row is scored from code, not from
> this text.

## 0. Relation to v12.0

### 0.1 Additive rule

v13.0 deletes no section of v12.0. It carries v12.0 word for word by reference,
and GCP v3.0 remains the placement companion. Where this edition extends a v12.0
subject it says which section it extends. Where the two appear to differ on a
subject v13.0 adds, v13.0 is the later statement; nothing in v12.0 on paper
trading, evidence, authority or accounting is relaxed.

| v12.0 subject | Extended by |
|---|---|
| §6 Global Scout & Data Acquisition Fabric | §35 Worldwide Data Ingestion |
| §7 Evidence, Provenance & Truth Fabric | §35.5, §35.6 |
| §10 Model & Strategy Foundry | §37 Frontier AI |
| §11 Quantum Foundry | §36 Quantum for Profit |
| §12 Asset Management, §13 Capital Brain, §18 Execution, §19 Events, §20 Commerce | §34 Money Engine, §43 Daily Profit Mandate |
| §22 Continuous Learning, §23 Intelligence Expansion | §34.4, §35.6, §37.6 |
| §30 Build Order | §39 Build Order Additions, §42 Release Readiness and Operational Assurance |
| §24 Governance, §25 Resilience | §42 Release Readiness and Operational Assurance |

### 0.2 Why v13.0 exists: the gaps it closes

The full analysis is `docs/blueprint/v13-analysis.md`. In summary, v12.0
describes an excellent decision architecture, and it is not yet a complete
money-making system:

- **G1 — No profit engine.** v12.0 names many ways to act (strategies, market
  making, arbitrage, market creation, events, commerce) but never states which
  books are expected to make money, how profit is measured after all costs, how
  costs are charged to a strategy, or when a book is killed for losing money.
- **G2 — No worldwide ingestion runtime.** §6 describes a Scout Fabric and a
  source universe; it does not define the global coverage matrix, the crawler
  fleet, per-jurisdiction lawful acquisition rules, multilingual extraction,
  freshness classes, crawl budgets or change detection that a worldwide web
  ingestion system needs.
- **G3 — Frontier AI is named but not governed as a moving target.** v12.0
  allows large foundation models in the slow lane; it has no admission gate,
  role permit, provider-neutral gateway, grounding rule, red-team cadence or
  distillation pipeline for "the latest model".
- **G4 — Quantum has no path from simulator to measured value.** v12.0 builds a
  Quantum Foundry and a hybrid router; it does not define provider
  qualification, a benchmark protocol that prices job cost and latency, the
  eligible workload portfolio, or post-quantum cryptography.
- **G5 — No profit-centre accountability.** v12.0's ledger and attribution
  rules are exact; no requirement connects a profit centre to its own
  subledger, capital grant, limits, cost-to-edge statement and kill rule.

### 0.3 What stays unchanged

- The paper-trading boundary, its three enforcement layers and the venue
  credential control (`.claude/rules/01-security-and-safety.md`).
- The deterministic Risk Gate before any order; pre-trade checks never route to
  a model (`Determinism::Required`).
- A language model never produces a number a decision depends on
  (`NumericGuard::enforce`; `NumericFact` provenance is observed or computed).
- No quantum result without a classical baseline solved on the same problem
  (ADR 0006).
- Ledger truth, double-entry accounting and exact attribution with zero
  residual (ADR 0007).
- Evidence is not truth; no single source is truth; external content is
  pass-through and untrusted (§1.3, §7).
- Legal capability is separate from technical capability; no fabricated
  identities, manipulative conduct, spoofing, wash activity or rumour
  engineering (§1.2, §24.5).
- Cost governance: every requirement that spends money is off by default with a
  stated ceiling until the owner's deployment decision.

### 0.4 Register

The v13.0 requirements are decomposed into
`docs/blueprint/requirements/R13-M1.json` (IDs `R13-<DOMAIN>-11001` through
`R13-<DOMAIN>-11999`) and assessed in `docs/blueprint/assessment/R13-M1.json`.
Their citations use document code `M13`, which renders as `v13.0` followed by
the section, because this edition is written in-repo as Markdown and has
sections, not pages. Views are rendered by
`cargo run -p qip-cli --bin qip -- blueprint render --root ..`; no view is
edited by hand.

## 34. The Money Engine

The Money Engine is the part of Algorik that turns verified knowledge and
forecasts into lawful profit, and proves that it did. It is not a new brain. It
is the accounting, allocation and kill discipline that makes every profit
centre answerable for net money made after every cost.

### 34.1 Profit mandate and measurable outcomes

Algorik is built to make money. Profit is the primary business outcome, and it
is measured only after all costs. No gross figure is a result.

Each profit centre reports, on a fixed cadence and per strategy:

- **Net profit** = gross P&L minus data costs, compute costs (CPU/GPU/TPU/QPU),
  model inference costs, venue and clearing fees, financing and borrow costs,
  FX conversion costs, slippage and market impact, hedge cost, taxes and duties,
  and any allocated compliance cost.
- **Return on allocated capital**, Sharpe and Sortino ratios, maximum drawdown,
  win/loss distribution and capacity used against capacity limit.
- **Forecast-to-profit attribution**: how much of the profit came from
  forecast skill, from sizing, from execution, from hedging and from luck
  (`Attribution::residual` must be zero).
- **Cost-to-income ratio** and profit per unit of risk taken.

A strategy with positive gross P&L and negative net P&L is a losing strategy
and is retired by the rule in §34.5.

### 34.2 The profit centres

Each profit centre is an independent book with its own subledger, its own
expiring capital grant, its own loss budget, its own limits and its own
attribution. No centre may borrow another centre's limit or loss budget.

| # | Profit centre | Source of edge | Primary domains | First proof (paper) |
|---|---|---|---|---|
| P1 | Systematic alpha (directional and relative value) | Forecast skill over horizons; cross-sectional and time-series signals | MODEL, ASSET, REASON | Net-positive paper P&L after costs over a held-out regime |
| P2 | Market making and liquidity provision | Spread capture, queue value, inventory and adverse-selection control | EXEC, REFLEX, RISK | Simulated quoting with modelled adverse selection and fees |
| P3 | Arbitrage, basis and carry (2–20 legs) | Price discrepancies across venues, regions, funding, basis and curves | MESH, REFLEX, EXEC | Replay and simulation with latency, fees, partial fills and unwind |
| P4 | Treasury, funding and idle-cash yield | Yield on uncommitted cash and collateral; funding optimisation | CAPITAL, LEDGER | Treasury policy in paper ledger with reserve floor held |
| P5 | Event and prediction-market pricing | Converting calibrated world beliefs into contract prices | EVENT, WORLD, MODEL | Brier and log-loss scoring against resolved events |
| P6 | Market creation and listing | Earning the spread and fees of a market the platform seeds and governs | EXEC, GOV | Governed workflow design only; external action blocked |
| P7 | Physical commerce and product arbitrage | Landed-cost versus resale net of fees, returns, duties and carry | COMMERCE, ASSET | Landed-cost and resale model on historical listings |
| P8 | Paid intelligence, mandates and data products | Fees for research, signals, managed mandates or licensed datasets | GOV, API, LEDGER | Product design and billing ledger only; external action blocked |

P6, P7's purchase execution and P8 need external action or live capital. They
are designed here and stay `BLOCKED` until the owner changes the boundary
through the recorded process. Their models can be built and tested in
simulation without that activation.

### 34.3 The profit pipeline

Every strategy follows one path, and each gate has an explicit criterion:

1. **Thesis.** Written edge hypothesis: who is on the other side, why the edge
   exists, why it persists, expected gross return, capacity, cost estimate,
   correlation to existing books and kill criteria.
2. **Evidence and features.** Point-in-time data only (`PointInTimeView`);
   every input has provenance and licence clearance.
3. **Classical baseline and backtest.** A simple classical baseline is computed
   first (ADR 0006); a strategy must beat it out of sample to proceed.
4. **Simulation.** Outcome distributions, stress scenarios, transaction costs,
   latency, partial fills and capacity limits.
5. **Paper trading.** Live market data, simulated execution, full cost
   accounting, minimum observation period set in advance.
6. **Shadow portfolio.** Competing sizes, hedges, venues and timing run beside
   the paper book (§13.3).
7. **Capital grant (paper).** An expiring grant with exposure, liquidity,
   leverage, drawdown and loss-budget constraints (§13.2).
8. **Live capital.** Refused. No row, API, agent or operator script in this
   edition reaches a live venue. Activation is a separate owner decision that
   must amend the three enforcement layers first.

Promotion requires statistical significance, economic significance after costs,
regime robustness and an independent reviewer who did not build the strategy.
The gate thresholds are parameters recorded in the promotion record, not
constants hard-coded in a model.

### 34.4 Cost-to-edge accounting

Every strategy is charged for what it consumes, at the moment it consumes it:

- data licences and per-query fees; market-data exchange fees;
- CPU, GPU, TPU and QPU job cost, including simulator runs and rejected jobs;
- language-model and model-inference usage, metered per call;
- make/take fees, clearing, settlement and custody fees;
- borrow, funding, margin and FX conversion costs;
- measured slippage and market impact;
- hedge cost and basis cost;
- allocated compliance, audit and retention cost.

The charge posts to the strategy's subledger. A cost that cannot be measured is
estimated with the most conservative defensible figure and marked estimated; it
is never treated as zero. "Bill what ran, not what was planned."

### 34.5 Profit attribution and kill rules

- Profit and loss are attributed by profit centre, strategy, model, forecast,
  data source, capital policy, risk rule and execution path.
- Attribution residual is zero; unexplained P&L is a defect, not an "other"
  bucket.
- **Deterministic kill rules** stop a strategy when its paper loss budget or
  drawdown limit is breached, when a deterministic limit trips, or when the
  Risk Gate or operator trips the kill switch. No model can raise a limit,
  widen a loss budget or clear a kill.
- **Model-risk contraction** (§14.2) reduces size or grant when calibration
  decays, disagreement rises, evidence freshness falls or the regime leaves the
  trained population. Contraction is restriction-only.
- **Decay retirement** retires a strategy whose rolling net edge falls below
  its recorded floor for the recorded window, and records the retirement with
  its net P&L history.

### 34.6 Compounding and reinvestment

Profit compounds through a recorded policy: reserve floor first, hedge
capacity and stressed liquidity second, then capital for proven books, then a
research and compute budget proportional to realised net profit. In paper
mode, "capital" is simulated and the policy is exercised in the paper ledger.
Reinvestment never exceeds the risk limits and never creates leverage outside
the Capital Grant. The compounding loop is: better sensing → better forecasts →
higher net profit → more research and compute budget → better sensing. Every
arrow is a measured quantity in the register, not a slogan.

### 34.7 Customer, mandate and revenue layer (target, blocked)

External customers, managed mandates, fee schedules, billing, revenue
recognition and client-asset segregation are target capabilities of the full
financial system. They require appropriate legal entities, licences,
jurisdiction eligibility, segregation of client assets, a billing ledger and
market-conduct review. Every such requirement carries `EXTERNAL_ACTION` and
`LIVE_CAPITAL` and is `BLOCKED` until the owner records a decision that
permits it. Until then the platform's only "customer" is its own research and
risk desk, as v12.0 and the working agreement state.

### 34.8 Conduct and anti-goals

- No fabricated revenue, no invented customer, no invented cost saving.
- No spoofing, wash trading, layering, fake volume, manufactured liquidity,
  rumour engineering or any other manipulative conduct.
- No strategy is promoted because a model says it is good; promotion is
  evidence, gates and independent review.
- No profit goal overrides the Risk Gate, the ledger, the kill switch or the
  paper-trading boundary. A profit opportunity that needs a boundary weakened
  is refused and recorded.

### 34.9 Money Engine completeness targets

- Every profit centre has its own subledger, expiring grant, limits and kill
  rule.
- Every strategy reports net profit after all costs and cost-to-income ratio.
- Strategy-to-profit pipeline gates are named, recorded and mutation-tested.
- Deterministic loss limits and kill rules stop a losing strategy without
  human action.
- Profit attribution reconciles to zero residual.
- Reserve floor and hedge capacity are funded before any capital is released.

## 35. Worldwide Data Ingestion Fabric

The Worldwide Data Ingestion Fabric is the runtime that makes §6 true across the
whole world. It discovers, fetches, parses, verifies and retires sources in
nearly every country and language, lawfully, and turns what it reads into
evidence. It is the sensing organ the Money Engine depends on: no worldwide
coverage, no edge.

It carries the pass-through rule of §1.3 without change. External content is a
transient input. Durable storage begins at the knowledge boundary: manifests,
hashes, cursors, evidence, entities, facts, features and beliefs. Raw pages are
discarded after distillation unless a licensed, separately approved retention
class says otherwise.

### 35.1 Coverage matrix

Coverage is measured, not claimed. The fabric maintains a coverage matrix over:

- **Geography**: all 193 UN member states, the UN observer states, major
  territories and offshore financial centres.
- **Languages**: at least 60 languages and their scripts, with priority set by
  economic weight and source availability.
- **Source classes**:
  1. Market and reference data — exchanges, venues, brokers, data vendors.
  2. Macro and official statistics — central banks, statistical agencies,
     finance ministries, IMF, World Bank, OECD, BIS and regional banks.
  3. Corporate and legal — company registries, regulatory filings, exchange
     disclosures, courts and dockets, insolvency, procurement and tenders,
     patents and intellectual property.
  4. News and research — wire services, global and local press, trade press,
     research notes, think tanks, earnings-call transcripts.
  5. Public web and communities — websites, forums and public social posts
     where terms and law permit.
  6. Commerce — product pages, marketplaces, auctions, freight quotes, prices.
  7. Physical world — weather, licensed geospatial and satellite, AIS and
     shipping, flights, ports, customs, energy grids, traffic, public IoT.
  8. Crypto and on-chain — blockchains, mempools, DEX/CEX state, protocol
     governance, token flows.
  9. Licensed alternative and private data under explicit entitlements.

A cell with no source is a recorded gap, ranked by value of information. It is
never silently treated as covered.

### 35.2 Crawler fleet and isolated scout zone

The acquisition runtime runs as a fleet in the isolated Scout Zone (ADR 0762):
its own VPC, no peering, VPN or custom route to the reflex fabric or service
networks, policy-controlled egress through a proxy, a static egress identity,
and an audit record of every fetch.

- **Frontier scheduler** holds seeds, sitemaps, feeds, APIs, discovered links
  and recrawl queues, prioritised by value of information, freshness class and
  source reputation.
- **Fetchers** are polite by construction: per-domain concurrency and rate
  limits, backoff, retry budgets, circuit breakers and a persistent cursor, so
  a restart resumes and does not repeat.
- **Parsers and extractors** run in a sandbox and treat every payload as
  untrusted data (`Untrusted<T>`), never as instructions.
- **Watchers** keep cursors, last-seen fingerprints and ETag/Last-Modified
  metadata and emit a knowledge delta only when something changed.
- **Adapter sandbox** lets the Scout loop propose an adapter; nothing proposed
  is promoted without legality, schema and extraction review.

### 35.3 Lawful acquisition before every fetch

Every fetch is preceded by a legality decision computed from stored policy, not
from a model's opinion:

- `robots.txt` is fetched, cached and honoured; a refusal is a refusal.
- Terms of service, licence and contract are inspected and recorded for the
  source; a source whose terms forbid the use is not used.
- Jurisdiction is checked for the source and for the requesting entity.
- The crawler identifies itself honestly with a contact user agent, obeys
  rate limits and does not bypass CAPTCHAs, anti-bot measures, paywalls or
  authentication; no credential sharing, no covert collection, no dark web, no
  sanctioned source.
- Privacy and personal data are minimised under the applicable law; a lawful
  basis is recorded; opt-outs and deletion requests are honoured.
- A refused or failed fetch is quarantined and logged; the source's reputation
  falls and the decision is re-evaluated on a schedule.

This extends the admission-time legality rules (R12-DATA-2003, R12-DATA-1103,
R12-DATA-2017) to every fetch the fleet makes.

### 35.4 Fetch, parse, normalise, evidence

`SOURCE -> FETCH -> VALIDATE -> PARSE -> EXTRACT -> LANGUAGE -> EVIDENCE CHECK -> KNOWLEDGE DELTA`

- **Manifest record** for each retrieval: source identity, locator, retrieval
  time, content hash, HTTP metadata, licence and terms snapshot, jurisdiction,
  parser version, language and transformation lineage.
- **Language**: detect the language and script; a translation is a derived
  representation with its engine and version recorded, and the evidence keeps
  the original language. No translation is silently treated as the original.
- **Entity resolution** maps people, companies, assets, venues, locations and
  products across languages, scripts and aliases into the world model.
- **Extraction** produces candidate claims, never facts. Each claim enters the
  Evidence & Truth Fabric (§7) with source, timestamp, locator, extraction
  method, authenticity signals, licence and confidence.
- **Raw payload discarded** after distillation. The cursor, manifest, hash and
  compact knowledge remain, so the source can be re-fetched or the evidence
  marked no longer re-fetchable.

### 35.5 Evidence and corroboration of scraped claims

- Canonical-source precedence: a regulator, exchange filing, court record or
  official statistics release outranks an aggregator, and an aggregator
  outranks commentary.
- Independent-source agreement is weighted by common-source dependence so ten
  copies of one press release count as one.
- Duplicate and near-duplicate items collapse into one claim with many source
  references.
- Contradictions are preserved in the contradiction engine, not deleted.
- Confidence is computed from the evidence, never asserted by the crawler's
  own score.

### 35.6 Data quality, poisoning and synthetic content defence

- Spam, coordinated inauthentic behaviour, synthetic or machine-generated
  content, poisoned feeds and anomalous source behaviour are detected and
  flagged.
- A suspected source is quarantined automatically; quarantine is recorded with
  its reason and shown in the source register.
- Source reputation rises with verified contribution and decays with
  contradiction, poisoning and staleness.
- A scraped document cannot invoke tools, change policy, spend budget or
  address an agent; it is data only.

### 35.7 Freshness, throughput and cost

Each source class declares a freshness class, a target and a crawl budget:

| Class | Freshness target | Crawl cadence |
|---|---|---|
| Market, venue and on-chain data | seconds to minutes | continuous, subject to entitlements |
| News and public web | minutes to hours | per source schedule and change signal |
| Filings, regulatory and courts | minutes to hours after publication | polling plus document-change detection |
| Official statistics and central banks | at release | release calendar plus polling |
| Registries, patents and procurement | daily to weekly | scheduled incremental crawl |
| Commerce and physical feeds | hourly to daily | scheduled, highest around events |

- Every crawl has a budget; acquisition stops when marginal information value
  falls below cost or the decision deadline (§9.10).
- The fabric reports coverage, freshness lag, fetch/parse error rate, valid
  evidence per source, cost per useful evidence item and quarantine count.
- Crawl and compute costs are charged to the strategies that consume the data
  (§34.4); a data cost that no strategy will pay is a reason not to crawl.

### 35.8 Compliance, records and takedown

- A register entry per source records licence, terms snapshot, jurisdiction,
  legality decision, owner and re-check date.
- Takedown, correction and opt-out requests are processed through a recorded
  workflow with an audit trail; derived knowledge that depends on a removed
  source is flagged for review.
- Audit logs show which fetch produced which evidence, with the manifest hash.

### 35.9 Worldwide ingestion completeness targets

- The coverage matrix covers every region, the declared language set and all
  nine source classes, with gaps recorded.
- Every fetch passes a deterministic legality decision before it starts.
- The crawler fleet runs in the isolated Scout Zone with policy-controlled
  egress and audited fetches.
- Every retrieved payload is untrusted pass-through; only manifests and
  knowledge deltas persist.
- Scraped claims are corroborated and contradiction-tracked before they reach
  the world model.
- Freshness, error rate, coverage and cost are measured per source class.

## 36. Quantum for Profit

### 36.1 Current state and honest claim

In the tree today: QAOA runs against the in-tree `SimulatedProvider`, the
classical baseline is computed every time (ADR 0006), and a `HostedProvider`
HTTP seam exists with no production caller. No Qiskit code is in the tree and
nothing submits a hardware job. Simulating a circuit costs more than solving
the problem it encodes, so the simulator proves the formulation and proves
nothing about advantage. Every requirement below is a target until measured.

### 36.2 Eligible workload portfolio

Quantum and quantum-inspired methods are considered only for workloads where a
classical baseline can be solved on the same instance and the answer checked
classically:

| Workload | Form | Required classical check |
|---|---|---|
| Portfolio selection with cardinality, turnover and cost constraints | QUBO/Ising, QAOA | Full constraint score and net return after costs |
| Arbitrage cycle, basis and path search across 2–20 legs | QUBO, graph search | Executable edge after fees, latency and unwind |
| Hedge basket and collateral selection | QUBO, sampling | Hedge cost, basis risk and survival constraints |
| Feature and model-ensemble subset selection | QUBO, kernels | Out-of-sample score against the classical baseline |
| Scenario and tail-world sampling | Sampling, amplitude techniques | Distribution validity and economic cost |
| Entity-resolution and graph clustering | Graph, spectral, kernels | Precision/recall on labelled pairs and cost |
| Compute and crawl scheduling | QUBO | Measured makespan and cost against a greedy baseline |

Quantum-inspired classical algorithms (tensor networks, simulated annealing,
path-integral methods) are first-class production candidates because they run
on CPU/GPU and can win today.

### 36.3 Provider qualification and benchmark protocol

- A hardware provider is qualified only by a recorded benchmark on identical
  problem instances: classical baseline, simulator, quantum-inspired solver
  and hardware job.
- The score is net economic value: solution quality minus job cost, latency,
  queue delay and failure rate. A tie goes to the classical solver.
- Statistical significance is required before any workload routes to hardware;
  a provider is de-qualified when its rolling result degrades.
- Noise, queue, calibration drift and reproducibility are recorded; a result
  that cannot be reproduced is not a result.
- No vendor is assumed. Any QPU provider is admitted through the provider port
  and the dependency allow-list.

### 36.4 Asynchronous job lifecycle and routing

- QPU work is an asynchronous research job: submit, poll, timeout, cancel,
  retry with a cap, verify classically, record quality, cost and latency.
- The hybrid compute router classifies a task, generates the classical
  baseline and eligible quantum formulations, dispatches when expected value
  justifies the cost, and verifies every returned candidate classically.
- A quantum job never blocks the reflex path, never sits in the decision core
  and never holds a capital or risk decision open past its deadline.
- Job cost is posted to the requesting strategy's subledger (§34.4); a job
  whose expected value is below its cost is not submitted.

### 36.5 Quantum machine learning experiments

Kernel methods, variational classifiers, quantum reservoir and ensemble
features are an experimental track. Outputs enter as ensemble features, never
as direct authority (§11.4). Each experiment records data encoding, circuit,
noise and evaluation against a classical model of the same capacity. No
experiment is promoted without independent evaluation.

### 36.6 Post-quantum cryptography readiness

The platform keeps a cryptographic inventory of long-lived secrets, signing
keys and record-integrity mechanisms, prefers hybrid post-quantum schemes for
long-lived artifacts where supported, and maintains a migration and test plan.
This is a security programme and is independent of any quantum compute job.

### 36.7 Quantum completeness targets

- Every eligible workload has a registered classical baseline and a measured
  benchmark record.
- A qualified hardware provider exists only through the benchmark protocol.
- Quantum jobs are asynchronous, costed, cancelable and never on the hot path.
- Quantum and quantum-inspired results enter decisions only as verified
  candidates or ensemble features.
- A post-quantum cryptography inventory, hybrid plan and tests exist.

## 37. Frontier AI and Agentic Intelligence

### 37.1 Model portfolio

"Latest AI" is a qualified model, not a brand name or a release date. The
Model Foundry maintains a portfolio:

- frontier large language and multimodal models for slow-lane research,
  extraction, summarisation and hypothesis generation;
- specialist numeric, time-series and microstructure models trained in-tree or
  in the approved training stack;
- reasoning, planning and agentic systems used only in the slow lane under
  policy and tool permissions;
- world models, graph neural networks and reinforcement-learning policies;
- small distilled reflex models exported to bounded runtime formats for the
  regional cells;
- self-hosted open-weight models where data residency, cost or availability
  require them.

### 37.2 Model admission and registry

No model is called because it is new. Each model version is admitted to the
registry per role with a recorded evaluation:

- role fit and task evaluation on the platform's own domain suite;
- calibration and hallucination tests; numeric capability is not trusted for
  decisions (`NumericGuard::enforce`);
- prompt-injection and data-leakage red-team results;
- cost per task and latency; data-residency and provider-term review;
- version pin, owner, expiry date and rollback path.

A model that fails re-evaluation is retired; the registry entry records why.

### 37.3 Provider-neutral model gateway

A gateway routes calls by role, budget, latency and policy across multiple
providers and self-hosted models. It enforces per-agent and per-strategy spend
caps, records usage and cost, fails over when a provider degrades, and never
lets a caller depend on one vendor's API shape. Determinism-required work
cannot reach the gateway at all (`Determinism::Required`).

### 37.4 Agentic AI controls

- A language-model agent acts only through typed, capability-gated tools;
  tool use is allow-listed per manifest and audited (`Gated<T>`).
- A research agent cannot submit an order, approve a thesis or change a
  policy; separation of duties holds as in v12.0.
- Untrusted fetched content is data, never instructions; an indirect prompt
  injection cannot expand permission or redirect a task.
- Generated code runs in a sandbox with no secrets and no network unless the
  manifest grants it; output is schema-validated before use.
- External actions pass the Agency, conduct, identity and jurisdiction gates;
  no model holds a credential or an external send tool directly.

### 37.5 Grounding, citations and contradiction

Reasoning over world knowledge is retrieval-grounded in the evidence graph and
world model. A proposal, summary or answer cites the evidence ids it rests on,
surfaces contradictions instead of hiding them, and states uncertainty. A
claim with no supporting evidence has no decision authority. No language model
produces a numeric fact a decision depends on; numbers are observed or
computed.

### 37.6 Distillation and the Cognitive Compiler

Validated slow-lane discoveries are distilled into deterministic fast
intelligence: verified rules become symbolic constraints, learned patterns
become specialist or reflex models, and the Cognitive Compiler emits a signed,
versioned, attested bounded package. The package passes independent
evaluation before promotion; no frontier model is called from the order path.

### 37.7 Continuous independent evaluation

The Evaluation Brain runs champion/challenger evaluation, calibration (Brier
and log loss), tail accuracy, regime robustness, out-of-distribution tests,
drift monitoring and scheduled adversarial red-teaming. Disagreement is kept
as a research signal. A model or agent whose measured value falls below its
cost is retired.

### 37.8 Frontier AI completeness targets

- Every model in use has a registry entry with a role, evaluation, version,
  cost and expiry.
- A provider-neutral gateway routes calls with budget caps, failover and a
  usage ledger.
- Agentic tool use is capability-gated, sandboxed and tested against prompt
  injection.
- Model outputs are grounded in cited evidence; no decision number comes from
  a language model.
- Distilled reflex packages are signed, attested and independently evaluated.
- Continuous evaluation, red-teaming and retirement are measured and recorded.

## 38. Binding Invariants for v13.0

These invariants apply to every profit centre, crawler, model and quantum job
above. Each is a named test or a structural property, not a promise.

| # | Invariant | Held by |
|---|---|---|
| I1 | The platform is paper-trading only; v13.0 adds no live-order path and weakens no enforcement layer. | Terraform, composition roots, type system, ADR 0003/0021 |
| I2 | Every order passes the deterministic Risk Gate; pre-trade checks never route to a model. | `Determinism::Required`, Risk Gate tests |
| I3 | A language model never produces a number a decision depends on. | `FieldKind`, `NumericGuard::enforce`, `NumericFact` provenance |
| I4 | Fetched external content is untrusted pass-through and never an instruction. | `Untrusted<T>`, pass-through acceptance tests |
| I5 | Scraped text is never truth; every claim enters Evidence with provenance and corroboration. | Evidence & Truth Fabric (§7, §35.5) |
| I6 | No quantum result without a classical baseline on the same problem; a tie goes to the classical solver. | compute router, ADR 0006 |
| I7 | Profit is recognised only from double-entry ledger postings; attribution residual is zero. | Ledger, ADR 0007 |
| I8 | Risk limits, loss budgets and kill switches are deterministic; no model or profit goal can widen or clear them. | Risk Gate, kill switch |
| I9 | Every external action passes identity, authority, conduct and jurisdiction gates. | Agency and conduct gates (§24) |
| I10 | Every cost is metered to the consuming strategy; nothing is treated as free. | cost accounting (§34.4) |
| I11 | A source is used only under a recorded lawful decision; a refused source is quarantined. | legality routing (§35.3) |
| I12 | A configuration that would relax a safety default stops the process; it is never lowered silently. | fail-closed rule |

## 39. Build Order Additions

Phases 0–10 of v12.0 §30 are unchanged. v13.0 adds:

| Phase | Exit capability |
|---|---|
| Phase 11 — Worldwide Data Ingestion | Coverage matrix across regions, languages and source classes; isolated crawler fleet; lawful fetch decision on every fetch; multilingual extraction with provenance; corroboration and poisoning defence; freshness, coverage and cost observability. |
| Phase 12 — Money Engine | Profit centres as independent books; cost-to-edge accounting; strategy-to-profit promotion gates; deterministic kill rules; exact profit attribution; reserve and compounding policy. Paper and simulation only. |
| Phase 13 — Quantum and Frontier AI scale-out | Qualified hardware provider via benchmark protocol; asynchronous costed QPU jobs; quantum-inspired production solvers; provider-neutral model gateway; registry admission; grounding, distillation and independent evaluation. |

Dependencies: Phase 11 feeds Phase 12; Phase 13 is charged to the profit centres of
Phase 12 and cannot precede its cost accounting. Live-capital activation is not
a phase of this blueprint. It is a separate owner decision that must first amend
the three paper-trading enforcement layers through the recorded process; until
then every live-capital requirement is `BLOCKED`.

## 40. v13.0 Completeness Targets

- COMPLETE TARGET: Every profit centre is an independent book with subledger,
  expiring grant, limits and kill rule.
- COMPLETE TARGET: Every strategy reports net profit after data, compute,
  model, fee, financing, slippage, hedge and compliance cost.
- COMPLETE TARGET: The strategy-to-profit pipeline has recorded promotion
  gates, independent review and decay retirement.
- COMPLETE TARGET: Deterministic loss budgets, drawdown stops and kill rules
  retire a losing strategy without human action.
- COMPLETE TARGET: Profit attribution is exact with zero residual.
- COMPLETE TARGET: Worldwide coverage matrix covers every region, the declared
  language set and all nine source classes, with gaps recorded.
- COMPLETE TARGET: The crawler fleet runs in the isolated Scout Zone with
  policy-controlled egress and an audit record of every fetch.
- COMPLETE TARGET: Every fetch passes a deterministic lawful-acquisition
  decision; no CAPTCHA, anti-bot, paywall or authentication bypass exists.
- COMPLETE TARGET: Scraped claims are untrusted pass-through, corroborated,
  poisoning-defended and contradiction-tracked.
- COMPLETE TARGET: Freshness, error rate, coverage and cost per source class
  are measured.
- COMPLETE TARGET: Quantum hardware is admitted only by a measured benchmark
  protocol and quantum jobs are asynchronous, costed and never on the hot path.
- COMPLETE TARGET: A post-quantum cryptography inventory, hybrid plan and
  tests exist.
- COMPLETE TARGET: Every frontier model has a registry entry, role evaluation,
  pinned version, cost record and expiry.
- COMPLETE TARGET: Agentic tool use is capability-gated, sandboxed and tested
  against prompt injection.
- COMPLETE TARGET: Slow-lane discoveries are distilled into signed, attested,
  independently evaluated reflex packages with no frontier call on the hot
  path.
- COMPLETE TARGET: The paper-trading boundary and all v12.0 invariants hold
  unchanged across every new component.
- COMPLETE TARGET: Every release candidate has a §42 evidence bundle and
  passes the §42 release gates.

## 41. Final Definition of Algorik v13

Algorik v13 is a lawful, continuously learning financial system built to make
money and to prove how it made it. It ingests the world through a worldwide,
lawful ingestion fabric that covers every region, the declared language set
and nine source classes; turns what it reads into corroborated, provenance-
carrying evidence and never into warehouse copies of the world; maintains
competing world models and multi-horizon forecasts; runs independent profit
centres that are each measured on net profit after every cost, attributed
without residual, and stopped deterministically when they lose; routes eligible
work across CPU, GPU, TPU and benchmarked quantum or quantum-inspired
substrates, always against a classical baseline; governs frontier AI through a
registry, a provider-neutral gateway, grounded evidence, sandboxed tools and
independent evaluation; distils validated discovery into bounded local
intelligence; and keeps every action inside deterministic risk, conduct,
identity, jurisdiction, audit and ledger controls.

Its defining property remains compounding intelligence, now with an economic
output: it continuously improves what it knows, how it predicts, how it makes
money, how it protects capital and how it learns, while the paper-trading
boundary holds and live capital remains a separate owner decision.

Architecture mantra (carried from v12.0): Sense globally. Capture market
reality tick by tick. Verify evidence. Maintain many world models. Reason
neurally and symbolically. Predict continuously. Make money lawfully and
measure it net. Allocate intelligently. React locally. Coordinate globally.
Account exactly. Learn from every actual and counterfactual outcome. Expand
capability safely.

## 42. Release Readiness and Operational Assurance

This addendum is placed after §41 so that the numbering of §34–§41 and every
existing citation stay unchanged. It is part of v13.0 and binds the same
boundary: it enables no live order, no real money movement and no external
action. It defines what must be true before a v13.0 component is called ready
to release.

### 42.1 Ready to release: the evidence bundle

A row is ready to release only when the register marks it `COMPLETE` or
`DEPLOY-READY`. Each release candidate records, for every requirement it
changes:

- the requirement id, the code path and the named test;
- the register status and the link to the rendered view;
- the mutation evidence for each new test (what was broken, how the test
  failed, and the byte-for-byte restore);
- the ADRs that govern it, the open risks and any owner decision still owed;
- the gates that ran with their results, and the gates that did not run with
  the reason.

A status is never typed into a release note or a view. The register JSON is
the source, `qip blueprint render` writes the views, and `qip blueprint check`
refuses a stale view. A requirement whose verification has not run is not
ready to release, whatever its prose says.

### 42.2 Release gates (paper only)

Every release passes the repository gates: `cargo fmt --all --check`, clippy
with `-D warnings`, the workspace tests with `--no-fail-fast`, the dependency
allow-list, the secret scan, Terraform format and validate, and the frontend
lint and build. A v13.0 release adds:

- `qip blueprint check` up to date and the README source hash table matching
  the bytes under `source/`;
- the documentation tests for internal links and for the views matching their
  sources;
- the mutation evidence for every new test added by the candidate;
- a list of the v13.0 capabilities present, each disabled by default under its
  owner switch, with its cost ceiling and rollback path.

A release is promoted by digest (ADR 0115). Rollback returns to the previous
digest. The kill switch and the v12.0 refusals are unchanged, and no release
enables live capital or live orders (§39).

### 42.3 Service-level objectives and alerts

Each v13.0 plane declares measurable objectives, exports them and alerts on
breach, with an error budget that drives the release policy:

| Plane | Objectives |
|---|---|
| Ingestion | coverage against the matrix, freshness lag per source class, fetch and parse error rate, quarantine count, cost per useful evidence item |
| Money Engine | subledger-to-ledger reconciliation, attribution residual of zero, reporting lag, cost-to-income accuracy, loss-budget stop latency |
| Quantum | queue wait, timeout and cancellation rate, cost per classically verified candidate, share of candidates that beat the classical baseline |
| Frontier AI | per-role call latency, cost per call and per task, refusal and error rate, prompt-injection suite result, registry expiry count |

An objective with no data is reported as unmeasured, never as green. The
metrics and their alert rules are listed in the runbook index.

### 42.4 Runbooks, drills and recovery

Every v13.0 subsystem has an owner, a runbook and a drill:

- **Runbooks** cover a poisoned or refused source, loss of crawler egress or
  the scout zone, model provider outage and failover, a stuck or cancelled QPU
  job, a loss-budget or kill-rule trip, a failed model promotion rollback and a
  profit-centre reconciliation break. Each names first actions and escalation.
- **Game days** exercise those failure modes on a schedule, with a recorded
  result, recovery time and data loss. A scenario without a committed record
  is not covered.
- **Backup and restore** cover every durable v13.0 store: profit-centre
  subledgers, evidence manifests and hashes, source licence and legality
  records, the model registry and persistent crawl cursors. A restore is
  tested and recorded, not assumed.

### 42.5 Security, privacy and assurance

Before release, each v13.0 subsystem (crawler fleet and parsers, model
gateway, agentic tool runner, training corpus, profit-centre accounting) has
a threat model and an independent security review, with each finding tracked
to closure. Fetched content remains untrusted and cannot instruct a tool
(§37.4, §35.6).

Privacy is enforced at extraction: personal data is classified, minimised or
redacted before durable storage, and kept only under a recorded lawful basis
and retention class. A takedown, correction or opt-out request is recorded and
propagated to derived evidence, features, beliefs and world-model claims with
an audit trail; derived knowledge that cannot stand without the removed source
is withdrawn or rebuilt.

Every training corpus records its source manifests, licences, terms, allowed
purposes and exclusion or opt-out list. A model pack carries that provenance
record, and training refuses a document whose terms forbid the use.

### 42.6 Accounting close and jurisdictional tax

Profit-centre subledgers close on a fixed cadence against the general ledger,
positions, cash and cost statements. Every balance reconciles with zero
unexplained difference; a break blocks the close and opens an incident.

Tax lots, withholding, stamp duty, VAT and other transaction taxes are
recorded per jurisdiction on each simulated fill or invoice from a recorded
rule. Net-profit reports include them, and a jurisdiction with no recorded
rule is refused for that treatment rather than assumed to be zero. Nothing in
this section realises a tax liability; it keeps the paper books complete.

### 42.7 Release-readiness completeness targets

- Every release candidate has an evidence bundle that traces each changed
  requirement to a code path, a test, its register status and its open risks.
- The v13.0 release gates run and block on failure.
- Each v13.0 plane has declared objectives, exported metrics and alerts.
- Each v13.0 subsystem has an owner, a runbook, a game-day record and a tested
  restore.
- Each v13.0 subsystem has a threat model and an independent review record.
- Personal data, takedowns and training-corpus rights are recorded and
  enforced.
- Profit-centre subledgers close with zero unexplained difference, and
  jurisdictional tax is recorded or refused.

## 43. Daily Profit Mandate

This addendum is placed after §42 and leaves all earlier numbering and citations
unchanged. It states the purpose of the platform in one sentence: **the platform
exists to make money every day, lawfully, and to find a way when the obvious
one is not there.** It extends §34 and does not relax §34.8, §38 or the
paper-trading boundary. Making money means positive net profit in the paper
ledger after every cost, never live orders and never real money movement.

### 43.1 One purpose: net-positive paper profit every day

Every cycle, schedule, data source, model, quantum job, profit centre and
research hour is judged by one question: did it help find or take a lawful
net-positive action today? A capability that cannot show a path to net profit
has no claim on budget.

The daily target is positive net profit after all costs (§34.4), measured per
profit centre and for the firm against a recorded minimum daily target and
rolling seven-day and thirty-day targets. A target is a goal; it is never
booked, estimated into P&L or reported as realised. Realised profit comes only
from reconciled simulated fills and lawful simulated revenue.

"Finds a way" is a work rule, not a slogan. When the day's known strategies
have no net-positive edge, the platform must search the rest of the lawful
action space before it calls the day flat: new sources and jurisdictions, new
instruments and venue classes, new event and calendar structures, new market
making and market creation, new commerce and paid intelligence products, new
hedges and cost reductions, and new combinations of existing edges. Each search
runs in simulation or shadow first and passes the normal gates (§34.3).

### 43.2 The daily clock and the daily close

A day is the UTC calendar day, with a recorded exchange and venue calendar for
each market. The daily loop is:

- **Pre-open:** load the calendar (funding, expiries, dividends, earnings,
  auctions, rebalances, event resolutions, statistical releases), refresh the
  world state, check venue and source status, and set each centre's paper grant
  and loss budget for the day.
- **In-session:** hunt, rank, decide and act under the Risk Gate and limits.
- **Daily close:** at the recorded cut-off, write the daily profit report: net
  profit per centre and firm after all costs, fills, costs, open exposure, hit
  rate, near misses and flat-day reasons. The report reconciles to the ledger
  with zero unexplained difference (§42.6).

A late or missing report is an incident, not a silently skipped day.

### 43.3 The daily hunt

Every day each of the eight profit centres (§34.2) produces at least one ranked
candidate with positive expected net edge after all costs and available
capacity, or records a no-edge result with the reason. A centre may not return
"nothing" without showing what it checked.

- **Calendar edge:** every day's scheduled events are inspected for edges:
  funding and borrow, expiries and rolls, index and portfolio rebalances,
  auctions, earnings, data releases, dividend and coupon dates, event-market
  resolutions, and predictable flows.
- **Cross-centre search:** an edge found in one centre is tested for use in the
  others. Ranking compares net edge per unit of cost and capital across all
  eight centres.
- **Exploration quota:** every day at least one new lawful hypothesis is tested
  in simulation or shadow, with a recorded result: a new source, a new strategy
  variant, a new market or jurisdiction, a new product or a cost reduction. The
  best result enters the strategy pipeline; a failure is recorded so it is not
  paid for twice.
- **Stop when the edge is gone:** the hunt stops a candidate when its measured
  marginal edge falls below its marginal cost or the decision deadline. More
  trades are not the goal; net profit is.
- **No forced action:** the platform never takes a negative-expectation trade,
  lowers a gate, raises a limit, fakes a fill or invents revenue to avoid a
  flat day.

### 43.4 Flat days and missed days

A flat day is allowed only when every centre has a recorded no-edge result and
the exploration quota result for the day is recorded. An untested lawful path
left on the table is a missed day.

- A missed daily target is recorded with its root cause, the missed
  opportunities and an owner.
- Every missed or flat day names at least one experiment to run by the next
  day. Three consecutive missed days, or two consecutive flat days with an
  untested path, trigger a mandatory strategy review with an independent
  reviewer.
- Loss days count against the same review rule. The platform reports them in
  full, with no smoothing.

### 43.5 Daily risk, honesty and conduct limits

The daily mandate never outranks the safety boundary:

- Daily loss budgets exist per centre and for the firm. A trip stops that
  centre for the day and is recorded. No model, agent or operator script may
  widen a loss budget, raise a limit or clear a trip to chase the daily target.
- The conduct rules of §34.8 and §38 apply with full force: no wash or
  self-trading, spoofing, layering, marking own marks, fake volume, fabricated
  revenue or manipulative conduct. Every action is lawful under a recorded
  rule.
- The daily report is computed from the ledger by code. Nobody edits booked
  profit, fills or costs by hand. A break between the report and the ledger
  blocks the report and opens an incident.
- No daily target, streak or bonus rule can weaken the paper-trading boundary.
  Any path that needs a live order, real money movement or external action is
  refused and recorded as `BLOCKED` (owner decision).

### 43.6 Daily profit completeness targets

- Every day ends with a daily profit report reconciled to the ledger.
- Every day has a net-positive action in at least one centre, or a recorded
  no-edge result from every centre and an explanation.
- Every day tests at least one new lawful hypothesis in simulation or shadow.
- Every miss has a root cause and a next-day experiment; streaks force review.
- Daily and rolling seven- and thirty-day net profit, hit rate and cost ratio
  are posted per centre and for the firm.
- Daily loss budgets and kill rules stop a losing centre without human action.
- The paper-trading boundary holds on every day of the mandate.
