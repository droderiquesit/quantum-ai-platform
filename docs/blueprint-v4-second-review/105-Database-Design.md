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
| Cloud SQL and BigQuery modules | `infrastructure/terraform/modules/` | Written and validated; never in production |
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
| Restore | Every night the machine loads the backup into a scratch database and runs the reconciliation queries; once a month the owner restores from the copy kept apart ([92](92-Disaster-Recovery.md)) |
| Who applies | L4: an agent prepares, the judge and a challenger pass it, the owner is told, the pipeline applies ([84](84-Autonomous-SDLC.md)) |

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
| `acct.account` | id, entity, class, institution, pool, currency | `svc.acct.ledger` | confidential | [44](44-Financial-Accounting.md) |
| `acct.allocation_proposal` | id, from_pool, to_pool, amount, measures, hurdle_result, status | `svc.acct.capital` | confidential | [72](72-Enterprise-Capital-Allocation.md) |
| `acct.budget` | category, period, ceiling, set_by, approval_id | `svc.acct.finops` | internal | [93](93-FinOps.md) |
| `acct.cost_entry` | id, period, category, cause_kind, cause_id, amount, currency, source_hash | `svc.acct.finops` | internal | [93](93-FinOps.md) |
| `acct.declined_review` | proposal_id, reviewed_at, counterfactual_return, method, class | `svc.acct.capital` | confidential | [73](73-Opportunity-Cost.md) |
| `acct.entity` | id, name, kind, base_currency, opened_at | `svc.acct.ledger` | confidential | [44](44-Financial-Accounting.md) |
| `acct.entry` | id, entity, money_kind, effective_on, recorded_at, cause, evidence_hash, external_ref, confirmed, reverses | `svc.acct.ledger` | confidential | [44](44-Financial-Accounting.md) |
| `acct.holdback` | id, proceeds_id, promise_ref, amount, expires_on, released_at | `svc.acct.capital` | confidential | [69](69-Capital-Recycling.md) |
| `acct.hurdle` | effective_from, rate, after_tax_rate, source, read_at | `svc.acct.capital` | internal | [73](73-Opportunity-Cost.md) |
| `acct.obligation` | id, entity, kind, due_on, amount_low, amount_high, currency, certainty, consequence, source_ref, met_at | `svc.acct.capital` | confidential | [41](41-Capital-Management.md) |
| `acct.owner_time` | week, activity, hours, source | `svc.acct.finops` | confidential | [73](73-Opportunity-Cost.md) |
| `acct.period_close` | entity, period, closing_digest, signed_at, signature_ref | `svc.acct.ledger` | confidential | [44](44-Financial-Accounting.md) |
| `acct.placement_draft` | id, pool, amount, matures_on, covers_obligation, status | `svc.acct.capital` | confidential | [41](41-Capital-Management.md) |
| `acct.pool` | name, kind, floor_formula, limit_ref, reconciled_at | `svc.acct.capital` | confidential | [72](72-Enterprise-Capital-Allocation.md) |
| `acct.pool_state` | pool, state, since, cause, released_by | `svc.acct.capital` | confidential | [41](41-Capital-Management.md) |
| `acct.posting` | entry_id, account_id, side, amount, currency | `svc.acct.ledger` | confidential | [44](44-Financial-Accounting.md) |
| `acct.proceeds` | id, source, asset_ref, gross, fee, debt_repaid, held, arrived, tax_set_aside, cooling_until | `svc.acct.capital` | confidential | [69](69-Capital-Recycling.md) |
| `acct.projection` | entity, as_of, date, balance, inputs_digest | `svc.acct.capital` | confidential | [41](41-Capital-Management.md) |
| `acct.reconciliation_break` | id, account_id, amount, opened_at, resolved_at, resolution | `svc.acct.ledger` | confidential | [44](44-Financial-Accounting.md) |
| `acct.statement` | id, institution, account_id, period, opening, closing, file_hash | `svc.acct.ledger` | confidential | [44](44-Financial-Accounting.md) |
| `acct.statement_line` | statement_id, line_no, booked_on, amount, external_ref, matched_entry_id | `svc.acct.ledger` | confidential | [44](44-Financial-Accounting.md) |
| `acct.tax_rule` | income_kind, rate, basis, source, supplied_by, effective_from | `svc.acct.ledger` | confidential | [44](44-Financial-Accounting.md) |
| `acct.transfer` | id, proposal_id, approval_id, debit_entry_id, credit_entry_id, at | `svc.acct.capital` | confidential | [72](72-Enterprise-Capital-Allocation.md) |
| `acct.unit_cost` | measure, period, numerator, denominator, value | `svc.acct.finops` | internal | [93](93-FinOps.md) |
| `acq.add_on` | id, company_id, candidate_or_deal_ref, kind, contract_alternative, refusals, combination_id, state | `svc.acq.screening` | confidential | [65](65-Roll-Up-Strategies.md) |
| `acq.adjustment` | id, deal_id, kind, amount, status, document_ref, reason | `svc.acq.valuation` | confidential | [49](49-Business-Valuation.md) |
| `acq.candidate` | id, company_id, signals, label, created_at | `svc.acq.sourcing` | internal | [48](48-Business-Discovery.md) |
| `acq.channel` | id, name, kind, licence_record_ref, status, owner_account_ref | `svc.acq.sourcing` | internal | [48](48-Business-Discovery.md) |
| `acq.combination` | id, company_id, deal_id, layer, measure, value, overlap_removed, verdict | `svc.acq.valuation` | confidential | [64](64-Mergers-and-Acquisitions.md) |
| `acq.company` | id, legal_name, industry_code, jurisdiction, resolved_entity_id | `svc.acq.pipeline` | internal; confidential once documents arrive | [45](45-Private-Equity-Architecture.md) |
| `acq.comparable` | id, segment, measure, value, source, read_at | `svc.acq.valuation` | internal | [49](49-Business-Valuation.md) |
| `acq.contact_log` | id, counterparty_id, deal_id, at, channel, summary, attested_by | `svc.acq.relationships` | confidential | [47](47-Deal-Origination.md) |
| `acq.contract_clause` | id, deal_id, document_ref, page, kind, quotation, owed_by, owed_to, trigger, due_on, passes_to_buyer, answer_ref | `svc.acq.diligence` | confidential | [54](54-Legal-Due-Diligence.md) |
| `acq.counsel_review` | id, subject_kind, subject_ref, subject_version, scope, answered_on, expires_on, document_hash, entered_by | `svc.acq.relationships` | confidential | [57](57-Investor-Discovery.md) |
| `acq.counterparty` | id, role, organization, business_contact, source, do_not_contact, retain_until | `svc.acq.relationships` | confidential | [47](47-Deal-Origination.md) |
| `acq.criteria_profile` | name, thresholds, weights, set_by, set_at | `svc.acq.screening` | internal | [46](46-Business-Acquisition-Engine.md) |
| `acq.customer_revenue` | deal_id, customer_key, month, amount, document_ref | `svc.acq.diligence` | confidential; personal where the customer is a person | [51](51-Commercial-Due-Diligence.md) |
| `acq.dead_reason` | deal_id, reason_code, detail, reopen_condition | `svc.acq.pipeline` | confidential | [46](46-Business-Acquisition-Engine.md) |
| `acq.deal` | id, company_id, stage, thesis, profile, dead_reason, opened_at | `svc.acq.pipeline` | confidential | [45](45-Private-Equity-Architecture.md) |
| `acq.diligence_check` | deal_id, question_id, workstream, sequence, depth, left_ref, right_ref, difference, verdict, waived_reason | `svc.acq.diligence` | confidential | [50](50-Financial-Due-Diligence.md) |
| `acq.document_index` | deal_id, object_hash, kind, period, source, class, read_by, destroy_by | `svc.acq.diligence` | confidential; personal where marked | [50](50-Financial-Due-Diligence.md) |
| `acq.financial_fact` | id, deal_id, line_item, period, amount, provenance, document_ref | `svc.acq.valuation` | confidential | [49](49-Business-Valuation.md) |
| `acq.financing_rule` | id, programme, rule, value, source, read_at | `svc.acq.financing` | internal | [55](55-Acquisition-Financing.md) |
| `acq.finding` | id, deal_id, workstream, subject, severity, amount, evidence_refs, needs_professional, cleared_by_profession, answer_ref, cleared_at, status | `svc.acq.diligence` | confidential | [50](50-Financial-Due-Diligence.md) |
| `acq.integration_scenario` | id, combination_id, kind, cost, loss, early_signs, survivable, response | `svc.acq.valuation` | confidential | [64](64-Mergers-and-Acquisitions.md) |
| `acq.intent_draft` | id, deal_id, term_set_id, version, binding_parts, counsel_review_id, state | `svc.acq.structuring` | confidential | [59](59-Negotiation-Intelligence.md) |
| `acq.investor_material` | id, deal_id, kind, version, figures_digest, marking, counsel_review_id, state | `svc.acq.relationships` | confidential | [57](57-Investor-Discovery.md) |
| `acq.listing` | id, channel_id, raw_ref, company_id, asking_price, stated_revenue, stated_earnings, first_seen, last_seen | `svc.acq.sourcing` | internal | [48](48-Business-Discovery.md) |
| `acq.memo` | id, deal_id, version, recommendation, answers, challenge_id | `svc.acq.pipeline` | confidential | [45](45-Private-Equity-Architecture.md) |
| `acq.negotiation_brief` | id, deal_id, ceiling_version, opening, expected, concessions, questions, state | `svc.acq.structuring` | confidential | [59](59-Negotiation-Intelligence.md) |
| `acq.offer` | id, deal_id, direction, term_set_id, headline, at, state, attested_by | `svc.acq.structuring` | confidential | [59](59-Negotiation-Intelligence.md) |
| `acq.outreach_draft` | id, counterparty_id, kind, body_ref, facts, status | `svc.acq.relationships` | confidential | [47](47-Deal-Origination.md) |
| `acq.package` | id, deal_id, structure_id, drafts, unknowns, figures_digest, review_state, reviewed_by_role | `svc.acq.financing` | confidential | [56](56-Lender-Discovery.md) |
| `acq.price_ceiling` | id, deal_id, version, amount, valuation_id, structure_id, direction, cause, approval_id, effective_at | `svc.acq.structuring` | confidential | [59](59-Negotiation-Intelligence.md) |
| `acq.process_record` | id, deal_id, name, starts_on, role, frequency, minutes, system, written, usual_error, stops_what | `svc.acq.diligence` | confidential | [52](52-Operational-Due-Diligence.md) |
| `acq.provider_match` | id, deal_id, provider_id, profile_version, verdict, met, failed, unknown, computed_at | `svc.acq.relationships` | confidential | [56](56-Lender-Discovery.md) |
| `acq.provider_profile` | id, counterparty_id, version, criterion, value, hard, source_ref, verified_at, state | `svc.acq.relationships` | internal | [56](56-Lender-Discovery.md) |
| `acq.question` | id, deal_id, workstream, text, asked_at, answered_at, answer_ref | `svc.acq.diligence` | confidential | [50](50-Financial-Due-Diligence.md) |
| `acq.role_dependency` | deal_id, role, holding, sole_holder, replacement_cost, evidence_ref | `svc.acq.diligence` | confidential; personal where one role is one person | [52](52-Operational-Due-Diligence.md) |
| `acq.screen_result` | deal_id, screen, verdict, value, threshold, evidence_ref | `svc.acq.screening` | confidential | [46](46-Business-Acquisition-Engine.md) |
| `acq.stress_result` | structure_id, condition, coverage, cash_left, verdict | `svc.acq.financing` | confidential | [55](55-Acquisition-Financing.md) |
| `acq.structure` | id, deal_id, shares, terms, computed quantities, verdict, reason | `svc.acq.financing` | confidential | [55](55-Acquisition-Financing.md) |
| `acq.system_record` | id, deal_id, kind, purpose, account_holder, monthly_cost, supported_until, restore_tested_at, required_spend, evidence_ref | `svc.acq.diligence` | confidential | [53](53-Technology-Due-Diligence.md) |
| `acq.term_set` | id, deal_id, version, structure_id, purchase_kind, adjustments, findings_answered, findings_open, largest_payment, counsel_review_id | `svc.acq.structuring` | confidential | [58](58-Transaction-Structuring.md) |
| `acq.thesis` | id, version, fields, falsifiers, review_at, status | `svc.acq.sourcing` | internal | [47](47-Deal-Origination.md) |
| `acq.valuation` | id, deal_id, scenario, method, low, high, governing_price, weakest_provenance | `svc.acq.valuation` | confidential | [49](49-Business-Valuation.md) |
| `ai.agent_manifest` | role_id, version, digest, the fifteen attributes, approval_id, effective_from | `svc.ai.agents` | internal | [27](27-Agent-Organization.md) |
| `ai.agent_role` | id, group, kind, purpose, tier_ceiling, state, owner, reviewed_at, review_interval, manifest_digest | `svc.ai.agents` | internal | [27](27-Agent-Organization.md) |
| `ai.agent_run` | id, role_id, manifest_digest, parent_run_id, depth, case_id, brief_digest, status, stop_rule, started_at, finished_at, wall_ms, tool_calls, model_calls, tokens, finding_ref | `svc.ai.agents` | internal; confidential when the brief is | [28](28-Agent-Orchestration.md) |
| `ai.calibration` | category, horizon, component, window_end, resolved_count, coverage, score, baseline_score, skill_se, weight, drifting | `svc.ai.evals` | internal | [08](08-Metacognition.md) |
| `ai.counterfactual_score` | id, decision_id, alternative, kind, fixed_at, settled_at, simulated_outcome, regret, sample_size, trial_id | `svc.ai.evals` | internal; confidential for a deal | [10](10-Counterfactual-Intelligence.md) |
| `ai.decision` | id, class, state, question, evidence_refs, options, chosen, forecast_ids, challenge_id, request_id, size, money_kind, versions, recorded_at | `svc.ai.evals` | internal; confidential when the subject is a deal | [29](29-Decision-Intelligence.md) |
| `ai.decision_replay` | id, decision_id, build, result, diverged_stage, diverged_field, reread_parts, replayed_at | `svc.ai.evals` | internal | [10](10-Counterfactual-Intelligence.md) |
| `ai.drift_signal` | id, component, signal, measure, threshold, detected_at, response | `svc.ai.evals` | internal | [32](32-Continuous-Learning.md) |
| `ai.evaluation_run` | id, set_id, set_digest, model_version_id, configuration, pass_rate, interval_low, interval_high, cost_per_item, baseline_pass_rate, ran_at | `svc.ai.evals` | internal | [82](82-Model-Evolution.md) |
| `ai.evaluation_set` | id, task_class, version, digest, item_count, marker, created_at | `svc.ai.evals` | confidential | [82](82-Model-Evolution.md) |
| `ai.forecast` | id, category, subject, issued_at, inputs_as_of, input_digest, point, lower, upper, level, baseline_kind, baseline_value, forecaster, money_kind | `svc.ai.evals` | internal; confidential when the subject is a deal | [11](11-World-Models.md) |
| `ai.forecast_outcome` | forecast_id, outcome, resolver, source_ref, resolved_at, score, baseline_score, inside_interval | `svc.ai.evals` | the same as its forecast | [11](11-World-Models.md) |
| `ai.frozen_copy` | component, quarter, digest, frozen_at, forward_score, live_score, interval_low, interval_high | `svc.ai.evals` | internal | [32](32-Continuous-Learning.md) |
| `ai.handoff` | id, from_run_id, to_role_id, question_digest, capability_subset, budget, deadline, outcome, result_ref | `svc.ai.agents` | internal; confidential when the brief is | [28](28-Agent-Orchestration.md) |
| `ai.learning_change` | id, kind, component, hypothesis_id, experiment_id, evaluation_run_id, verification_id, authorization_id, state, proposed_at, closed_at, outcome | `svc.ai.evals` | internal | [32](32-Continuous-Learning.md) |
| `ai.model_call` | call_id, at, task_class, tier, model_version_id, effort, input_tokens, cached_tokens, output_tokens, cost, latency_ms, data_class, run_id, decision_id, prompt_digest, outcome | `svc.ai.gateway` | internal | [31](31-Model-Routing.md) |
| `ai.model_version` | id, kind, provider, pinned_version, artifact_digest, state, owner, admitted_at, expires_at, rollback_to, terms_review_ref | `svc.ai.evals` | internal | [82](82-Model-Evolution.md) |
| `ai.panel_session` | id, question, members, weights, spread, aggregate_forecast_id, member_forecast_ids, cost, convened_at | `svc.ai.agents` | internal; confidential when the question is a deal | [13](13-Collective-Intelligence.md) |
| `ai.promotion` | id, model_version_id, task_class, displaced_version_id, evaluation_run_id, shadow_from, shadow_to, authorization_id, at | `svc.ai.evals` | internal | [82](82-Model-Evolution.md) |
| `ai.routing_policy` | task_class, tier, effort, output_ceiling, cache_rule, batch_allowed, class_ceiling, evidence_run_id, valid_from | `svc.ai.gateway` | internal | [31](31-Model-Routing.md) |
| `ai.run_access` | run_id, at, capability, resource, allowed | `svc.ai.agents` | internal | [28](28-Agent-Orchestration.md) |
| `ctl.backlog_item` | id, level, parent_id, phase, story, acceptance, rank, state, usd, owner_minutes | `svc.ctl.scheduler` | confidential | [96](96-Improvement-Scheduler.md) |
| `ctl.job` | id, name, period, rank, due_at, state, reason | `svc.ctl.scheduler` | internal | [96](96-Improvement-Scheduler.md) |
| `ctl.job_run` | id, job_id, attempt, started_at, ended_at, outcome, usd, minutes, release_id | `svc.ctl.scheduler` | internal | [96](96-Improvement-Scheduler.md) |
| `ctl.notice` | id, kind, subject_ref, channel, sent_at, opened_at | `svc.ctl.scheduler` | internal | [95](95-Mobile-Command-Center.md) |
| `ctl.phase` | id, state, entered_at, left_at, evidence, step | `svc.ctl.scheduler` | internal | [96](96-Improvement-Scheduler.md) |
| `ctl.schedule` | name, purpose, trigger, ceiling, safe_twice, if_missed, reader, last_read_at, enabled | `svc.ctl.scheduler` | internal | [96](96-Improvement-Scheduler.md) |
| `ctl.view_use` | view_id, month, opened, minutes, last_opened_at | `svc.ctl.scheduler` | internal | [95](95-Mobile-Command-Center.md) |
| `ctl.week_plan` | week, items, ceiling_usd, left_out, approval_id | `svc.ctl.scheduler` | confidential | [96](96-Improvement-Scheduler.md) |
| `data.coverage_item` | item, family, decision_ref, source_class, version, state, reviewed_at | `svc.data.catalog` | internal | [14](14-Global-Data-Intelligence.md) |
| `data.dataset` | id, layer, schema_version, key_columns, time_columns, freshness_bound, classification, owner | `svc.data.store` | internal | [23](23-Data-Architecture.md) |
| `data.document` | object_hash, kind, pages, extractor_version, tier, arithmetic_verdict | `svc.data.documents` | as the object | [50](50-Financial-Due-Diligence.md) |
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
| `eng.build_session` | id, story_ref, branch, model_tier, opened_at, closed_at, opening_tokens, cache_read_tokens, output_tokens, job_minutes, owner_minutes, result | `svc.eng.factory` | internal | [94](94-Development-Efficiency.md) |
| `eng.capability` | id, name, person, number, predicted_low, predicted_high, monthly_cost, entered_on, review_on, last_used, state | `svc.eng.factory` | internal | [74](74-Capability-Expansion.md) |
| `eng.change_class` | id, name, paths, level, changed_by_approval | `svc.eng.factory` | internal | [84](84-Autonomous-SDLC.md) |
| `eng.change_request` | id, source_ref, class, level, author, acceptance_ref, predicted, measured, state, commit, judge_run_id, approval_id | `svc.eng.factory` | internal | [84](84-Autonomous-SDLC.md) |
| `eng.core_item` | id, kind, path_or_contract, guard_test, added_on, owner_signature_ref | `svc.sec.authority` | internal | [75](75-Autonomous-Evolution.md) |
| `eng.defect` | id, first_seen, count, release_id, symptom, symptom_digest, place, harm, cause_class, cause, brought_in_by, escaped_from, test_ref, fixed_by, siblings_checked, state, closed_at | `svc.eng.factory` | confidential while open, then internal | [77](77-Autonomous-Bug-Repair.md) |
| `eng.evolution_quarter` | quarter, live_digest, frozen_digest, measures, predictions_made, predictions_met, spend, verdict | `svc.eng.quality` | internal | [75](75-Autonomous-Evolution.md) |
| `eng.feature` | id, gap_id, who, measure, today, predicted_low, predicted_high, by_date, cap, spent, exit_plan, frozen_at, state | `svc.eng.factory` | internal | [78](78-Autonomous-Feature-Development.md) |
| `eng.feature_slice` | id, feature_id, n, packet_id, change_id, usable, accepted_at | `svc.eng.factory` | internal | [78](78-Autonomous-Feature-Development.md) |
| `eng.fitness_function` | id, name, command, budget, enforced_by | `svc.eng.factory` | internal | [80](80-Architecture-Optimization.md) |
| `eng.fitness_value` | function_id, commit, at, value | `svc.eng.factory` | internal | [80](80-Architecture-Optimization.md) |
| `eng.gap` | id, target, source, evidence_ref, first_seen, times_seen, score, inputs, answer, decided_at | `svc.eng.factory` | internal | [74](74-Capability-Expansion.md) |
| `eng.healing_action` | id, sign, action, targets, limit, check, way_back, written_by, drilled_by, drilled_at, set_digest | `svc.eng.healing` | internal | [83](83-Self-Healing.md) |
| `eng.healing_run` | id, action_id, target, intent_at, acted_at, checked_at, outcome, defect_id, release_id | `svc.eng.healing` | internal | [83](83-Self-Healing.md) |
| `eng.judge_run` | id, change_id, commit, attempt, judge_digest, checks, verdict, reason_class, record_digest, minutes | `svc.eng.quality` | internal | [81](81-Autonomous-Testing.md) |
| `eng.mutation_run` | id, judge_run_id, path, operator, killed_by, seconds, called_equivalent | `svc.eng.quality` | internal | [81](81-Autonomous-Testing.md) |
| `eng.planted_change` | id, kind, good_or_bad, planted_by, commit, judge_run_id, caught | `svc.eng.quality` | confidential: hidden from every author | [81](81-Autonomous-Testing.md) |
| `eng.release` | id, digest, config_digest, change_ids, migrations, started_at, ended_at, state, trigger, minutes_to_restore | `svc.eng.factory` | internal | [84](84-Autonomous-SDLC.md) |
| `eng.release_flag` | name, state (off when created), acts_outside, change_id, review_on, set_by | `svc.eng.factory` | internal | [84](84-Autonomous-SDLC.md) |
| `eng.repair_attempt` | id, defect_id, n, supposed_cause, change_id, judge_run_id, outcome, tokens, dollars | `svc.eng.factory` | internal | [77](77-Autonomous-Bug-Repair.md) |
| `eng.work_packet` | id, change_id, goal, acceptance_ref, paths, keep_away, known, gates, budget_usd, budget_minutes, base_commit, issued_at, state, reason_class, note_ref | `svc.eng.factory` | internal | [76](76-Autonomous-Engineering.md) |
| `fin.attribution` | book, period, component, amount, residual | `svc.fin.portfolio` | internal | [40](40-Portfolio-Management.md) |
| `fin.book` | id, name, money_kind, mandate_digest, opened_at | `svc.fin.portfolio` | internal; confidential when it holds the owner's tickets | [40](40-Portfolio-Management.md) |
| `fin.gate_outcome` | id, strategy_id, stage, checks, passed, evidence_digest, decided_at, approvers | `svc.fin.strategies` | internal | [37](37-Strategy-Factory.md) |
| `fin.kill_condition` | strategy_id, kind, threshold, declared_at | `svc.fin.strategies` | internal | [37](37-Strategy-Factory.md) |
| `fin.packet` | request_id, parts, evidence_refs, completed_at | `svc.fin.advisory` | confidential | [43](43-Financial-Execution.md) |
| `fin.paper_fill` | id, order_id, quantity, price, commission, spread_cost, impact_cost, filled_at, channel | `svc.fin.paper` | internal | [39](39-Paper-Trading.md) |
| `fin.paper_order` | id, strategy_id, instrument, side, quantity, type, limit, placed_at, state | `svc.fin.paper` | internal | [39](39-Paper-Trading.md) |
| `fin.proposal` | id, book, as_of, target_gross, turnover, cost_bps, compromises, state | `svc.fin.portfolio` | internal | [40](40-Portfolio-Management.md) |
| `fin.proposal_leg` | proposal_id, instrument, current_weight, target_weight, quantity, reference_price, strategy_ids | `svc.fin.portfolio` | internal | [40](40-Portfolio-Management.md) |
| `fin.shadow_signal` | id, strategy_id, instrument, direction, size, issued_at, reference_price, scored_at, outcome | `svc.fin.paper` | internal | [39](39-Paper-Trading.md) |
| `fin.sizing_comparison` | proposal_id, rule, weights_digest, horizon_end, realised_result | `svc.fin.portfolio` | internal | [40](40-Portfolio-Management.md) |
| `fin.strategy` | id, family, style, horizon, hypothesis_id, baseline, stage, stage_since, money_kind | `svc.fin.strategies` | internal | [37](37-Strategy-Factory.md) |
| `fin.strategy_family` | name, admitted_at, data_licence_ref, active, trials_lifetime | `svc.fin.strategies` | internal | [37](37-Strategy-Factory.md) |
| `fin.ticket` | id, strategy_id, instrument, side, quantity, price_limit, expires_at, label, state | `svc.fin.advisory` | confidential | [43](43-Financial-Execution.md) |
| `fin.ticket_outcome` | ticket_id, outcome, quantity, price, approval_id, statement_line_ref | `svc.fin.advisory` | confidential | [43](43-Financial-Execution.md) |
| `gov.action_request` | id, class, level, author, parameters_hash, state, not_before, deadline | `svc.sec.authority` | internal | [86](86-Autonomy-Authorization.md) |
| `gov.activity_finding` | id, activity, place, verdict, conditions, given_by_role, counsel_review_id, basis_ref, granted_at, expires_at, withdrawn_at | `svc.sec.policy` | confidential | [90](90-Compliance-Governance.md) |
| `gov.approval` | id, request_id, signer, signature, signed_hash, used_at | `svc.sec.authority` | internal | [86](86-Autonomy-Authorization.md) |
| `gov.control_check` | control_id, statement, expected, observed, source, checked_at, evidence_ref, state | `svc.sec.policy` | confidential | [89](89-Security-Architecture.md) |
| `gov.egress_rule` | capability, host, method, path_prefix, max_data_class, daily_byte_cap, licence_ref, review_by, file_hash | `svc.sec.policy` | internal | [88](88-Network-Architecture.md) |
| `gov.grant` | id, principal, class, scope, budget, expires_at, approval_id | `svc.sec.authority` | internal | [86](86-Autonomy-Authorization.md) |
| `gov.stop_state` | scope, engaged_by, engaged_at, released_by | `svc.sec.authority` | internal | [86](86-Autonomy-Authorization.md) |
| `id.access_review` | account_id, reviewed_at, reviewer, findings, next_review_at | `svc.id.accounts` | confidential | [17](17-Account-Management.md) |
| `id.account` | id, kind, provider, purpose, owner_principal, state, permissions, renewal_date, expense_ref, quota, recovery_ref, last_activity_at, retirement_criteria | `svc.id.accounts` | confidential | [17](17-Account-Management.md) |
| `id.account_link` | account_id, linked_kind, linked_id, permission | `svc.id.accounts` | confidential | [17](17-Account-Management.md) |
| `id.account_transition` | account_id, from_state, to_state, actor, request_id, attestation_ref, at, reason | `svc.id.accounts` | confidential | [17](17-Account-Management.md) |
| `id.auth_record` | principal_id, method, at, outcome, reason, origin_class | `svc.id.principals` | internal; personal for a person's rows | [19](19-Identity-Architecture.md) |
| `id.credential_ref` | id, account_id, store_name, kind, scope, destination, purpose, expires_at, rotation_class, rotated_at, state | `svc.id.secrets` | confidential | [20](20-Secrets-Management.md) |
| `id.credential_use` | credential_ref_id, caller, purpose, hour, uses, refusals, last_used_at | `svc.id.secrets` | internal | [20](20-Secrets-Management.md) |
| `id.mail_alias` | id, mailbox_id, local_part, purpose, account_id, state, recorded_attestation_ref, retired_at | `svc.id.mail` | confidential | [18](18-Email-Management.md) |
| `id.mail_route` | message_hash, alias_id, received_at, sender_domain, sender_checks, route, raw_object_hash | `svc.id.mail` | confidential; personal where the sender is a person | [18](18-Email-Management.md) |
| `id.mailbox` | id, account_id, domain, purpose, access_scope, credential_ref_id, state, last_polled_at | `svc.id.mail` | confidential | [18](18-Email-Management.md) |
| `id.principal` | id, kind, name, role, state, registered_approval_id, retired_at | `svc.id.principals` | internal | [19](19-Identity-Architecture.md) |
| `id.principal_key` | principal_id, method, public_key, fingerprint, ceiling, enrolled_approval_id, enrolled_at, revoked_at | `svc.id.principals` | internal | [19](19-Identity-Architecture.md) |
| `id.rotation` | id, credential_ref_id, reason, requested_by, approval_id, completed_at, verified_by | `svc.id.secrets` | internal | [20](20-Secrets-Management.md) |
| `id.spent_challenge` | nonce, request_id, issued_at, spent_at | `svc.id.principals` | internal | [19](19-Identity-Architecture.md) |
| `know.causal_claim` | id, cause, effect, mechanism, unit, horizon, standing, strategy, assumptions, estimate, standard_error, sample_size, valid_from, known_at, retired_at | `svc.know.graph` | internal; confidential for an owned company | [09](09-Causal-Intelligence.md) |
| `know.contradiction` | id, relation_a, relation_b, gap, found_at, resolved_by | `svc.know.graph` | internal | [25](25-Knowledge-Graph.md) |
| `know.embedding` | item_id, model_version_id, dimensions, vector, created_at | `svc.know.memory` | internal; confidential when its item is | [26](26-Institutional-Memory.md) |
| `know.entity` | id, kind, canonical_name, country, coherence, state, valid_from, valid_to, known_at | `svc.know.graph` | internal; personal for a natural person | [25](25-Knowledge-Graph.md) |
| `know.entity_identifier` | entity_id, scheme, value, source_id, known_at | `svc.know.graph` | internal | [25](25-Knowledge-Graph.md) |
| `know.lesson` | id, statement, falsifier, support_count, independent_sources, state, review_at, valid_from, superseded_by, authorizer | `svc.know.memory` | internal; confidential when a source is | [26](26-Institutional-Memory.md) |
| `know.memory_item` | id, kind, domain, case_id, summary, standing, outcome_ref, occurred_at, known_at, retention_class, expires_at, superseded_by, withdrawn_at | `svc.know.memory` | internal; confidential when scoped to a case | [26](26-Institutional-Memory.md) |
| `know.memory_source` | item_id, source_kind, ref, span | `svc.know.memory` | internal | [26](26-Institutional-Memory.md) |
| `know.ontology_kind` | name, family, version, evaluation_ref, added_at, retired_at | `svc.know.graph` | internal | [25](25-Knowledge-Graph.md) |
| `know.procedure` | id, name, version, steps_ref, support_count, recorded_at | `svc.know.memory` | internal | [26](26-Institutional-Memory.md) |
| `know.relation` | id, from_entity, to_entity, kind, attributes, valid_from, valid_to, known_at, retracted_at, review_at, standing, confidence | `svc.know.graph` | internal; confidential for a deal or an owned company; personal when an end is a natural person | [25](25-Knowledge-Graph.md) |
| `know.relation_source` | relation_id, source_id, document_id, span, excerpt of 280 characters at most, recorded_at | `svc.know.graph` | internal; confidential when its source is | [25](25-Knowledge-Graph.md) |
| `know.resolution` | id, record_source, record_digest, candidate_entity_id, score, decision, decided_by, decided_at, reversed_at | `svc.know.graph` | internal | [25](25-Knowledge-Graph.md) |
| `obs.alert` | id, kind, subject, first_seen, last_seen, acknowledged_at, action_taken, useful, incident_id | `svc.obs.slo` | internal | [91](91-Observability-SRE.md) |
| `obs.environment` | env_id, purpose, provider, region, monthly_ceiling, last_healthy_at, billing_state, review_by, closed_at | `svc.obs.slo` | internal | [87](87-Cloud-Infrastructure.md) |
| `obs.kpi_definition` | id, area, version, query, threshold, decision, detects | `svc.obs.telemetry` | internal | [98](98-Performance-Metrics.md) |
| `obs.kpi_value` | kpi_id, version, at, value, class | `svc.obs.telemetry` | internal; confidential for financial measures | [98](98-Performance-Metrics.md) |
| `obs.objective` | id, service, indicator, target, window, budget_left, measured_at, state | `svc.obs.slo` | internal | [91](91-Observability-SRE.md) |
| `ops.activity_decision` | company_id, activity, answer, reason, decided_by, review_on | `svc.ops.company` | confidential | [62](62-Portfolio-Company-Operations.md) |
| `ops.backup_set` | id, data_set, taken_at, copy_no, digest, chain_head, key_fingerprint, image_digest, checked_at, restored_at, restore_seconds, expires_at | `svc.eng.healing` | internal | [92](92-Disaster-Recovery.md) |
| `ops.company` | id, entity_ref, deal_ref, owned_since, deputy_role, state | `svc.ops.company` | confidential | [62](62-Portfolio-Company-Operations.md) |
| `ops.company_connection` | id, company_id, system_kind, step, scope_seen, granted_at, withdrawn_at, last_read_at, secret_ref | `svc.ops.company` | confidential | [62](62-Portfolio-Company-Operations.md) |
| `ops.company_report` | company_id, period, measure, value, unknown_reason, source_ref, issued_at | `svc.ops.company` | confidential | [62](62-Portfolio-Company-Operations.md) |
| `ops.consolidation` | period, entity_count, eliminated, breaks, digest, signed_at | `svc.ops.holdco` | confidential | [67](67-Holding-Company-Management.md) |
| `ops.covenant` | id, company_id, clause_ref, name, kind, threshold, agreed_or_assumed, test_on, observed, headroom | `svc.ops.company` | confidential | [62](62-Portfolio-Company-Operations.md) |
| `ops.distribution_proposal` | id, entity, amount, first_refusal, decided_at | `svc.ops.holdco` | confidential | [67](67-Holding-Company-Management.md) |
| `ops.drill` | id, scenario_id, at, result, gaps | `svc.obs.telemetry` | internal | [97](97-Failure-Scenarios.md) |
| `ops.exit_option` | review_id, answer, measures, blocked_by, rank | `svc.ops.holdco` | confidential | [68](68-Exit-Strategies.md) |
| `ops.exit_readiness` | entity, item, state, evidence_ref, checked_at | `svc.ops.holdco` | confidential | [68](68-Exit-Strategies.md) |
| `ops.exit_review` | id, entity, as_of, trigger, answer, value_low, value_high, net_low, net_high, decided_at, next_review_on | `svc.ops.holdco` | confidential | [68](68-Exit-Strategies.md) |
| `ops.experiment` | id, route_id, claim, number, reach_needed, cap, owner_hours_cap, ends_on, terms_hash, result | `svc.ops.ventures` | confidential | [71](71-Revenue-Generation.md) |
| `ops.experiment_observation` | experiment_id, at, reached, responses, payment_entry_ref | `svc.ops.ventures` | confidential | [71](71-Revenue-Generation.md) |
| `ops.fund` | id, kind, vintage, size, terms, term_sources, eligibility_state, confirmed_by_role, confirmed_at | `svc.ops.funds` | confidential | [66](66-Private-Equity-Fund-Investing.md) |
| `ops.fund_commitment` | id, fund_id, committed, called, recallable, signed_at, approval_id | `svc.ops.funds` | confidential | [66](66-Private-Equity-Fund-Investing.md) |
| `ops.fund_evaluation` | id, fund_id, case, measure, value, source_class, computed_at | `svc.ops.funds` | confidential | [66](66-Private-Equity-Fund-Investing.md) |
| `ops.fund_flow` | id, commitment_id, kind, amount, at, notice_ref, attested_by | `svc.ops.funds` | confidential | [66](66-Private-Equity-Fund-Investing.md) |
| `ops.improvement_plan` | id, subject_kind, subject_ref, version, diligence_digest, none_found, issued_at | `svc.ops.transformation` | confidential | [60](60-Business-Transformation.md) |
| `ops.incident` | id, scenario_id, opened_at, closed_at, response, recovery, lesson_id | `svc.obs.telemetry` | internal | [97](97-Failure-Scenarios.md) |
| `ops.income_route` | id, name, rank, evidence, evidence_class, state, revive_condition | `svc.ops.ventures` | confidential | [71](71-Revenue-Generation.md) |
| `ops.initiative` | id, plan_id, lever, improves, class, baseline_ref, the ten quantities of section 5, way_back, stage | `svc.ops.transformation` | confidential | [60](60-Business-Transformation.md) |
| `ops.initiative_result` | initiative_id, measure, baseline, observed, period, source_ref, measured_by, verdict | `svc.ops.transformation` | confidential | [60](60-Business-Transformation.md) |
| `ops.intercompany_agreement` | id, provider, receiver, service, rate, basis, ends_on | `svc.ops.holdco` | confidential | [67](67-Holding-Company-Management.md) |
| `ops.operating_plan` | id, deal_id, company_ref, version, diligence_digest, closing_on, hours_available, issued_at | `svc.ops.company` | confidential | [61](61-Post-Acquisition-Planning.md) |
| `ops.ownership_link` | parent, child, share, valid_from, valid_to, document_hash | `svc.ops.holdco` | confidential | [67](67-Holding-Company-Management.md) |
| `ops.plan_gate` | plan_id, gate, due_on, verdict, missing_items, waived_reason, evaluated_at | `svc.ops.company` | confidential | [61](61-Post-Acquisition-Planning.md) |
| `ops.plan_item` | id, plan_id, horizon, action, owner_role, due_on, hours, evidence_kind, evidence_ref, required_for_gate, state | `svc.ops.company` | confidential | [61](61-Post-Acquisition-Planning.md) |
| `ops.promise` | id, kind, promisor, beneficiary, amount, triggers, valid_from, released_at, document_hash | `svc.ops.holdco` | confidential | [67](67-Holding-Company-Management.md) |
| `ops.scaling_review` | id, company_id, period, tests, evidence_refs, constraint_measure, lever, cash_needed, verdict | `svc.ops.transformation` | confidential | [63](63-Business-Scaling.md) |
| `ops.scenario` | id, name, probability, severity, detection_measure, last_drill_at | `svc.obs.telemetry` | internal | [97](97-Failure-Scenarios.md) |
| `ops.synergy` | id, company_id, account_line, period, cause, owner_role, due_on, cost_to_achieve, baseline_ref, amount, state, measured_by | `svc.ops.transformation` | confidential | [64](64-Mergers-and-Acquisitions.md) |
| `ops.venture` | id, kind, problem, who_pays_today, generator, stage, answer, opened_at, closed_at | `svc.ops.ventures` | confidential | [70](70-Business-Creation.md) |
| `ops.venture_comparison` | venture_id, answer, cash_at_risk, months_to_first_dollar, odds, odds_class, owner_hours, cash_flow_if_works | `svc.ops.ventures` | confidential | [70](70-Business-Creation.md) |
| `ops.venture_output` | venture_id, output, step, artifact_ref, produced_by, verdict | `svc.ops.ventures` | confidential | [70](70-Business-Creation.md) |
| `res.advisory_match` | id, advisory_id, package, version, scope, severity, found_at, closed_at, exception_until | `svc.res.radar` | internal | [79](79-Technology-Intelligence.md) |
| `res.experiment` | id, hypothesis_id, primary_measure, baseline, sample_rule, stopping_rule, data_cutoff, registered_at, verdict, effect, interval_low, interval_high, replication_of | `svc.res.lab` | internal | [33](33-Scientific-Discovery.md) |
| `res.game_model` | id, subject, players, stages, inputs, guesses, first_move_shares, pivotal_guess, prediction_ids, created_at | `svc.res.lab` | confidential | [12](12-Strategic-Intelligence.md) |
| `res.hypothesis` | id, family, statement, mechanism, falsifier, source, formed_at, verdict, verdict_version | `svc.res.lab` | internal | [33](33-Scientific-Discovery.md) |
| `res.quantum_entry_test` | id, quarter, workload, beats_baseline, ablation_passed, net_gain, replicated, decision, decided_by | `svc.qnt.lab` | internal | [36](36-Quantum-Architecture.md) |
| `res.quantum_run` | id, experiment_id, workload, instance_digest, variables, solver_kind, provider_kind, baseline_value, candidate_value, margin, verdict, cost, wall_ms, ran_at | `svc.qnt.lab` | internal | [36](36-Quantum-Architecture.md) |
| `res.radar_item` | id, name, area, state, reason, trigger, person, monthly_cost, way_out, next_date | `svc.res.radar` | internal | [79](79-Technology-Intelligence.md) |
| `res.refutation_run` | id, claim_id, test, seed, result, estimate_before, estimate_after, trial_id, run_at | `svc.res.lab` | internal | [09](09-Causal-Intelligence.md) |
| `res.sandbox_run` | id, experiment_id, code_commit, lockfile_digest, dataset_digests, seed, processor_seconds, exit_status, manifest_digest | `svc.res.sandbox` | internal | [33](33-Scientific-Discovery.md) |
| `res.scenario_plan` | id, subject, scenarios, signposts, responses, review_date, state | `svc.res.lab` | confidential | [12](12-Strategic-Intelligence.md) |
| `res.technology_trial` | id, item_id, measure, baseline, margin, budget, ends_on, result, spend | `svc.res.radar` | internal | [79](79-Technology-Intelligence.md) |
| `res.trial` | family, sequence, experiment_id, charged_at, lifetime_after, quarter, quarter_count, previous_hash, hash | `svc.res.lab` | internal | [33](33-Scientific-Discovery.md) |
| `risk.challenge` | id, request_id, challenger, claim_restated, alternatives, change_of_mind | `svc.risk.challenge` | internal | [85](85-Independent-Challenge.md) |
| `risk.finding` | id, challenge_id, kind, severity, evidence_ref, response, later_verdict | `svc.risk.challenge` | internal | [85](85-Independent-Challenge.md) |
| `risk.limit` | id, plane, entity, measure, threshold, direction, set_by, approval_id, effective_at | `svc.risk.enterprise` | confidential | [42](42-Financial-Risk.md) |
| `risk.limit_check` | id, request_ref, limit_id, value, threshold, input_digest, outcome, at | `svc.risk.enterprise` | confidential | [42](42-Financial-Risk.md) |
| `risk.limit_proof` | limit_id, firing_test, mutation, last_run_at, run_ref | `svc.risk.enterprise` | internal | [42](42-Financial-Risk.md) |
| `risk.stress_run` | id, books_digest, scenario_id, limit_id, value, breached | `svc.risk.enterprise` | confidential | [42](42-Financial-Risk.md) |
| `risk.stress_scenario` | id, name, shocks, historical, source_ref, set_by | `svc.risk.enterprise` | internal | [42](42-Financial-Risk.md) |
| `sim.assumption` | twin_id, version, name, value, low, high, distribution, source_ref, evidence_class, set_by, set_at | `svc.sim.twin` | confidential | [34](34-Digital-Twins.md) |
| `sim.backtest_result` | run_id, result_digest, gross_return, cost_commission, cost_spread, cost_impact, cost_borrow, cost_tax, research_cost, net_return, baseline_return, rejected_orders, guarded_reads | `svc.sim.backtest` | internal | [38](38-Backtesting.md) |
| `sim.backtest_run` | id, strategy_id, family, data_cutoff, universe_rule, cost_model_digest, config_digest, started_at, finished_at | `svc.sim.backtest` | internal | [38](38-Backtesting.md) |
| `sim.bias_check` | run_id, check, passed, detail | `svc.sim.backtest` | internal | [38](38-Backtesting.md) |
| `sim.run` | id, twin_id, twin_version, scenario_ids, method, seed, paths, measure, interval_low, interval_high, standard_error, sensitivity_rank, ran_at | `svc.sim.twin` | confidential | [34](34-Digital-Twins.md) |
| `sim.scenario` | id, kind, drivers, magnitudes, duration, source_ref, version | `svc.sim.twin` | internal | [34](34-Digital-Twins.md) |
| `sim.twin` | id, target_kind, subject_ref, model_form, version, calibrated_at, reconciliation_error, state | `svc.sim.twin` | confidential | [34](34-Digital-Twins.md) |

250 rows, harvested from 89 documents.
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

The cloud blueprint calls one database for the ledger, the graph, agent memory
and every service table an anti-pattern: "Separate trust/performance domains"
(section 28). Both reasons are taken seriously. Trust is kept apart inside the
one database: a schema for each plane, one writing service for each table, and
row policies the code cannot widen. The load that would need a second database
does not exist yet. When it does, or when Version B begins, `gov` and `acct` move
out first, because a fault in them costs the most.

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
