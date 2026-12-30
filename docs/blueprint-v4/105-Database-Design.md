# 105 — Database Design

The schemas, the rules every table follows, how the database is changed,
and the index of every table this set declares. Each table is declared
once, in the capability document that owns it; the index below is
generated from those rows. Storage technology is argued in
[23](23-Data-Architecture.md) and [100](100-Technology-Selection.md).

## 1. Verdict

- **One PostgreSQL database is the system of record for every new
  domain** (`BP4-D08`). Deals, accounts, pools, approvals and costs are
  relational facts with constraints, and the repository has no
  relational store at all today. Class `ADD`, priority `P1`.
- **It contradicts two accepted records, and that is the owner's to
  settle before a line of code** (`OD-19`). ADR 0113 names Spanner as the
  ledger of record and rejects PostgreSQL for it. ADR 0707 says no
  Postgres wire client is admitted and that this reopens only by an ADR
  naming the amendment, a measured need and a monthly ceiling, plus a
  client ADR under ADR 0109. This document is the case for that ADR, not
  a way around it.
- **Fifteen schemas, one owner each, no cross-schema writes.** A service
  writes only its own schema. Another service reads through a path or a
  view, never by reaching into the tables.
- **Three rules do most of the work**: two times on every fact; money as
  a decimal with a currency and a `real` or `simulated` kind; a
  classification on every table.
- **What should not be built:** a graph database, a separate vector
  store, a warehouse, a time-series database, a second relational
  engine. Each has a row in document 100 saying what measurement would
  change that.

## 2. What exists today

| Thing | Path | State |
|---|---|---|
| An embedded log-structured store, a Redis client, object-store ports | `backend/crates/libs/qip-storage` (20,807 lines) | IMPLEMENTED, TESTED |
| Point-in-time data mesh ports | `backend/crates/services/qip-mesh` | IMPLEMENTED, TESTED |
| The hash-chained event log | `backend/crates/libs/qip-events/src/log.rs` | IMPLEMENTED, TESTED |
| Cloud SQL and BigQuery modules | `infrastructure/terraform/modules/` | Written and validated; not applied |
| A relational client, migrations, a schema | — | Absent by decision: ADR 0113, ADR 0707 |
| The rule that workflow state stays on the journal | ADR 0707, decision 3 | Accepted 2026-11-16 |
| The rule that agents read evidence only from the warehouse | ADR 0638 | Accepted 2026-11-15 |

The embedded store stays for the existing paper cycle. New domains do not
use it.

## 3. Design

### 3.1 Schemas and owners

```mermaid
flowchart TB
    subgraph CONTROL["Control and trust"]
        CTL["ctl: runs, cases, schedules"]
        ID["id: principals, accounts, mail, credential references"]
        GOV["gov: requests, approvals, grants, stop"]
    end
    subgraph KNOW["Data and knowledge"]
        DATA["data: sources, licences, documents, quality"]
        KN["know: entities, relations, memory"]
        RES["res: hypotheses, trials, evidence"]
        AI["ai: calls, evaluations, forecasts, agents"]
        SIM["sim: twins, scenarios, backtests"]
    end
    subgraph MONEY["Money and risk"]
        FIN["fin: strategies, simulated orders, tickets"]
        RISK["risk: limits, exposures, challenges"]
        ACCT["acct: ledger, pools, costs, hurdle"]
    end
    subgraph BUSINESS["Businesses"]
        ACQ["acq: deals, valuations, structures, counterparties"]
        OPS["ops: companies, initiatives, entities, incidents"]
    end
    subgraph ENGINE["Engineering and sight"]
        ENG["eng: changes, fitness, repairs"]
        OBS["obs: indicators, audit index"]
    end
    GOV -.->|"every schema's changes at L4 or L5 pass through"| ACCT
    GOV -.-> ACQ
    GOV -.-> FIN
    ACCT -->|"cost by cause from"| AI
    ACCT --> DATA
    ACQ -->|"cites"| DATA
    ACQ -->|"cites"| KN
```

| Schema | Owning plane and services | Holds |
|---|---|---|
| `ctl` | Control: `svc.ctl.scheduler`, `svc.ctl.workflow`, `svc.ctl.command` | Runs, long-running cases, schedules |
| `id` | Identity: `svc.id.principals`, `svc.id.accounts`, `svc.id.secrets`, `svc.id.mail` | Principals, external accounts, mailboxes, references to credentials, never the credentials |
| `gov` | Authority: `svc.sec.authority`, `svc.sec.policy` | Action requests, approvals, grants, the stop state |
| `data` | Data: `svc.data.*` | Sources, licence records, documents, quality results, value of information |
| `know` | Knowledge: `svc.know.graph`, `svc.know.memory` | Entities, relations, memories, embeddings |
| `res` | Research: `svc.res.lab`, `svc.res.radar`, `svc.res.sandbox` | Hypotheses, the trial ledger, evidence files, the radar |
| `ai` | Models and agents: `svc.ai.*` | Model calls, evaluations, forecasts, agent runs |
| `sim` | Simulation: `svc.sim.*` | Twins, scenarios, backtests |
| `fin` | Markets: `svc.fin.*` | Strategies, simulated orders, tickets for the owner |
| `risk` | Risk: `svc.risk.*` | Limits, exposures, challenges, findings |
| `acct` | Accounts: `svc.acct.*` | The ledger, pools, transfers, costs, budgets, the hurdle |
| `acq` | Acquisitions: `svc.acq.*` | Deals, listings, facts, valuations, structures, counterparties |
| `ops` | Operations: `svc.ops.*` | Owned companies, initiatives, entities, incidents and drills |
| `eng` | Engineering: `svc.eng.*` | Changes, fitness values, repairs |
| `obs` | Observability: `svc.obs.*` | Indicator definitions and values; the audit index |

### 3.2 Rules every table follows

| Rule | Detail | Why |
|---|---|---|
| Two times | `valid_from`, `valid_to` for when it was true; `recorded_at` for when it was known | "What did we know then" must be answerable for every figure |
| Append, do not overwrite | A correction is a new row that closes the old one | History is evidence |
| Money | `amount numeric`, `currency`, `kind` in (`real`, `simulated`); a constraint forbids adding the two kinds | A simulated gain must never be read as cash (`BP4-D14`) |
| Classification | Each table carries one of the classes defined in [24](24-Data-Governance.md): `public`, `internal`, `confidential` or `personal`. Nothing of class `secret` is ever a row | Decides which models and which principals may read it (`BP4-D22`) |
| Provenance | A fact carries its source record and provenance class | The weakest input governs the conclusion ([49](49-Business-Valuation.md)) |
| Keys | Surrogate identifiers; natural keys as unique constraints | Stable references in events |
| Ownership | A table is written by one service; others read a view | One owner |
| Deletion | Soft, with a reason, except where a law or a licence requires erasure, which is recorded | Auditability against retention duties |
| Row access | Policies in the database by principal and classification, not only in code | A code defect cannot widen access |

### 3.3 Change

| Subject | Rule |
|---|---|
| Migrations | One numbered file per change in `backend/migrations/`; forward-only; reviewed like code |
| Declared first | A table exists only if a document in this set declares it; the check compares |
| Destructive change | Never in the migration that adds its replacement; data is copied, verified, then the old column is dropped a release later |
| Backfill | A separate, resumable job; never inside a migration |
| Restore | Proven monthly by restoring to a scratch database and running the reconciliation queries ([92](92-Disaster-Recovery.md)) |
| Who applies | L4: an agent prepares, the owner approves, the pipeline applies |

### 3.4 By version

| | Version A | Version B | Version C |
|---|---|---|---|
| Engine | One PostgreSQL instance on the one host, or a small managed one (`OD-18`) | A managed instance with point-in-time recovery | The same, with a read replica if measured need |
| Vectors | An extension in the same database | The same | A separate store only if recall or latency is measured as failing |
| Analytics | Queries on the database; Parquet files for bulk history | A columnar engine over the Parquet files | A warehouse only if several companies report through it |
| Tenancy | One owner | A `company_id` column where an owned company's data lands | Schema or database per company if a contract requires it |

## 4. Contracts

This document owns no table. The index is generated by
`bp4.py contracts`; `bp4.py check` fails if a table is declared twice or
if this index is stale.

<!-- tables:begin -->
| Table | Key columns | Owner | Classification | Owning document |
|---|---|---|---|---|
| `acct.allocation_proposal` | id, from_pool, to_pool, amount, measures, hurdle_result, status | `svc.acct.capital` | confidential | [72](72-Enterprise-Capital-Allocation.md) |
| `acct.budget` | category, period, ceiling, set_by, approval_id | `svc.acct.finops` | internal | [93](93-FinOps.md) |
| `acct.cost_entry` | id, period, category, cause_kind, cause_id, amount, currency, source_hash | `svc.acct.finops` | internal | [93](93-FinOps.md) |
| `acct.declined_review` | proposal_id, reviewed_at, counterfactual_return, method, class | `svc.acct.capital` | confidential | [73](73-Opportunity-Cost.md) |
| `acct.hurdle` | effective_from, rate, after_tax_rate, source, read_at | `svc.acct.capital` | internal | [73](73-Opportunity-Cost.md) |
| `acct.owner_time` | week, activity, hours, source | `svc.acct.finops` | confidential | [73](73-Opportunity-Cost.md) |
| `acct.pool` | name, kind, floor_formula, limit_ref, reconciled_at | `svc.acct.capital` | confidential | [72](72-Enterprise-Capital-Allocation.md) |
| `acct.transfer` | id, proposal_id, approval_id, debit_entry_id, credit_entry_id, at | `svc.acct.capital` | confidential | [72](72-Enterprise-Capital-Allocation.md) |
| `acct.unit_cost` | measure, period, numerator, denominator, value | `svc.acct.finops` | internal | [93](93-FinOps.md) |
| `acq.adjustment` | id, deal_id, kind, amount, status, document_ref, reason | `svc.acq.valuation` | confidential | [49](49-Business-Valuation.md) |
| `acq.candidate` | id, company_id, signals, label, created_at | `svc.acq.sourcing` | internal | [48](48-Business-Discovery.md) |
| `acq.channel` | id, name, kind, licence_record_ref, status, owner_account_ref | `svc.acq.sourcing` | internal | [48](48-Business-Discovery.md) |
| `acq.company` | id, legal_name, industry_code, jurisdiction, resolved_entity_id | `svc.acq.pipeline` | internal; confidential once documents arrive | [45](45-Private-Equity-Architecture.md) |
| `acq.comparable` | id, segment, measure, value, source, read_at | `svc.acq.valuation` | internal | [49](49-Business-Valuation.md) |
| `acq.contact_log` | id, counterparty_id, deal_id, at, channel, summary, attested_by | `svc.acq.relationships` | confidential | [47](47-Deal-Origination.md) |
| `acq.counterparty` | id, role, organization, business_contact, source, do_not_contact, retain_until | `svc.acq.relationships` | confidential | [47](47-Deal-Origination.md) |
| `acq.criteria_profile` | name, thresholds, weights, set_by, set_at | `svc.acq.screening` | internal | [46](46-Business-Acquisition-Engine.md) |
| `acq.dead_reason` | deal_id, reason_code, detail, reopen_condition | `svc.acq.pipeline` | confidential | [46](46-Business-Acquisition-Engine.md) |
| `acq.deal` | id, company_id, stage, thesis, profile, dead_reason, opened_at | `svc.acq.pipeline` | confidential | [45](45-Private-Equity-Architecture.md) |
| `acq.financial_fact` | id, deal_id, line_item, period, amount, provenance, document_ref | `svc.acq.valuation` | confidential | [49](49-Business-Valuation.md) |
| `acq.financing_rule` | id, programme, rule, value, source, read_at | `svc.acq.financing` | internal | [55](55-Acquisition-Financing.md) |
| `acq.listing` | id, channel_id, raw_ref, company_id, asking_price, stated_revenue, stated_earnings, first_seen, last_seen | `svc.acq.sourcing` | internal | [48](48-Business-Discovery.md) |
| `acq.memo` | id, deal_id, version, recommendation, answers, challenge_id | `svc.acq.pipeline` | confidential | [45](45-Private-Equity-Architecture.md) |
| `acq.outreach_draft` | id, counterparty_id, kind, body_ref, facts, status | `svc.acq.relationships` | confidential | [47](47-Deal-Origination.md) |
| `acq.screen_result` | deal_id, screen, verdict, value, threshold, evidence_ref | `svc.acq.screening` | confidential | [46](46-Business-Acquisition-Engine.md) |
| `acq.stress_result` | structure_id, condition, coverage, cash_left, verdict | `svc.acq.financing` | confidential | [55](55-Acquisition-Financing.md) |
| `acq.structure` | id, deal_id, shares, terms, computed quantities, verdict, reason | `svc.acq.financing` | confidential | [55](55-Acquisition-Financing.md) |
| `acq.thesis` | id, version, fields, falsifiers, review_at, status | `svc.acq.sourcing` | internal | [47](47-Deal-Origination.md) |
| `acq.valuation` | id, deal_id, scenario, method, low, high, governing_price, weakest_provenance | `svc.acq.valuation` | confidential | [49](49-Business-Valuation.md) |
| `ai.calibration` | category, horizon, component, window_end, resolved_count, coverage, score, baseline_score, skill_se, weight, drifting | `svc.ai.evals` | internal | [08](08-Metacognition.md) |
| `ai.counterfactual_score` | id, decision_id, alternative, kind, fixed_at, settled_at, simulated_outcome, regret, sample_size, trial_id | `svc.ai.evals` | internal; confidential for a deal | [10](10-Counterfactual-Intelligence.md) |
| `ai.decision` | id, class, state, question, evidence_refs, options, chosen, forecast_ids, challenge_id, request_id, size, money_kind, versions, recorded_at | `svc.ai.evals` | internal; confidential when the subject is a deal | [29](29-Decision-Intelligence.md) |
| `ai.decision_replay` | id, decision_id, build, result, diverged_stage, diverged_field, reread_parts, replayed_at | `svc.ai.evals` | internal | [10](10-Counterfactual-Intelligence.md) |
| `ai.forecast` | id, category, subject, issued_at, inputs_as_of, input_digest, point, lower, upper, level, baseline_kind, baseline_value, forecaster, money_kind | `svc.ai.evals` | internal; confidential when the subject is a deal | [11](11-World-Models.md) |
| `ai.forecast_outcome` | forecast_id, outcome, resolver, source_ref, resolved_at, score, baseline_score, inside_interval | `svc.ai.evals` | the same as its forecast | [11](11-World-Models.md) |
| `ai.panel_session` | id, question, members, weights, spread, aggregate_forecast_id, member_forecast_ids, cost, convened_at | `svc.ai.agents` | internal; confidential when the question is a deal | [13](13-Collective-Intelligence.md) |
| `data.coverage_item` | item, family, decision_ref, source_class, version, state, reviewed_at | `svc.data.catalog` | internal | [14](14-Global-Data-Intelligence.md) |
| `data.dataset` | id, layer, schema_version, key_columns, time_columns, freshness_bound, classification, owner | `svc.data.store` | internal | [23](23-Data-Architecture.md) |
| `data.feed` | id, source_id, manifest_hash, connector_version, state, freshness_bound, credential_ref | `svc.data.ingest` | internal | [21](21-Custom-Data-Feeds.md) |
| `data.feed_run` | feed_id, started_at, outcome, records, quarantined, duplicates, checkpoint | `svc.data.ingest` | internal | [21](21-Custom-Data-Feeds.md) |
| `data.licence_ref` | source_id, record_digest, permitted_uses, model_input, storage, reread_at | `svc.data.catalog` | internal | [24](24-Data-Governance.md) |
| `data.lineage_edge` | child_id, parent_id, transformation, rule_version, at | `svc.data.quality` | internal | [24](24-Data-Governance.md) |
| `data.partition_manifest` | dataset_id, partition, files, content_hash, row_count, rule_version, visible_at | `svc.data.store` | internal | [23](23-Data-Architecture.md) |
| `data.procurement_case` | id, requirement_id, candidate_id, state, method, ceiling, review_at, approval_id | `svc.data.procure` | internal | [16](16-Data-Procurement.md) |
| `data.quarantine_item` | id, dataset_id, object_hash, rule, reason, state | `svc.data.quality` | as the object | [23](23-Data-Architecture.md) |
| `data.raw_object` | content_hash, source_id, form, locator, ingested_at, published_at, classification, licence_digest | `svc.data.store` | internal; the object keeps its own class | [23](23-Data-Architecture.md) |
| `data.reader_policy` | class, reader, allowed, approval_id | `svc.sec.guard` | internal | [24](24-Data-Governance.md) |
| `data.requirement` | id, decision_ref, question, value_estimate_ref, useful_until, state | `svc.data.procure` | internal | [15](15-Data-Discovery.md) |
| `data.retention_rule` | id, kind, class, period, basis, action | `svc.data.quality` | internal | [24](24-Data-Governance.md) |
| `data.source` | id, publisher, source_class, method, licence_digest, state, registered_at, retired_at | `svc.data.catalog` | internal | [16](16-Data-Procurement.md) |
| `data.source_candidate` | id, requirement_id, publisher, source_class, access_method, legality, verdict, reason, licence_digest | `svc.data.catalog` | internal | [15](15-Data-Discovery.md) |
| `data.voi_estimate` | id, requirement_id, decision_ref, evpi, evsi, break_even, priced | `svc.data.voi` | internal; confidential when the decision is | [22](22-Value-of-Information.md) |
| `data.voi_review` | source_id, window_end, touched, changed, cost_ref, verdict, next_review_at | `svc.data.voi` | internal | [22](22-Value-of-Information.md) |
| `data.voi_touch` | decision_ref, source_id, changed, method, at | `svc.data.voi` | internal | [22](22-Value-of-Information.md) |
| `eng.fitness_function` | id, name, command, budget, enforced_by | `svc.eng.factory` | internal | [80](80-Architecture-Optimization.md) |
| `eng.fitness_value` | function_id, commit, at, value | `svc.eng.factory` | internal | [80](80-Architecture-Optimization.md) |
| `gov.action_request` | id, class, level, author, parameters_hash, state, deadline | `svc.sec.authority` | internal | [86](86-Autonomy-Authorization.md) |
| `gov.approval` | id, request_id, signer, signature, signed_hash, used_at | `svc.sec.authority` | internal | [86](86-Autonomy-Authorization.md) |
| `gov.grant` | id, principal, class, scope, budget, expires_at, approval_id | `svc.sec.authority` | internal | [86](86-Autonomy-Authorization.md) |
| `gov.stop_state` | scope, engaged_by, engaged_at, released_by | `svc.sec.authority` | internal | [86](86-Autonomy-Authorization.md) |
| `know.causal_claim` | id, cause, effect, mechanism, unit, horizon, standing, strategy, assumptions, estimate, standard_error, sample_size, valid_from, known_at, retired_at | `svc.know.graph` | internal; confidential for an owned company | [09](09-Causal-Intelligence.md) |
| `obs.kpi_definition` | id, area, version, query, threshold, decision, detects | `svc.obs.telemetry` | internal | [98](98-Performance-Metrics.md) |
| `obs.kpi_value` | kpi_id, version, at, value, class | `svc.obs.telemetry` | internal; confidential for financial measures | [98](98-Performance-Metrics.md) |
| `ops.drill` | id, scenario_id, at, result, gaps | `svc.obs.telemetry` | internal | [97](97-Failure-Scenarios.md) |
| `ops.incident` | id, scenario_id, opened_at, closed_at, response, recovery, lesson_id | `svc.obs.telemetry` | internal | [97](97-Failure-Scenarios.md) |
| `ops.scenario` | id, name, probability, severity, detection_measure, last_drill_at | `svc.obs.telemetry` | internal | [97](97-Failure-Scenarios.md) |
| `res.game_model` | id, subject, players, stages, inputs, guesses, first_move_shares, pivotal_guess, prediction_ids, created_at | `svc.res.lab` | confidential | [12](12-Strategic-Intelligence.md) |
| `res.refutation_run` | id, claim_id, test, seed, result, estimate_before, estimate_after, trial_id, run_at | `svc.res.lab` | internal | [09](09-Causal-Intelligence.md) |
| `res.scenario_plan` | id, subject, scenarios, signposts, responses, review_date, state | `svc.res.lab` | confidential | [12](12-Strategic-Intelligence.md) |
| `risk.challenge` | id, request_id, challenger, claim_restated, alternatives, change_of_mind | `svc.risk.challenge` | internal | [85](85-Independent-Challenge.md) |
| `risk.finding` | id, challenge_id, kind, severity, evidence_ref, response, later_verdict | `svc.risk.challenge` | internal | [85](85-Independent-Challenge.md) |

71 rows, harvested from 28 documents.
<!-- tables:end -->

## 5. Brief coverage

| The brief asks for | Where |
|---|---|
| Database entities | The index in section 4; each table's columns in its owning document |
| Evaluate relational, time-series, graph, vector, document, warehouse, lake, lakehouse and embedded analytical stores | Verdicts in [100](100-Technology-Selection.md); the data architecture in [23](23-Data-Architecture.md) |
| Bitemporal data | Section 3.2, the first rule |
| Financial controls | The money rule; `acct` in [44](44-Financial-Accounting.md) |
| Dependencies | Section 3.1; a PostgreSQL client by ADR |

## 6. Controls and authorization

| Act | Level |
|---|---|
| Read through a path | The path's level |
| Write a service's own tables | L2, inside its transaction |
| Apply a migration | L4 |
| Change a row-access policy or a classification | L5: it is a security policy change |
| Query the database directly | The owner; an agent only through a read-only role limited by classification |

## 7. Cost and value

One database is one thing to back up, restore and pay for. Its cost in
each scenario is in [93](93-FinOps.md). The measure that would justify a
second store is named per store in document 100; none is met today
because nothing is running.

## 8. Validation

- `every_declared_table_exists_and_every_table_is_declared`,
  `real_and_simulated_money_cannot_be_summed`,
  `a_correction_closes_the_old_row_and_keeps_it`,
  `a_service_cannot_write_another_schema`,
  `a_principal_without_clearance_reads_no_confidential_row`,
  `a_restore_reproduces_the_reconciliation_totals`.
- Mutation: drop the money-kind constraint and confirm the summing test
  fails.
- `bp4.py check --only contracts` for the index.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| The one database is lost | Everything stops | Backups off the host; a monthly restore that is proven, not assumed |
| A schema grows tables nobody reads | Cost and confusion | A table is declared in a document or it does not exist |
| Bitemporal queries are written wrongly | Leakage of later knowledge into an earlier view | One tested helper for "as known at"; no hand-written time predicates |
| The embedded store and PostgreSQL both claim a fact | Two sources of truth | New domains only in PostgreSQL; the cycle's facts only in its own store; the ledger bridges by event |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-61 | If `OD-19` is accepted: which PostgreSQL client crate, with which features, and does it bring an async runtime onto a path ADR 0109 keeps blocking? If it is declined: which of these tables become journal projections first? | An ADR | Phase 1 |
| Q-62 | Do simulated-trading facts from the existing cycle land in `fin` and `acct` by event, or stay only in the embedded store with a nightly summary? | Engineering, Phase 2 | The ledger |
