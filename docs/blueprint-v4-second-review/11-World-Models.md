# 11 — World Models

What the platform believes about the world, when each belief was true and
when it became knowable, and the forecast ledger that tests those beliefs
against what happened. Temporal and economic intelligence are developed
here. The graph's schema is in [25](25-Knowledge-Graph.md); twins are in
[34](34-Digital-Twins.md); calibration is in [08](08-Metacognition.md).

## 1. Verdict

- **The world model is the strongest part of the stack, and it has never
  been tested the way a world model must be: by forecasts scored against
  what happened.** It is 18,302 lines with 334 test functions [V]. Without a
  scored forecast it is a well-kept database.
- **Two defects, both fixable.** It lives in memory: after a restart the
  evidence is rebuilt from the log and the graphs are not, and its snapshot
  is by its own description "a citation, never state" [V]. Its vocabulary is
  that of listed markets: eighteen entity kinds, none of them a business for
  sale, a deal, a lender or a lessor [V].
- **Class `IMPROVE`. Three steps in order**: the forecast ledger (`P0`);
  persistence in PostgreSQL with validity intervals, so that "what did we
  know then" survives a restart (`P1`, `BP4-D08`, which waits on the record
  that admits a relational store, `Q-134`); the vocabulary of a private
  company as rows of the same graph, when the acquisition plane needs it
  (`P1`).
- **Learned latent world models stay on hold**, as
  [100](100-Technology-Selection.md) records. They need long, dense
  experience of a stable environment; this enterprise has few, slow and
  dissimilar outcomes. Their predictions cannot be traced to a source. And
  nothing they would replace has yet been shown to beat a naive forecast.
- **Do not build**: a graph database beside PostgreSQL, a second graph for
  businesses, a population of world models for companies, a simulator of the
  economy, or a macro forecast presented as a prediction.

## 2. What exists today

`TESTED` means a test exists; none was run for this document.

| Thing | Path | State | Note |
|---|---|---|---|
| Bitemporal graph | `backend/crates/services/qip-world-model/src/graph.rs`, `relationship.rs` | TESTED | Eight node kinds, eighteen entity kinds, twenty-four relationship kinds [V], supplier, customer and competitor among them |
| Point-in-time feature store | `backend/crates/services/qip-world-model/src/features.rs` | TESTED | A read takes both times or is refused; 512 observations a series [V] |
| Causal layer | `causal.rs`, `granger.rs`, `confounder.rs`, `falsification.rs`, `inference.rs` in the same crate | TESTED | [09](09-Causal-Intelligence.md) |
| Forecast lattice and its calibrator | `backend/crates/services/qip-world-model/src/lattice.rs` | TESTED | Five fixed horizons, from milliseconds to quarters and years [V] |
| Present-state filters | `backend/crates/services/qip-world-model/src/now.rs` | TESTED | Filtering with freshness decay |
| A population of world models | `federation.rs`, `spawning.rs` in the same crate | TESTED | Arbitration always carries a record of disagreement |
| Snapshots | `backend/crates/runtime/qip-kernel/src/world_snapshot.rs` | TESTED | A version and a digest per domain. "A restarted platform starts from an empty world model and does not rebuild the graphs from the log" [V] |
| Entity resolution | `backend/crates/services/qip-entity-resolution` | TESTED | Used by the graph |
| Supply-network twin | `backend/crates/services/qip-twin/src/business.rs` | TESTED | [10](10-Counterfactual-Intelligence.md) |
| Official rate series | `backend/crates/services/qip-market-ingestion/src/connectors/ecb_key_rates.rs`, `nyfed_effr.rs`, `frankfurter_rates.rs` | TESTED | Seven connector manifests exist in all [V]. Nothing is deployed |
| One ledger for every forecast | — | Absent | Theses, lattice forecasts and tournament entries are scored in three places with three record types |
| Vocabulary of a private company and a deal | — | Absent | `Listing` in the tree is a security's or a simulated product's; capital structure is typed for listed companies only, in `backend/crates/libs/qip-financial/src/company.rs` [V] |
| Learned latent world model | — | Absent, and held | |

## 3. Design

```mermaid
flowchart TB
    SRC["Evidence: source, valid time, knowable time"]
    subgraph STATE["State: what is believed"]
        G["Bitemporal graph"]
        FS["Feature store: value as of an instant"]
        CG["Causal layer: edges with a standing"]
    end
    subgraph DYN["Dynamics: how state is expected to change"]
        NB["Naive and statistical forecasters"]
        LT["Fixed horizons"]
        TW["Twin: simulated paths, labelled synthetic"]
    end
    subgraph TEST["Test: the forecast ledger"]
        FI["Forecast: interval, baseline, inputs as of"]
        FO["Outcome and score"]
    end
    SRC --> G
    SRC --> FS
    G --> NB
    FS --> NB
    CG --> NB
    NB --> LT
    LT --> FI
    TW --> FI
    FI --> FO
    FO -->|"calibration"| MC["Metacognition"]
    FO -->|"an edge that keeps failing is retired"| CG
```

### 3.1 The forecast record

One typed record for every forecast, whatever produced it. A forecast with
no baseline, no resolution rule or no interval is refused at issue. So is one
whose inputs became knowable after the instant it claims, which the existing
scorer already refuses for a market quote [V].

| Field | Rule |
|---|---|
| Question | Typed: a category, a subject, and a resolution rule naming who or what resolves it |
| Issued at | The knowable instant, before the outcome. Never edited |
| Inputs as of | The instant and a digest of the features and versions read |
| Point and interval | The interval states its level. A point alone is refused |
| Baseline | The market's price, a naive forecast or a published base rate, recorded with the forecast |
| Forecaster | Component and version; a model tier where one was used |
| Money kind | Simulated or real: never pooled (`BP4-D14`) |
| Used by | Not stored here. The decision record lists the forecasts it used ([29](29-Decision-Intelligence.md)), so a ledger row is never edited |

The first categories, in the order they can produce outcomes. This is the
recommendation behind `Q-101`.

| Category | Baseline | Resolves in | Needs |
|---|---|---|---|
| The platform's own cost and time estimate for a task | Median of earlier tasks of the class | Days | Nothing outside the platform |
| An event contract, simulated only | The market's price | Days to months | A licensed feed; the scorer exists |
| A listing will pass the owner's review | The share that passed before | Days | The owner's labels |
| Normalized earnings and a value range | Published multiples (`R-13`, `R-14`) | Months | A completed diligence |

### 3.2 Temporal intelligence: the knowable instant

Two times on every record is the existing rule. What an acquisition adds is
documents whose dates are not the dates they became known.

| Record | Valid time | Knowable time |
|---|---|---|
| Market observation | The venue's timestamp | Arrival |
| Official statistic | The reference period | Publication of that vintage. A revision is a new row, never an overwrite |
| A seller's financial statement | The period it covers | The day the platform received it, not the statement date |
| Undated document | Unknown | Receipt. It supports nothing earlier |
| A figure read from a document at the place a model named | The source document's | The extraction run |
| The owner's attestation of an outside act | When it was done | When it was recorded |

A forecast's horizon is one of the fixed horizons and must cover the period
the decision is exposed for. A mismatch is one of the thirteen deterministic
attacks in `qip-reasoning-engine` [V].

### 3.3 Economic intelligence: scenarios, not predictions

Official series are stored as first published, with later vintages beside
them; which series come first is `Q-122`. The platform does not forecast the
economy. Rates, credit conditions
and demand enter a deal model as named scenarios, and the financing stress in
[55](55-Acquisition-Financing.md) says which scenarios a deal must survive.
The most a lender may charge today is known (`R-54`, `R-55`). What one would
quote this owner is not (`R-40`), and until a term sheet supplies it every
coverage figure carries that gap.

### 3.4 Learned latent world models

| Question | Answer |
|---|---|
| What they are | A network trained to predict the next state in a compressed space of its own, then used to plan |
| Why not now | Too few outcomes; no stable environment; no attribution from a prediction to a source; nothing yet beaten by a naive forecast |
| What is used instead | The bitemporal graph, statistical forecasters with a naive baseline, and the twin for simulated paths |
| What would reopen it | A category where statistical forecasts beat the baseline in the ledger, and a learned model that beats those on held-out data in the sandbox (`OD-17`) |

| Version | State | Dynamics | Test |
|---|---|---|---|
| A | Graph and features persisted in PostgreSQL; market kinds only | Naive and statistical forecasters | The ledger for the first categories |
| B | Company, deal, lender and statement kinds; documents with a knowable time | A twin per owned company | A category per company |
| C | The same graph across companies, by classification | The same | The same |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.ai.forecast-issued.v1` | `svc.ai.evals` | forecast id, category, subject, issued at, inputs as of, input digest, point, interval, baseline, forecaster, money kind | `svc.obs.audit`, `svc.ai.agents` |
| `evt.ai.forecast-scored.v1` | `svc.ai.evals` | forecast id, outcome, resolver, resolved at, score, baseline score, inside interval | `svc.know.graph`, `svc.res.lab`, `svc.fin.strategies` |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `POST /v1/ai/forecasts` | Issue a forecast | L2 | the fields of section 3.1; returns the id, or the refusal and its reason |
| `GET /v1/ai/forecasts` | Read the ledger | L1 | category, forecaster, state and date filters |
| `POST /v1/ai/forecasts/{id}/outcome` | Record an outcome | L2 for a feed; the owner where no feed resolves it | outcome, source document or feed, resolved at |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `ai.forecast` | id, category, subject, issued_at, inputs_as_of, input_digest, point, lower, upper, level, baseline_kind, baseline_value, forecaster, money_kind | `svc.ai.evals` | internal; confidential when the subject is a deal |
| `ai.forecast_outcome` | forecast_id, outcome, resolver, source_ref, resolved_at, score, baseline_score, inside_interval | `svc.ai.evals` | the same as its forecast |

The graph's own tables belong to `svc.know.graph` and are declared in
[25](25-Knowledge-Graph.md).

## 5. Brief coverage

| Capability | What this document adds to the master table |
|---|---|
| World models | Sections 3 and 3.4: state, dynamics and test; the hold on learned latent models |
| Temporal intelligence | Section 3.2: the knowable instant for documents, vintages and extractions |
| Economic intelligence | Section 3.3: first-published series and named scenarios |

The ten attributes of each are rows of the master table in
[07](07-Intelligence-Architecture.md). Verdicts quoted from
[100](100-Technology-Selection.md):

| Technology | Verdict | Use here |
|---|---|---|
| World models | IMPROVE existing | "`qip-world-model` exists. Learned latent world models are held" |
| Statistical forecasting | ADOPT | The forecasters, each against a naive forecast |
| Conformal prediction | ADOPT | The interval on a forecast |
| PostgreSQL | ADOPT | Persistence with validity intervals |
| Graph retrieval | TRIAL | Version B, if recall over the graph is shown to help |
| Graph neural networks | HOLD | Not used |

## 6. Controls and authorization

| Action | Level | Note |
|---|---|---|
| Read state as of an instant; read the ledger | L1 | |
| Issue a forecast; record an outcome from a feed | L2 | Inside the forecaster's budget |
| Record an outcome no feed resolves | The owner | An attested record, as in [86](86-Autonomy-Authorization.md) |
| Edit or delete a ledger row | none | Append only. A correction is a new row that names the old one |
| Retire a causal edge or a forecaster | L3 | By rule, on the score |

A record is readable only at or after its knowable instant, at every
reader. Seller documents are confidential and keep that classification in
the graph (`BP4-D22`). A source without a licence record contributes
nothing. If the store is unavailable, forecasts are not issued and decisions
that need one wait.

## 7. Cost and value

- **Cost drivers**: storage per fact and per forecast row; compute for
  statistical forecasters. No model call is needed to keep state or to score.
  Extraction of documents into the graph is priced in
  [31](31-Model-Routing.md).
- **Value hypothesis**: one place that answers "what did we know then"
  removes look-ahead from every backtest and every post-mortem, and a ledger
  turns the stack's 100,839 lines [V] into something that can be shown right
  or wrong.
- **Stop condition**: a forecaster that has not beaten its baseline after
  200 resolved forecasts is retired. The private-company vocabulary is not
  built until a deal reaches screening.

## 8. Validation

- Existing, by name: `a_point_in_time_read_sees_the_observation_that_was_latest_then`,
  `a_retired_edge_is_still_readable_as_of_an_instant_before_its_retirement`,
  `a_market_quote_known_after_the_platform_formed_its_probability_is_refused_as_leakage`.
- To write: `a_forecast_without_a_baseline_or_a_resolution_rule_is_refused`,
  `a_forecast_whose_inputs_were_knowable_after_issue_is_refused`,
  `a_restarted_process_answers_an_as_of_query_as_it_did_before_the_restart`,
  `a_revised_statistic_is_a_new_row_and_the_first_print_is_still_readable`,
  `a_statement_received_today_supports_no_forecast_issued_yesterday`.
- Measures: the share of forecasts with an outcome by their due date; score
  against baseline per category; as-of queries answered identically before
  and after a restart, target all of them.
- A mutation that lets the feature read ignore the knowable time must fail
  the first existing test; one that overwrites a vintage must fail the
  fourth new one.

## 9. Risks and open questions

Scenarios are developed in [97](97-Failure-Scenarios.md).

| Risk | Effect | Control |
|---|---|---|
| A document's date is taken as its knowable time | Look-ahead in every analysis of a deal | Receipt is the knowable time; the test above |
| The graph fills with facts a model extracted wrongly | Confident errors with a citation | Extraction is reconciled or quarantined; every fact keeps its source span |
| Moving state to a database changes replay results | Two answers to one as-of query | The log stays the record; the database is a projection rebuilt from it and compared |
| The ledger is filled with easy questions | A good score that means nothing | The baseline is recorded with each forecast; skill is measured against it |
| Macro scenarios are read as forecasts | False precision in a financing case | Scenarios are named, not weighted |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-104 | Is the market graph persisted as a projection rebuilt from the log, with PostgreSQL the system of record only for the new kinds, as [23](23-Data-Architecture.md) has it? The proposal is yes | Owner, with `Q-134` | Persistence of the world model |
| Q-105 | Which licensed feed, if any, supplies event contracts for the simulated category, and does its cost pass the value-of-information test (`BP4-D12`)? | Owner | The second ledger category |
