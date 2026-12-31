# 07 — Intelligence Architecture

The integrated cognitive architecture, and the master table of the thirty
intelligence capabilities the brief names, each with its ten attributes. The
deep designs are [08](08-Metacognition.md) to
[13](13-Collective-Intelligence.md) and [29](29-Decision-Intelligence.md).
Model routing is [31](31-Model-Routing.md); the learning loop is
[32](32-Continuous-Learning.md).

## 1. Verdict

- **The platform is not short of kinds of intelligence. It is short of scored
  outcomes.** Fourteen crates carry the intelligence stack: 100,839 source
  lines and 1,520 test functions [V]. No forecast any of them made has been
  scored against a real outcome, because nothing is deployed
  ([README](README.md)). Blueprint v14.0 section 58.2 says it in its own
  words: scoring against the market's price exists in `qip-prediction` and
  nothing calls it, and the test-then-train loop is missing.
- **Class `IMPROVE`. One item is `P0`**: every forecast becomes a scored
  record ([11](11-World-Models.md)), and calibration decides how far any
  confidence is believed ([08](08-Metacognition.md)). It needs no model call
  and no new crate, and every other capability is unverifiable without it.
- **Each of the thirty is one of three things**: (a) a deterministic service,
  (b) a procedure over a rented model with a typed check on its output, or
  (c) deferred. By the table in section 5: twelve are (a), twelve pair (a)
  with (b), three are (b) alone, three are (c).
- **Six names promise more than can be built or tested**: metacognition,
  swarm, creative, inventive, adaptive and behavioral intelligence imply a
  self-aware, emergent or general faculty. Each is reframed as a measurable
  function. Swarm intelligence, as named, is `PX`.
- **Deterministic first (`BP4-D07`).** Coverage, valuation, limits, balances
  and eligibility are code. A model reads, extracts, drafts and criticizes.
  Confidence is arithmetic over evidence (ADR 0005), never a number a model
  reports about itself.
- **Do not build**: a cognitive-architecture crate, an agent per capability,
  a learned latent world model, a swarm, an autonomous negotiator, or more
  forecasters before the existing ones have a scored record. The four crates
  proposed in [102](102-Service-Catalog.md) are the ceiling.

## 2. What exists today

`TESTED` means a test exists in the workspace; none was run for this
document. Sizes are `find <crate>/src -name '*.rs'` piped to `wc -l` and a
count of `#[test]` attributes, read on 2026-12-30 [V].

| Thing | Path | State | Note |
|---|---|---|---|
| World model | `backend/crates/services/qip-world-model` | TESTED | 18,302 lines, 334 test functions [V]. Bitemporal graph, causal layer, feature store. Held in memory: after a restart the graphs start empty [V] |
| Reasoning | `backend/crates/services/qip-reasoning-engine` | TESTED | A hypothesis has no constructor that accepts a confidence [V]; `ChallengeKind` has thirteen deterministic attacks [V] (the crate text says twelve) |
| Prediction markets and scoring | `backend/crates/services/qip-prediction/src/scoring.rs` | TESTED alone | 255 lines, six tests. No caller outside the crate except a placeholder acceptance test that only names the functions [V] |
| Counterfactual twin | `backend/crates/services/qip-twin` | TESTED | Simulated money is a type that cannot be added to realized money |
| Agency contracts | `backend/crates/services/qip-agency` | TESTED | Structural causal model and eleven estimator kinds [V]. Nothing acts: every shipped adapter refuses (ADR 0114) |
| Evidence | `backend/crates/libs/qip-evidence` | TESTED | Evidence records and the fabric that weighs them |
| Gates and trial ledger | `backend/crates/services/qip-lifecycle` | TESTED | A gate never scores: one failing check fails it |
| Learning | `backend/crates/services/qip-learning-engine` | TESTED | Thesis grading, self-model, tournament, synthetic-credit forecast market, eight critics |
| Gap detection | `backend/crates/services/qip-expansion` | TESTED | Nine gap classes and a budgeted research queue. Nothing here acts |
| Confidence governor | `backend/crates/services/qip-survival/src/confidence.rs` | TESTED in-module | Seven triggers [V] (the module text says four), each a reason to size smaller and none to size larger. The crate has no `tests/` directory [V] |
| Cost router | `backend/crates/services/qip-cost-router` | TESTED | Nine rungs. A decision that needs determinism has no field a model fits in |
| Simulation | `backend/crates/services/qip-simulation-engine` | TESTED | Its counterparty agents record themselves as not calibrated: no real fill exists |
| Agents | `backend/crates/agents/qip-investment-agents`, `backend/crates/libs/qip-agents` | TESTED | `manifests::roster` builds 31 manifests [V]; the crate text says eighteen |
| Composition | `backend/crates/runtime/qip-kernel/src/platform.rs` | TESTED | 52,165 lines in one file [V]. LEARN grades theses and hands weights back to REASON |
| The intelligence stack | v14.0 sections 52 and 65 to 68 | DOCUMENTED | Layers P1 to P5, C1 to C6, D1 to D4, M1 to M5, each with a proof. No proof has run on real data |
| Intelligence for deals and owned companies | none found | — | [02](02-Existing-Architecture-Audit.md) |

Absence is stated only after a case-insensitive search of `backend/crates`:
game theory, swarm, synergy, data room, investment memo, scenario planning
and signpost matched no file; "negotiation" matched protocol negotiation
only [V].

## 3. Design

One loop, and three kinds of component inside it. A model procedure sits
between deterministic services and never beside the decision: what it writes
passes a typed check or reaches no table.

```mermaid
flowchart TB
    subgraph SENSE["Perception: deterministic services"]
        S1["Ingest with two times and a licence record"]
        S2["Evidence with provenance"]
    end
    subgraph STATE["State: the world model"]
        K1["Bitemporal graph and features"]
        K2["Causal claims with a standing"]
    end
    subgraph THINK["Cognition: model procedures behind typed checks"]
        T1["Read, extract, draft"]
        T2["Forecast with interval and baseline"]
        T3["Panel weighted by scored record"]
    end
    subgraph DECIDE["Decision: deterministic"]
        D1["Options, one of them to do nothing"]
        D2["Independent challenge"]
        D3["Sizing and limits"]
        D4["Authorization by level"]
    end
    subgraph META["Metacognition: arithmetic"]
        M1["Forecast ledger"]
        M2["Outcome and score"]
        M3["Calibration and weights"]
        M4["Abstain or ask"]
    end
    S1 --> S2
    S2 --> K1
    K1 --> T1
    K2 --> T2
    T1 --> T2
    T2 --> T3
    T2 --> M1
    T3 --> D1
    D1 --> D2
    D2 --> D3
    D3 --> D4
    D4 --> REC["Decision record in the event log"]
    REC --> CF["Replay and counterfactual"]
    REC --> M2
    CF --> M2
    M1 --> M2
    M2 --> M3
    M3 -->|"weights"| T3
    M3 -->|"confidence that can only shrink size"| D3
    M3 --> M4
    M4 -->|"gap worth closing"| S1
```

| v14.0 layer | In this design | Service | Form |
|---|---|---|---|
| P1 to P5 perception | Ingest, clean, resolve identity, compute features | `svc.data.ingest`, `svc.data.quality`, `svc.know.graph` | (a) |
| C1 prediction, C2 uncertainty | The forecast ledger: interval and baseline on every forecast | `svc.ai.evals` | (a) |
| C3 cause | Causal claims that carry a refutation | `svc.know.graph`, `svc.res.lab` | (a) and (b) |
| C4 world model | Bitemporal state; the twin | `svc.know.graph`, `svc.sim.twin` | (a) |
| C5 reasoning, C6 planning | Procedures over a rented model | `svc.ai.agents`, `svc.ai.gateway` | (b) |
| D1 to D4 decision | The lifecycle in [29](29-Decision-Intelligence.md) | `svc.risk.challenge`, `svc.sec.authority`, `svc.fin.portfolio` | (a) |
| M1 to M4 metacognition | Calibration, weights, drift, the gap register | `svc.ai.evals`, `svc.res.lab` | (a) |
| M5 self-improvement | Out of scope here: [75](75-Autonomous-Evolution.md) | `svc.eng.factory` | — |

v14.0's rule of layers is kept: a layer must beat the layer below before
anything is built on it, and under every layer sits a check that never goes
to a model.

| Version | What runs | What it has to show |
|---|---|---|
| A | Forecast ledger and calibration; the decision record; panel weights from the record; deterministic valuation and coverage; preparation briefs | Every material decision has a forecast, a challenge and, later, a score |
| B | Experiments in an owned company; counterfactuals for business decisions; the quarterly frozen copy | Each layer beats the one below, or is switched off |
| C | Calibration per owned company; shared lessons under classification rules | The record survives a reader who did not write it |

## 4. Contracts

This document owns no event, path or table. The ledger is declared in
[11](11-World-Models.md), calibration in [08](08-Metacognition.md), causal
claims in [09](09-Causal-Intelligence.md), replay and counterfactual records
in [10](10-Counterfactual-Intelligence.md), briefs and signposts in
[12](12-Strategic-Intelligence.md), panel sessions in
[13](13-Collective-Intelligence.md) and the decision record in
[29](29-Decision-Intelligence.md).

## 5. Brief coverage

The brief gives three lists: thirty capabilities, ten attributes for each,
and thirteen things the platform should continuously understand. The first
two are the tables below, one row per capability in the brief's words and one
column per attribute. The third is the table in section 5 of
[08](08-Metacognition.md). Verdicts in the technology column are quoted from
[100](100-Technology-Selection.md).

### 5.1 Purpose, practical implementation, available technologies

| Capability | Purpose | Practical implementation | Available technologies |
|---|---|---|---|
| Metacognition | Know how far each forecast, component and model can be believed, and act on it | (a) Forecast ledger, calibration by category and horizon, weights from the scored record, an abstention rule. Gives the `qip-prediction` scorer a caller | Conformal prediction (ADOPT), statistical forecasting (ADOPT), Bayesian inference (ADOPT) |
| Causal intelligence | Separate a cause from a coincidence where an intervention is possible, and say so where it is not | (a) Estimators in `qip-agency` that label their own identification; the causal layer in `qip-world-model`. (b) A model drafts the diagram; the check demands mechanism, identification and a refutation | Causal AI (TRIAL), DoWhy (TRIAL, sandbox), EconML (ASSESS) |
| Counterfactual intelligence | Price the decision not taken and replay the one that was | (a) `qip-twin`: alternatives fixed at decision time and settled later; replay by decision identifier from the event log | The in-tree twin and simulator; the hash-chained log |
| World models | Hold what is believed, when it was true and when it was known, and forecast from it | (a) `qip-world-model`, extended with business entities | World models (IMPROVE existing), PostgreSQL (ADOPT), statistical forecasting (ADOPT) |
| Economic intelligence | Track the rates, credit conditions and demand that change a deal or a company's outlook | (a) Official series as first published, in the feature store. (b) A model summarizes a release, with citations | Public registries and statistics as data (ADOPT), statistical forecasting (ADOPT) |
| Strategic intelligence | Prepare the owner for a negotiation or a competitive move by reasoning about what others will do | (b) A model fills a typed game form. (a) A small solver and a sensitivity pass. The output is a preparation document | Mathematical optimization (ADOPT), foundation models (ADOPT), neuro-symbolic AI (TRIAL) |
| Temporal intelligence | Keep "when true" apart from "when known", and match a forecast's horizon to the decision's | (a) Two times on every record, as-of views, a five-horizon lattice, a timeline that refuses an effect before its cause. All exist | In-tree; PostgreSQL (ADOPT) validity intervals |
| Epistemic intelligence | Know where each belief came from, how independent its support is, and what is missing | (a) Evidence records, grouping by origin, source trust, contradiction records; a gap register tied to decisions | Retrieval-augmented generation (ADOPT), hybrid retrieval (ADOPT) |
| Collective intelligence | Get a better answer from several independent members than from the best one, and notice when they disagree | (b) Members answer alone. (a) Aggregation by each member's scored record; disagreement slows the decision | In-tree `qip-agents`; AutoGen, CrewAI and LangGraph are HOLD |
| Swarm intelligence | As named: problem solving that emerges from many simple agents. Reframed: bounded parallel search with every trial counted | (c) Not built as named. The measurable remainder is the capped search in `qip-evolution` | Evolutionary computation (KEEP, bounded), multi-agent reinforcement learning (HOLD) |
| Creative intelligence | Produce candidate hypotheses, strategies and options for a filter to judge | (b) A model proposes inside a typed grammar; every candidate is charged to the trial ledger | Foundation models (ADOPT), evolutionary computation (KEEP, bounded), genetic programming (HOLD) |
| Inventive intelligence | As named: originate a new method or product. Reframed: a ranked list of gaps and a build-or-not memo | (c) Not built as named. Gap detection and ranking exist in `qip-expansion` | Foundation models (ADOPT), meta-learning (HOLD) |
| Analogical reasoning | Find past cases like this one and report what happened in them | (a) Bounded nearest-neighbour recall over recorded episodes. (b) A model explains the match; outcome figures come from the record | Hybrid retrieval (ADOPT), pgvector (ADOPT) |
| Behavioral intelligence | Anticipate the usual errors of counterparts and of the owner's own judgement | (b) A bias checklist applied in the challenge step and in negotiation preparation. No model of a named person | Foundation models (ADOPT); the in-tree counterparty agents are synthetic |
| Geospatial intelligence | Use location: where a business's customers, competitors and sites are | (c) Deferred. When a decision needs it, a join of addresses to public statistics | PostgreSQL (ADOPT), public registries and statistics as data (ADOPT) |
| Computational intelligence | Answer with the cheapest computation that can: rule, statistic, solver, then model | (a) The nine-rung ladder in `qip-cost-router`; `qip-numerics`; solvers | Mathematical optimization (ADOPT), OR-Tools (TRIAL), CVXPY (TRIAL, sandbox) |
| Scientific intelligence | Turn a question into a hypothesis with a falsifier, test it once on held-out data, count every trial | (a) The trial ledger and gates in `qip-lifecycle`; the held-out falsifier in `qip-world-model` | Optuna (TRIAL, sandbox), PyMC (TRIAL, sandbox), probabilistic programming (TRIAL) |
| Organizational intelligence | Know which role does what, who may veto, and whether the roster is safe as a set | (a) Manifests and roster validation in `qip-agents`; a roster cap; delegation depth one | In-tree |
| Regulatory intelligence | Know which rules apply before acting: data licences, lending criteria, securities limits | (a) Licence records, and rule tables with a source and a read date. (b) A model drafts the difference when a rule changes, for a person to confirm | Retrieval-augmented generation (ADOPT), structured outputs (ADOPT) |
| Opportunity intelligence | Notice and rank opportunities, with restraint | (a) Detectors with base rates and novelty; screening rules for deals. (b) A model extracts a listing into a schema | Small language models (ADOPT), structured outputs (ADOPT), active learning (TRIAL) |
| Adaptive intelligence | Notice that the world or the inputs changed, and respond by shrinking first | (a) Error and input drift detectors; demotion without a person. No weights that rewrite themselves | Statistical forecasting (ADOPT), continual learning (ASSESS) |
| Financial intelligence | Read statements, normalize earnings, compute coverage and value | (a) Arithmetic in code. (b) A model says where a figure stands in a document and code reads it there ([50](50-Financial-Due-Diligence.md) section 3.3); reconciliation rejects what does not balance | Multimodal AI (TRIAL), document extraction with reconciliation (TRIAL), structured outputs (ADOPT) |
| Competitive intelligence | Know the competitors of a target or an owned company, and their likely moves | (b) A model reads permitted public sources into a typed competitor record with citations | Retrieval-augmented generation (ADOPT), public registries and statistics as data (ADOPT) |
| Business intelligence | Report an owned company's indicators against plan | (a) Queries over the company's ledger, read-only | DuckDB (ADOPT), PostgreSQL (ADOPT), read-only accounting integrations (ASSESS in B) |
| Entrepreneurial intelligence | Decide build, buy, partner, invest, license or reject for a revenue line | (b) A memo with demand evidence. (a) A test, a cap, a date and a kill rule for each route | Bayesian inference (ADOPT) for small samples |
| Negotiation intelligence | Prepare ranges, concessions and a walk-away before the owner negotiates | (a) A reservation value from valuation and financing arithmetic. (b) A model drafts positions and counter-arguments. Nothing is sent | Mathematical optimization (ADOPT), foundation models (ADOPT) |
| Operational intelligence | Know whether operations are healthy and where the bottleneck is | (a) Objectives and level-shift detection for the platform; indicators and scheduling for a company | OpenTelemetry (KEEP), OR-Tools (TRIAL) |
| Capital allocation intelligence | Put each dollar where evidence-weighted return after cost is highest, reserves first | (a) Pools, transfer rules, sizing on a lower confidence bound, a hurdle | Mathematical optimization (ADOPT), OR-Tools (TRIAL) |
| Corporate development intelligence | Work a pipeline of purchases, add-ons and exits against a stated thesis | (a) A deal state machine. (b) Memo drafting and preparation briefs | PostgreSQL (ADOPT) state machines; Temporal (ASSESS) |
| Business transformation intelligence | Choose value-creation initiatives and measure whether each worked | (a) An initiative record with a baseline, an owner and a measured result. (b) Experiment design where a control exists | Causal AI (TRIAL) |

### 5.2 Data requirements, dependencies, expected benefits, limitations

| Capability | Data requirements | Dependencies | Expected benefits | Limitations |
|---|---|---|---|---|
| Metacognition | Every forecast with both its times, its baseline and its resolved outcome | `svc.ai.evals`, `svc.obs.audit`; the ledger in 11 | Confidence that means something; smaller size where the record is thin | Needs resolved outcomes, which are few and slow for acquisitions. Self-awareness in any stronger sense cannot be specified or tested |
| Causal intelligence | Unit-level outcomes with the assignment recorded; a company's pricing, staffing and marketing records | An owned company; `svc.res.lab`; `svc.res.sandbox` (`OD-17`) | Stops crediting an action with what would have happened anyway | Observational market data rarely identifies an effect [A]. Samples in a small business are small |
| Counterfactual intelligence | Decision records with their versions; the state as of the decision; the realized path | `svc.sim.twin`, `svc.obs.audit`; the decision record in 29 | Tells a calibrated gate from one that is merely shut | A counterfactual is a model output, never an observation. The fill model has met no real fill |
| World models | Entities, relations and series, each with two times and a source | `svc.know.graph`, `svc.data.store`, `svc.data.quality` | Point-in-time answers from one place | Held in memory and not rebuilt after a restart [V]; no deal, lender or statement kind. A model of the world is not the world |
| Economic intelligence | Official series with their vintages; the lending programme's rate ceiling and fee (`R-54` to `R-56`), with a lender's own quote still unknown (`R-40`) | `svc.data.ingest`, `svc.know.graph` | Inputs to financing stress and to base rates | Macro forecasts are weak [A]; they are used as scenarios, not predictions |
| Strategic intelligence | Deal facts, comparable terms, a counterpart's public business facts | `svc.acq.structuring`, `svc.acq.financing`, `svc.risk.challenge` | Reservation price, walk-away and concessions thought through beforehand | Payoffs are estimates and the answer is sensitive to them [A] |
| Temporal intelligence | Two timestamps on every record; a knowable date for every document | `svc.know.graph`, `svc.data.store` | No look-ahead; calibration by horizon | Restatements and undated documents need a rule for the knowable instant |
| Epistemic intelligence | Provenance on every claim: source, document, span, origin | `svc.sec.guard`, `svc.know.graph`, `svc.data.catalog` | Copies of one report count once; missing evidence becomes visible | Independence between sources is hard to establish; provenance can be forged upstream |
| Collective intelligence | Each member's scored record by category | `svc.ai.agents`, `svc.ai.gateway`, `svc.ai.evals` | Lower error when members differ; disagreement as a warning | Members on one rented model err together [A]; cost scales with members |
| Swarm intelligence | None | `svc.res.lab` | None shown over a capped panel | Emergent behaviour cannot be specified, attributed or tested; cost grows with the population |
| Creative intelligence | Earlier hypotheses and recorded null results | `svc.res.lab`, `svc.ai.gateway` | Wider option sets | Generating is cheap and selecting is the hard part; each candidate raises the bar |
| Inventive intelligence | Gap observations and failure records | `svc.res.lab`, `svc.ops.ventures` | Gaps chosen by value, not by ease | Invention cannot be scheduled. Public experiments with language-model traders ended in losses (`R-32`) |
| Analogical reasoning | Episodes and deals with their outcomes | `svc.know.memory` | Base rates from precedent; lessons reused | Few cases; similarity is not cause; survivors are over-represented [A] |
| Behavioral intelligence | The owner's own past decisions; only what a counterpart has made public | `svc.risk.challenge`, `svc.acq.structuring` | Fewer avoidable errors in sizing and at the table | Predicting one person is unreliable [A]; profiling people has privacy and conduct limits |
| Geospatial intelligence | Addresses and public area statistics | `svc.data.ingest`, `svc.know.graph` | Local market size in commercial diligence | No decision at this size is changed by paid imagery [A] |
| Computational intelligence | Cost and correctness per rung | `svc.ai.gateway`, `svc.acct.finops` | A falling cost per correct decision | The rung costs in the tree are stated assumptions, not measurements |
| Scientific intelligence | Held-out data; the lifetime trial count per family | `svc.res.lab`, `svc.res.sandbox` | "No discovery" becomes a normal, cheap result | Low power on few observations; slow |
| Organizational intelligence | Manifests and run records | `svc.ai.agents`, `svc.sec.policy` | Separation of duties that is structural | The roster outgrew its own documentation; people in an owned company are not manifests |
| Regulatory intelligence | Primary rule text with dates; the rows of [112](112-Research-References.md) | `svc.data.catalog`, `svc.acq.financing`; counsel (`OD-13`) | No deal modelled on a superseded rule | Not legal advice; summaries disagreed until the agency's own text was read (`R-58`, `R-63`); one jurisdiction |
| Opportunity intelligence | Listings from lawful channels (`BP4-D10`); market data | `svc.acq.sourcing`, `svc.acq.screening`, `svc.fin.strategies` | The owner reads fewer, better candidates | Poor listings; channel terms not yet read (`R-22`, `R-46`) |
| Adaptive intelligence | Errors over time; input distributions | `svc.ai.evals`, `svc.risk.market` | Size is cut before the loss | A change in the link between inputs and outcomes is not measured today (v14.0 section 51.6); adapting can chase noise |
| Financial intelligence | Statements, tax returns and bank records the seller supplies | `svc.acq.valuation`, `svc.acq.financing`, `svc.data.documents` | A maximum supportable purchase price; refused deals | Fraud in documents; extraction error; an accountant is still needed (`OD-13`) |
| Competitive intelligence | Public sites where terms allow; registries | `svc.sec.guard`, `svc.acq.diligence`, `svc.ops.company` | Context for commercial diligence and pricing | Thin public data on small private firms; collection limits (`R-21`) |
| Business intelligence | The company's books | An owned company; `svc.ops.company` | Early warning on cash and covenants | No company is owned; a company's own data may be poor |
| Entrepreneurial intelligence | Demand tests and costs | `svc.ops.ventures`, `svc.acct.finops` | Routes killed earlier | Finding buyers is the hard part, and technology helps it least (v14.0 section 63) |
| Negotiation intelligence | The deal model; published multiples (`R-13`, `R-14`) | `svc.acq.structuring`, `svc.acq.relationships` | Discipline at the table | The counterpart is not a model |
| Operational intelligence | Telemetry; a company's operating records | `svc.obs.slo`, `svc.ops.company` | Shorter outages; better schedules | Nothing runs, so nothing is observed |
| Capital allocation intelligence | Pool balances; the proven edge of each use | `svc.acct.capital`, `svc.risk.enterprise`; `OD-04` | The business is never bet | Expected returns are the weak input; a move between pools is L5 |
| Corporate development intelligence | The pipeline; comparable transactions | `svc.acq.pipeline`, `svc.ctl.workflow`; `OD-01` | Fewer dead-end deals | Roughly half of searchers never buy a company [V] (`R-16`, `R-17`) |
| Business transformation intelligence | Baselines from an owned company | An owned company; `svc.ops.transformation` | Synergies measured instead of assumed | No company is owned; samples are small |

### 5.3 Operating expenses, validation methodology, implementation priority

No price is invented: where a cost has a published unit it cites
[112](112-Research-References.md), and otherwise it names the driver.

| Capability | Operating expenses | Validation methodology | Implementation priority | Class | State today | Detail |
|---|---|---|---|---|---|---|
| Metacognition | No model call: rows and a scheduled job. The real cost is collecting outcomes | Interval coverage inside its band; a planted miscalibration is detected; score against the baseline with a standard error | P0 | IMPROVE | TESTED for theses in the simulated cycle; the market-relative scorer has no caller | [08](08-Metacognition.md) |
| Causal intelligence | Sandbox compute; the income forgone on a held-out group | Each claim survives its refutation tests; a planted effect is recovered and a planted spurious one refused | P1 to refute a mechanism; P2 for experiments | IMPROVE | TESTED; no experiment has run on a real unit | [09](09-Causal-Intelligence.md) |
| Counterfactual intelligence | Compute per replay; storage | A replayed decision reproduces its recorded output; a planted look-ahead is refused | P1 | IMPROVE | TESTED for paper orders; none for deals | [10](10-Counterfactual-Intelligence.md) |
| World models | Storage; no model call for state | A replay finds no record used before it was knowable; forecasts beat the naive baseline | P1 | IMPROVE | TESTED on market fixtures; no listing, deal or lender kind | [11](11-World-Models.md) |
| Economic intelligence | Public sources carry no licence fee [A]; storage | First-published values are kept; scenario ranges contained the realized value | P1 | IMPROVE | TESTED: connectors for two central-bank rate series and reference exchange rates [V]; no lending or demand series | [11](11-World-Models.md), [14](14-Global-Data-Intelligence.md) |
| Strategic intelligence | Tokens per brief (`R-25`); the owner's reading time | Each brief's predictions of counterpart behaviour are scored afterwards | P2 | ADD | DOCUMENTED; a search found no code | [12](12-Strategic-Intelligence.md) |
| Temporal intelligence | Negligible | A planted future record is refused at every reader | P1 | KEEP | TESTED | [11](11-World-Models.md), [23](23-Data-Architecture.md) |
| Epistemic intelligence | Storage; tokens where a model extracts claims | Five copies of one release count once; a planted poisoned source is flagged | P1 | IMPROVE | TESTED | [08](08-Metacognition.md) |
| Collective intelligence | Tokens multiplied by members (`R-25`) | The weighted panel beats its best member on resolved questions, or it is switched off | P1 | IMPROVE | TESTED; unproven on real outcomes | [13](13-Collective-Intelligence.md) |
| Swarm intelligence | Not spent | It would have to beat random search at the same trial budget | PX | RESEARCH | No code | [13](13-Collective-Intelligence.md) |
| Creative intelligence | Tokens per batch of candidates | Share of candidates that survive the holdout once every trial is counted, against random generation | P2 | KEEP | TESTED as the strategy grammar | [33](33-Scientific-Discovery.md) |
| Inventive intelligence | Tokens | Gaps it chose add more than gaps chosen at random (v14.0 layer M4) | P3 | RESEARCH | TESTED as gap ranking; proposals stop at a record | [74](74-Capability-Expansion.md) |
| Analogical reasoning | Embedding and retrieval | Precision on a fixed labelled set; forecasts with precedent beat forecasts without | P2 | IMPROVE | TESTED as episodic recall | [26](26-Institutional-Memory.md) |
| Behavioral intelligence | Tokens; the owner's time | Share of pre-mortem items later observed | P2 | ADD | TESTED as synthetic market counterparties only | [12](12-Strategic-Intelligence.md) |
| Geospatial intelligence | None until used; imagery price unknown [U] | Address match rate on a labelled sample | P3 | DEFER | IMPLEMENTED: one weather connector; the imagery connector declares itself blocked | [14](14-Global-Data-Intelligence.md) |
| Computational intelligence | It is the control on every other expense | Cost per correct call by rung; a check that needs determinism cannot reach a model | P1 | KEEP | TESTED | [31](31-Model-Routing.md), [35](35-Mathematical-Intelligence.md) |
| Scientific intelligence | Compute; the sandbox | A planted null strategy is rejected; the trial count only rises | P1 | KEEP | TESTED | [33](33-Scientific-Discovery.md) |
| Organizational intelligence | None beyond the agents' own | An unsafe roster does not start; removing a member drops its scope from coverage | P1 | KEEP | TESTED | [13](13-Collective-Intelligence.md), [27](27-Agent-Organization.md) |
| Regulatory intelligence | Tokens per rule change; adviser fees unknown [U] (`R-42`) | Every rule row carries a source and a read date; a row past review blocks its use | P1 | IMPROVE | TESTED for data licences; none for lending rules | [90](90-Compliance-Governance.md) |
| Opportunity intelligence | Tokens per listing on the small tier (`R-25`) | Precision of the top-ranked against the owner's labels; a sample of the rejected is reviewed | P1 | IMPROVE | TESTED for markets; none for deals | [29](29-Decision-Intelligence.md), [47](47-Deal-Origination.md) |
| Adaptive intelligence | None: statistics | A planted change cuts size before the loss in at least half the cases (v14.0 layer M3) | P1 | IMPROVE | TESTED for error and input drift | [08](08-Metacognition.md), [32](32-Continuous-Learning.md) |
| Financial intelligence | Tokens per document; a quality-of-earnings report (`R-19`) | Extraction reconciles to the statements; coverage arithmetic holds under property tests | P1 | ADD | TESTED for instruments; none for a private company | [29](29-Decision-Intelligence.md), [49](49-Business-Valuation.md) |
| Competitive intelligence | Tokens; the owner's calls | Every claim cites a source and a span; a sample is checked by hand | P2 | ADD | No code | [12](12-Strategic-Intelligence.md), [51](51-Commercial-Due-Diligence.md) |
| Business intelligence | Storage | Reports reconcile to the ledger | P2 | ADD | No code | [62](62-Portfolio-Company-Operations.md) |
| Entrepreneurial intelligence | Tokens; a capped test budget | Every route has a test, a cap, a date and a verdict | P2 | ADD | DOCUMENTED in v14.0 | [70](70-Business-Creation.md) |
| Negotiation intelligence | Tokens per brief | The outcome fell inside the prepared range; the owner's rating of the brief | P1 for ranges; P2 for the game form | ADD | No code | [12](12-Strategic-Intelligence.md), [59](59-Negotiation-Intelligence.md) |
| Operational intelligence | The telemetry store, price unknown [U] | A planted fault is detected | P1 for the platform; P2 for a company | KEEP | TESTED as types; nothing runs | [91](91-Observability-SRE.md), [62](62-Portfolio-Company-Operations.md) |
| Capital allocation intelligence | None | Sums are exact; nothing is sized above its lower bound; every use clears the hurdle (`R-33`) | P1 | IMPROVE | TESTED for strategies; none across pools | [29](29-Decision-Intelligence.md), [72](72-Enterprise-Capital-Allocation.md) |
| Corporate development intelligence | Tokens; advisers (`OD-13`) | Stage conversion and time in stage, against the forecast | P1 | ADD | No code | [12](12-Strategic-Intelligence.md), [45](45-Private-Equity-Architecture.md) |
| Business transformation intelligence | The owner's and the operator's time | Each initiative has a baseline, an owner and a measured result | P2 | ADD | No code | [60](60-Business-Transformation.md), [09](09-Causal-Intelligence.md) |

## 6. Controls and authorization

| Action | Level | Note |
|---|---|---|
| Read, extract, score, calibrate | L1 | Observation |
| Forecast, simulate, replay, price an alternative, run a sandbox analysis | L2 | Inside an approved budget |
| Lower a weight, abstain, demote a member or a model | L3 | Reversible, by a deterministic rule, in the tightening direction only |
| Raise a weight above its scored record | none | No level grants it: the weight is computed, and has no setter |
| Change a scoring rule, a calibration band or an abstention threshold | L5 | "Changes to independent evaluation controls" is on the protected list of [86](86-Autonomy-Authorization.md), in either direction |
| Add a roster member, or change a member's permissions | L5 | "Agent permission changes" is protected; the cap is in [13](13-Collective-Intelligence.md) |
| Anything that reaches a person or an account outside the platform | none here | The output is a document. Sending it is the owner's act at L5 (`BP4-D06`) |

Protected: the forecast ledger is append-only; what scores is a different
principal from what forecasts; an outcome never comes from the forecaster.
Deal documents keep their classification through every procedure, and only a
model tier the owner accepted may read them (`BP4-D22`, `OD-12`). If the
inference plane stops, the deterministic services continue and model steps
queue ([102](102-Service-Catalog.md) section 6). If scoring stops, weights
decay toward zero and are never frozen high.

## 7. Cost and value

- **Drivers**: tokens for the (b) procedures, the owner's minutes for
  outcomes no feed resolves, and storage. The (a) services cost compute
  only. The unit that matters is dollars per correct decision by rung, which
  `qip-cost-router` already computes from its own ledger.
- **Scale** [E], from the published prices in `R-25`: a procedure that reads
  20,000 tokens and writes 2,000 costs 0.02 × 0.10 + 0.002 × 0.50 = 0.003
  dollars on the small tier and 0.02 × 2 + 0.002 × 10 = 0.06 on the balanced
  tier. A five-member panel on the balanced tier costs 5 × 0.06 = 0.30: one
  hundred small-tier reads. Breadth is what costs, not scoring.
- **Value hypothesis**: the cheapest improvement available is to stop being
  wrong with confidence. A scored record is also the only asset here that a
  lender, an investor or a buyer of the business could inspect.
- **Stop condition**: a capability that does not beat the layer below it
  inside its trial budget is switched off and the layer below carries on.
  Two quarters without beating the frozen copy stops new features
  (v14.0 section 63).

## 8. Validation

- `python3 docs/blueprint-v4-second-review/tools/bp4.py items 3` names every capability,
  attribute and understanding as found.
- Tests to write, named for the property: `a_forecast_used_by_a_decision_has_a_ledger_row_older_than_the_decision`,
  `a_model_output_that_fails_its_typed_check_reaches_no_table`,
  `a_capability_classed_deterministic_cannot_route_to_a_model`. The third
  already has a structural form for orders in
  `backend/crates/runtime/qip-kernel/tests/pretrade_determinism.rs`.
- Measures: the share of material decisions with a recorded forecast, target
  all of them (v14.0 section 51.10); v14.0's proof for each layer, run on a
  schedule and shown on the owner's page ([98](98-Performance-Metrics.md)).
- A mutation that removes a typed check must make the second test fail; one
  that lets a decision cite a forecast issued after it must fail the first.

## 9. Risks and open questions

Scenarios are developed in [97](97-Failure-Scenarios.md).

| Risk | Effect | Control |
|---|---|---|
| A capability name becomes a crate or an agent | Breadth grows again with no income | The form column above; no new crate; roster cap in [13](13-Collective-Intelligence.md) |
| Scores on simulated outcomes are read as evidence | Confidence that nothing real supports | Simulated and real outcomes are different types and are never pooled |
| A model's output is treated as a fact | A hallucinated figure reaches a decision | The typed check, the citation rule and reconciliation in [29](29-Decision-Intelligence.md) |
| Too few outcomes for statistics in acquisitions | Calibration that never arrives | Use the base rate; state the count; never report a rate below the minimum sample |
| The classification of a capability here is wrong | Work is deferred that a decision needed | Revisit a row when a named decision depends on it, through [85](85-Independent-Challenge.md) |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-100 | Does the owner accept that six capabilities are reframed as measurable functions and that swarm intelligence is not built as named? | Owner | The intelligence epics in [108](108-Prioritized-Backlog.md) |
| Q-101 | Which forecast categories get a ledger first: event contracts, deal screens, the platform's own cost and time estimates, or valuation ranges? | Owner, on the recommendation in [11](11-World-Models.md) | Phase 1 |
