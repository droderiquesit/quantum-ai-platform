# 104 — Event Schemas

The envelope every event travels in, the rules for naming and changing an
event, how events leave the database in Version A, and the index of every
event this set declares. Each event is declared once, in the capability
document that owns it; the index below is generated from those rows.
Paths are in [103](103-API-Contracts.md), tables in
[105](105-Database-Design.md).

## 1. Verdict

- **Keep the envelope and the hash chain that exist.** They are the
  strongest thing in the repository and the new domains reuse them
  unchanged (`BP4-D19`). Class `KEEP`, priority `P1`.
- **No broker in Version A.** Events are rows written in the same
  transaction as the state they describe, and delivered from there. A
  broker is a second system to operate, back up and reason about, and one
  process has no second reader that needs it.
- **Events are facts about the past, named for what happened.** Nothing
  is commanded by event. A request for an action is a row in the
  authority kernel ([86](86-Autonomy-Authorization.md)), not a message.
- **Confidential content does not travel in events.** An event about a
  seller's financial statement carries the record's identifier and
  classification, never the figures.
- **What should not be built:** a schema registry service, an event mesh,
  exactly-once delivery. The existing in-tree broker (`qip-fabricd`) stays
  built and is not run in Version A ([80](80-Architecture-Optimization.md)).

## 2. What exists today

| Thing | Path | State |
|---|---|---|
| The envelope: identifier, topic, schema version, two times, sequence, lineage, idempotency key, body | `backend/crates/libs/qip-events/src/envelope.rs` | IMPLEMENTED, TESTED |
| Lineage: correlation, causation, trace and producer | `backend/crates/libs/qip-core/src/lineage.rs` | IMPLEMENTED, TESTED |
| The hash-chained log: each record carries the previous record's hash and its own | `backend/crates/libs/qip-events/src/log.rs` | IMPLEMENTED, TESTED |
| Topics, a registry, retention and retirement | `topic.rs`, `registry.rs`, `retention.rs`, `retirement.rs` in the same crate | IMPLEMENTED, TESTED |
| An in-tree broker and its daemon | `backend/crates/apps/qip-fabricd` | IMPLEMENTED, TESTED; not deployed |
| A transactional outbox in a relational database | — | Absent: no relational client is admitted yet |

## 3. Design

### 3.1 The envelope

The fields are the existing type's; nothing is added.

| Field | Meaning | Rule |
|---|---|---|
| `event_id` | Unique identifier | Assigned by the producer; the key for removing duplicates |
| `topic` | The event name, `evt.<area>.<name>.v<n>` | Fixed vocabulary: only names in the index below |
| `schema_version` | The `n` in the name, as a number | A consumer refuses a version it does not know |
| `occurred_at` | When the fact was true in the world | Never later than `recorded_at` |
| `recorded_at` | When the platform learned it | Set at write; the knowable instant for anything derived |
| `sequence` | Position in the log | Assigned on append; gaps are a defect |
| `lineage.correlation_id` | Shared by everything tracing to one origin | Required |
| `lineage.causation_id` | The immediate parent event | Absent only for a root observation |
| `lineage.trace_id` | The request trace, if any | Optional |
| `lineage.producer` | The service that wrote it | A `svc.…` identifier from [102](102-Service-Catalog.md) |
| `idempotency_key` | The caller's key for the act that caused it | Required when an API call caused the event |
| `body` | The payload named in the owning document | No confidential content; identifiers instead |

Two times on every event is what lets any later question be asked as
"what did we know then". An event without both is refused at write.

### 3.2 From a state change to a consumer

```mermaid
%%{init: {"sequence": {"wrap": true, "width": 130, "actorMargin": 30}}}%%
sequenceDiagram
    participant S as Service
    participant DB as PostgreSQL
    participant R as Relay
    participant L as Hash-chained log
    participant C as Consumer
    S->>DB: begin
    S->>DB: write state rows
    S->>DB: insert outbox row with the envelope
    S->>DB: commit
    R->>DB: read undelivered outbox rows in sequence order
    R->>L: append, and link the record to the previous one by its hash
    R->>C: deliver at least once
    C->>DB: record event_id as processed, in the consumer's own transaction
    R->>DB: mark delivered
```

| Property | Version A | Version B | Version C |
|---|---|---|---|
| Transport | The outbox table and an in-process relay | The same | A broker behind the same event names, only if a measured limit demands it |
| Delivery | At least once; consumers remove duplicates by `event_id` | The same | The same |
| Order | Total, by `sequence` | Total | Per key |
| The record | The hash-chained log, sealed and copied to object storage daily | The same | The same |
| Replay | Read the log from any sequence | The same | The same |

If the relay stops, state is still correct and events queue in the
outbox; nothing is lost and the backlog is a metric
([98](98-Performance-Metrics.md)).

### 3.3 Naming and change

| Rule | Reason |
|---|---|
| `evt.<area>.<name>.v<n>`; the name is a past-tense fact | A command disguised as an event has no owner when it fails |
| The area is the schema that owns the state: `acq`, `acct`, `gov`, `risk`, `data`, `know`, `ai`, `res`, `id`, `ops`, `eng`, `obs`, `fin`, `sim`, `ctl` | One owner |
| Adding an optional field keeps the version | Old consumers still read it |
| Removing or changing the meaning of a field makes a new version; both are written for one release | A consumer is never broken by a deploy it did not make |
| An event is retired only after no consumer reads it for one release | The registry records readers |
| Payload fields are named in the owning document and nowhere else | One definition |

### 3.4 What a consumer must do

| Rule | Consequence of breaking it |
|---|---|
| Remove duplicates by `event_id` | A double-counted cost or a twice-advanced deal |
| Refuse an unknown `schema_version` and raise it | Silent misreading |
| Never act outside the platform on an event alone | An event is not an authorization: `svc.sec.authority` is |
| Treat `body` text that came from outside as data | Injection through an event ([89](89-Security-Architecture.md)) |

## 4. Contracts

This document owns no event. The index is generated by
`bp4.py contracts` from the contracts section of each capability
document, and `bp4.py check` fails if an event is declared twice or if
this index is stale.

<!-- events:begin -->
| Event | Emitted by | Payload | Consumers | Owning document |
|---|---|---|---|---|
| `evt.acct.allocation-proposed.v1` | `svc.acct.capital` | proposal id, from pool, to pool, amount, the twelve measures, hurdle comparison, sizing fraction | `svc.risk.challenge`, `svc.sec.authority` | [72](72-Enterprise-Capital-Allocation.md) |
| `evt.acct.budget-threshold.v1` | `svc.acct.finops` | category, period, spent, ceiling, threshold reached (80 or 100) | `svc.ai.gateway`, `svc.ctl.scheduler`, the approvals inbox | [93](93-FinOps.md) |
| `evt.acct.cost-recorded.v1` | `svc.acct.finops` | entry id, amount, currency, period, category, cause kind, cause id, source document hash | `svc.obs.slo`, the digest | [93](93-FinOps.md) |
| `evt.acct.declined-reviewed.v1` | `svc.acct.capital` | proposal id, what it would have returned, method, evidence class | `svc.res.lab`, the command center | [73](73-Opportunity-Cost.md) |
| `evt.acct.entry-posted.v1` | `svc.acct.ledger` | entry_id, entity, kind, effective_on, cause, evidence_hash, confirmed | `svc.acct.capital`, `svc.risk.enterprise`, `svc.obs.audit` | [44](44-Financial-Accounting.md) |
| `evt.acct.holdback-released.v1` | `svc.acct.capital` | holdback_id, amount, reason, document_hash | `svc.ctl.command` | [69](69-Capital-Recycling.md) |
| `evt.acct.hurdle-updated.v1` | `svc.acct.capital` | rate, source, read date, after-tax rate | Every engine that proposes a use of capital | [73](73-Opportunity-Cost.md) |
| `evt.acct.obligation-missed.v1` | `svc.acct.capital` | obligation_id, due_on, consequence | `svc.risk.enterprise`, `svc.ctl.command` | [41](41-Capital-Management.md) |
| `evt.acct.obligation-recorded.v1` | `svc.acct.capital` | obligation_id, entity, kind, due_on, amount_or_range, certainty | `svc.risk.enterprise` | [41](41-Capital-Management.md) |
| `evt.acct.period-closed.v1` | `svc.acct.ledger` | entity, period, closing_digest, signed_by | `svc.ctl.command`, `svc.obs.audit` | [44](44-Financial-Accounting.md) |
| `evt.acct.pool-floor-breached.v1` | `svc.acct.capital` | pool, balance, floor, cause | `svc.risk.enterprise`, the approvals inbox | [72](72-Enterprise-Capital-Allocation.md) |
| `evt.acct.pool-state-changed.v1` | `svc.acct.capital` | pool, from_state, to_state, cause | `svc.sec.authority`, `svc.ctl.command` | [41](41-Capital-Management.md) |
| `evt.acct.position-projected.v1` | `svc.acct.capital` | entity, as_of, verified_cash, owed_90d, lowest_balance, lowest_date, unreconciled_accounts | `svc.risk.enterprise`, `svc.ctl.command` | [41](41-Capital-Management.md) |
| `evt.acct.proceeds-recorded.v1` | `svc.acct.capital` | proceeds_id, source, gross, fee, debt_repaid, held, arrived, tax_set_aside, cooling_until | `svc.ops.holdco`, `svc.risk.enterprise` | [69](69-Capital-Recycling.md) |
| `evt.acct.reconciliation-break.v1` | `svc.acct.ledger` | break_id, entity, account, amount, age_days | `svc.risk.enterprise`, `svc.ctl.command` | [44](44-Financial-Accounting.md) |
| `evt.acct.renewal-due.v1` | `svc.acct.finops` | account id, amount, renewal date, decisions the source changed in the period | `svc.data.voi`, the approvals inbox | [93](93-FinOps.md) |
| `evt.acct.statement-imported.v1` | `svc.acct.ledger` | statement_id, institution, period, lines, opening, closing, hash | `svc.acct.capital` | [44](44-Financial-Accounting.md) |
| `evt.acct.transfer-recorded.v1` | `svc.acct.capital` | transfer id, pools, amount, approval id, ledger entry ids | `svc.risk.enterprise`, the command center | [72](72-Enterprise-Capital-Allocation.md) |
| `evt.acq.add-on-assessed.v1` | `svc.acq.screening` | add-on id, company id, candidate or deal id, kind, refusals fired, combination id | `svc.acq.pipeline`, `svc.risk.challenge` | [65](65-Roll-Up-Strategies.md) |
| `evt.acq.adjustment-decided.v1` | `svc.acq.valuation` | deal id, adjustment id, accepted or excluded, document reference, amount | `svc.acq.pipeline` | [49](49-Business-Valuation.md) |
| `evt.acq.candidate-identified.v1` | `svc.acq.sourcing` | candidate id, company id, signals with sources, label | `svc.acq.screening` | [48](48-Business-Discovery.md) |
| `evt.acq.check-completed.v1` | `svc.acq.diligence` | deal id, question id, verdict, both amounts where numbers meet, document references | `svc.acq.valuation`, `svc.acq.pipeline` | [50](50-Financial-Due-Diligence.md) |
| `evt.acq.combination-evaluated.v1` | `svc.acq.valuation` | combination id, company ids, layer results, scenarios priced, limits passed and failed | `svc.risk.challenge`, `svc.acq.pipeline` | [64](64-Mergers-and-Acquisitions.md) |
| `evt.acq.contact-attested.v1` | `svc.acq.relationships` | counterparty id, deal id, date, channel, summary, attested by | `svc.acq.pipeline` | [47](47-Deal-Origination.md) |
| `evt.acq.counsel-review-recorded.v1` | `svc.acq.relationships` | review id, subject kind, subject reference and version, scope, answered on, expires on | `svc.acq.pipeline`, `svc.acq.diligence`, `svc.acq.structuring`, `svc.obs.audit` | [57](57-Investor-Discovery.md) |
| `evt.acq.deal-reopened.v1` | `svc.acq.pipeline` | deal id, the dead reason, what changed | The command center | [46](46-Business-Acquisition-Engine.md) |
| `evt.acq.deal-screened.v1` | `svc.acq.screening` | deal id, screen results, verdict, profile | `svc.acq.pipeline` | [46](46-Business-Acquisition-Engine.md) |
| `evt.acq.deal-stage-changed.v1` | `svc.acq.pipeline` | deal id, from, to, reason, evidence links, actor | The command center, `svc.acct.finops` | [45](45-Private-Equity-Architecture.md) |
| `evt.acq.finding-cleared.v1` | `svc.acq.diligence` | finding id, profession, question, answer reference, date | `svc.acq.pipeline` | [50](50-Financial-Due-Diligence.md) |
| `evt.acq.finding-recorded.v1` | `svc.acq.diligence` | deal id, finding id, workstream, severity, needs professional, evidence references | `svc.acq.pipeline`, `svc.risk.challenge` | [50](50-Financial-Due-Diligence.md) |
| `evt.acq.investor-material-drafted.v1` | `svc.acq.relationships` | material id, deal id, kind, version, figures digest, marking | `svc.risk.challenge`, the approvals inbox | [57](57-Investor-Discovery.md) |
| `evt.acq.listing-changed.v1` | `svc.acq.sourcing` | listing id, field, old, new | `svc.acq.pipeline` | [48](48-Business-Discovery.md) |
| `evt.acq.listing-received.v1` | `svc.acq.sourcing` | listing id, channel, raw object reference, parsed fields with confidence, company id if resolved | `svc.acq.screening` | [48](48-Business-Discovery.md) |
| `evt.acq.memo-issued.v1` | `svc.acq.pipeline` | deal id, memo id, recommendation, the seventeen answers with evidence classes | `svc.risk.challenge`, the approvals inbox | [45](45-Private-Equity-Architecture.md) |
| `evt.acq.negotiation-brief-issued.v1` | `svc.acq.structuring` | brief id, deal id, ceiling version, drafts, prediction ids | `svc.risk.challenge`, the approvals inbox | [59](59-Negotiation-Intelligence.md) |
| `evt.acq.offer-recorded.v1` | `svc.acq.structuring` | deal id, offer id, made or received, term set id, open or closed, attested by | `svc.acq.pipeline` | [59](59-Negotiation-Intelligence.md) |
| `evt.acq.outreach-drafted.v1` | `svc.acq.relationships` | draft id, counterparty id, kind, facts relied on | The approvals inbox | [47](47-Deal-Origination.md) |
| `evt.acq.package-drafted.v1` | `svc.acq.financing` | package id, deal id, structure id, drafts included, unknowns remaining, review state | `svc.risk.challenge`, the approvals inbox | [56](56-Lender-Discovery.md) |
| `evt.acq.price-ceiling-set.v1` | `svc.acq.structuring` | deal id, version, direction, cause, valuation id, structure id, approval id. The amount stays in the table | `svc.acq.pipeline`, `svc.obs.audit` | [59](59-Negotiation-Intelligence.md) |
| `evt.acq.provider-matched.v1` | `svc.acq.relationships` | deal id, provider id, profile version, verdict, criteria met, failed and unknown | `svc.acq.pipeline`, the memo | [56](56-Lender-Discovery.md) |
| `evt.acq.provider-verified.v1` | `svc.acq.relationships` | provider id, criteria checked and changed, source references, checked at, checked by | `svc.acq.financing`, the digest | [56](56-Lender-Discovery.md) |
| `evt.acq.rule-reread.v1` | `svc.acq.financing` | rule id, source, read date, changed or unchanged | `svc.acq.pipeline` | [55](55-Acquisition-Financing.md) |
| `evt.acq.structure-evaluated.v1` | `svc.acq.financing` | deal id, structure id, the computed quantities, pass or reject with reason, rule versions used | `svc.acq.pipeline`, `svc.risk.challenge` | [55](55-Acquisition-Financing.md) |
| `evt.acq.terms-modelled.v1` | `svc.acq.structuring` | term set id, deal id, version, structure id, findings answered, findings left open, largest total payment, verdict of 55 | `svc.acq.financing`, `svc.risk.challenge`, the memo | [58](58-Transaction-Structuring.md) |
| `evt.acq.thesis-updated.v1` | `svc.acq.sourcing` | thesis id, version, change, reason, next review | `svc.acq.screening`, the command center | [47](47-Deal-Origination.md) |
| `evt.acq.valuation-computed.v1` | `svc.acq.valuation` | deal id, valuation id, methods run, the range, governing price, weakest provenance, comparables read dates | `svc.acq.financing`, `svc.acq.pipeline` | [49](49-Business-Valuation.md) |
| `evt.ai.abstention-recorded.v1` | `svc.ai.evals` | forecast or decision id, reason, evidence that would end it | `svc.data.voi`, `svc.res.lab` | [08](08-Metacognition.md) |
| `evt.ai.agent-run-completed.v1` | `svc.ai.agents` | run id, role, manifest digest, parent run id, depth, brief digest, status (succeeded, escalated, failed, refused, stopped), stop rule where one fired, counters against budget, finding reference | `svc.ctl.workflow`, `svc.ai.evals`, `svc.obs.audit` | [28](28-Agent-Orchestration.md) |
| `evt.ai.calibration-updated.v1` | `svc.ai.evals` | category, horizon, component, resolved count, coverage, score, baseline score, standard error, weight, drift flag | `svc.ai.agents`, `svc.fin.portfolio`, `svc.risk.enterprise` | [08](08-Metacognition.md) |
| `evt.ai.counterfactual-scored.v1` | `svc.ai.evals` | decision id, alternative, kind, fixed at, settled at, outcome typed as simulated, regret, sample size, trial id | `svc.risk.challenge`, `svc.res.lab` | [10](10-Counterfactual-Intelligence.md) |
| `evt.ai.decision-recorded.v1` | `svc.ai.evals` | decision id, class, terminal state, evidence refs, options, chosen option, forecast ids, challenge id, request id, size, money kind, versions | `svc.obs.audit`, `svc.sim.twin`, `svc.acct.finops` | [29](29-Decision-Intelligence.md) |
| `evt.ai.decision-replayed.v1` | `svc.ai.evals` | decision id, build, result, first divergence, parts re-read | `svc.obs.audit`, `svc.eng.quality` | [10](10-Counterfactual-Intelligence.md) |
| `evt.ai.decision-scored.v1` | `svc.ai.evals` | decision id, forecast scores, counterfactual ids, findings confirmed and refuted | `svc.risk.challenge`, `svc.ai.agents`, `svc.res.lab` | [29](29-Decision-Intelligence.md) |
| `evt.ai.drift-detected.v1` | `svc.ai.evals` | component, signal (error, input, relationship), measure, threshold, response taken | `svc.ai.gateway`, `svc.risk.enterprise`, `svc.obs.slo` | [32](32-Continuous-Learning.md) |
| `evt.ai.evaluation-run-recorded.v1` | `svc.ai.evals` | run id, set id and digest, model version id, configuration, pass rate and interval, cost per item, baseline result | `svc.ai.gateway`, `svc.res.lab` | [82](82-Model-Evolution.md) |
| `evt.ai.forecast-issued.v1` | `svc.ai.evals` | forecast id, category, subject, issued at, inputs as of, input digest, point, interval, baseline, forecaster, money kind | `svc.obs.audit`, `svc.ai.agents` | [11](11-World-Models.md) |
| `evt.ai.forecast-scored.v1` | `svc.ai.evals` | forecast id, outcome, resolver, resolved at, score, baseline score, inside interval | `svc.know.graph`, `svc.res.lab`, `svc.fin.strategies` | [11](11-World-Models.md) |
| `evt.ai.handoff-recorded.v1` | `svc.ai.agents` | handoff id, from run, to role, question digest, capability subset, budget carved, deadline, outcome (accepted, refused and why, returned, timed out) | `svc.obs.audit` | [28](28-Agent-Orchestration.md) |
| `evt.ai.learning-change-closed.v1` | `svc.ai.evals` | change id, outcome (kept, reverted, refused), forward score against the frozen copy, replay score, authorizer | `svc.know.memory`, `svc.obs.audit`, `svc.acct.finops` | [32](32-Continuous-Learning.md) |
| `evt.ai.learning-change-proposed.v1` | `svc.ai.evals` | change id, kind (memory, calibration, weight, route, version), component, hypothesis id, evidence refs | `svc.risk.challenge`, `svc.obs.audit` | [32](32-Continuous-Learning.md) |
| `evt.ai.model-admitted.v1` | `svc.ai.evals` | model version id, kind, provider, pinned version, task classes, evaluation run id, terms review ref, owner, expiry | `svc.ai.gateway`, `svc.obs.audit` | [82](82-Model-Evolution.md) |
| `evt.ai.model-call-recorded.v1` | `svc.ai.gateway` | call id, task class, tier, model version id, effort, input, cached and output tokens as reported, cost, latency, data class, run or decision id, cache and batch flags | `svc.acct.finops`, `svc.ai.evals`, `svc.obs.audit` | [31](31-Model-Routing.md) |
| `evt.ai.model-call-refused.v1` | `svc.ai.gateway` | call id, party, task class, reason (exact work, data class, budget, no admitted model, timeout) | `svc.obs.audit`, `svc.ai.agents` | [31](31-Model-Routing.md) |
| `evt.ai.model-promoted.v1` | `svc.ai.evals` | model version id, task class, displaced version id, evaluation run id, shadow period, authorizer | `svc.ai.gateway`, `svc.obs.audit`, `svc.know.memory` | [82](82-Model-Evolution.md) |
| `evt.ai.model-retired.v1` | `svc.ai.evals` | model version id, reason, successor | `svc.ai.gateway`, `svc.obs.audit` | [82](82-Model-Evolution.md) |
| `evt.ai.panel-convened.v1` | `svc.ai.agents` | session id, question, members, model tier of each, dossier digest, budget | `svc.acct.finops`, `svc.obs.audit` | [13](13-Collective-Intelligence.md) |
| `evt.ai.panel-disagreed.v1` | `svc.ai.agents` | session id, spread, bar, crux, evidence requested | `svc.risk.challenge`, `svc.data.voi`, `svc.fin.portfolio` | [13](13-Collective-Intelligence.md) |
| `evt.ai.roster-changed.v1` | `svc.ai.agents` | role id, change (added, capability changed, ceiling changed, suspended, retired, review lapsed), manifest digest, approval id, roster size, cap | `svc.id.principals`, `svc.sec.authority`, `svc.obs.audit` | [27](27-Agent-Organization.md) |
| `evt.ai.routing-policy-changed.v1` | `svc.ai.gateway` | task class, old and new tier and effort, evidence run id, authorizer | `svc.obs.audit`, `svc.ai.evals` | [31](31-Model-Routing.md) |
| `evt.ctl.job-finished.v1` | `svc.ctl.scheduler` | job, period, outcome, dollars, minutes, release_id | `svc.acct.finops`, `svc.obs.slo` | [96](96-Improvement-Scheduler.md) |
| `evt.ctl.job-missed.v1` | `svc.ctl.scheduler` | job, period, reason, what was done | `svc.obs.slo`, the weekly letter | [96](96-Improvement-Scheduler.md) |
| `evt.ctl.notice-sent.v1` | `svc.ctl.scheduler` | notice id, kind, subject reference, channel, sent at | `svc.obs.audit`, `svc.obs.slo` | [95](95-Mobile-Command-Center.md) |
| `evt.ctl.phase-changed.v1` | `svc.ctl.scheduler` | phase, from, to, evidence refs, approval_id | `svc.eng.factory`, `svc.obs.audit` | [96](96-Improvement-Scheduler.md) |
| `evt.ctl.week-planned.v1` | `svc.ctl.scheduler` | week, items, ceiling, left out, approval_id | `svc.eng.factory`, `svc.obs.audit` | [96](96-Improvement-Scheduler.md) |
| `evt.data.candidate-assessed.v1` | `svc.data.catalog` | candidate id, requirement id, verdict (permitted, refused, dropped, redundant), reason, licence record digest | `svc.data.procure`, `svc.obs.audit` | [15](15-Data-Discovery.md) |
| `evt.data.classification-assigned.v1` | `svc.sec.guard` | object hash, class, basis (channel, declared source or content finding) | `svc.data.store`, `svc.ai.gateway` | [24](24-Data-Governance.md) |
| `evt.data.correction-recorded.v1` | `svc.data.quality` | dataset id, key, superseded row, new row, corrected at, decisions that cited the old row | The deciding services, `svc.data.voi` | [23](23-Data-Architecture.md) |
| `evt.data.decision-touched.v1` | `svc.data.voi` | decision id, source ids in its evidence, changed or not, method | `svc.acct.finops`, `svc.ai.evals` | [22](22-Value-of-Information.md) |
| `evt.data.document-extracted.v1` | `svc.data.documents` | object hash, kind, periods, fields with page, line and how each was read, arithmetic verdict, tier used | `svc.acq.diligence`, `svc.acq.valuation` | [50](50-Financial-Due-Diligence.md) |
| `evt.data.feed-health-changed.v1` | `svc.data.ingest` | feed id, from state, to state, failing check, evidence | `svc.data.catalog`, `svc.obs.slo`, `svc.eng.healing` | [21](21-Custom-Data-Feeds.md) |
| `evt.data.feed-repair-applied.v1` | `svc.data.ingest` | feed id, repair class, repairer, validator, harness report hash, way back | `svc.obs.audit`, `svc.data.voi` | [21](21-Custom-Data-Feeds.md) |
| `evt.data.layer-promoted.v1` | `svc.data.quality` | dataset id, layer, partition, manifest hash, row count, rule version | `svc.know.graph`, `svc.obs.slo`, consumers of the dataset | [23](23-Data-Architecture.md) |
| `evt.data.procurement-decided.v1` | `svc.data.procure` | case id, requirement id, from state, to state, reason, approval id where one was needed | `svc.data.catalog`, `svc.acct.finops`, `svc.obs.audit` | [16](16-Data-Procurement.md) |
| `evt.data.raw-received.v1` | `svc.data.ingest` | object hash, source id, form (held or reference), ingested at, classification, licence record digest | `svc.data.quality`, `svc.sec.guard` | [23](23-Data-Architecture.md) |
| `evt.data.record-quarantined.v1` | `svc.data.quality` | dataset id, layer, object hash, failing rule, reason | `svc.data.ingest`, `svc.sec.guard` | [23](23-Data-Architecture.md) |
| `evt.data.requirement-opened.v1` | `svc.data.procure` | requirement id, decision id, question, value estimate id, useful until | `svc.data.catalog`, `svc.data.voi` | [15](15-Data-Discovery.md) |
| `evt.data.retention-applied.v1` | `svc.data.quality` | rule id, objects deleted or archived, destruction record hash | `svc.data.store`, `svc.obs.audit` | [24](24-Data-Governance.md) |
| `evt.data.source-quarantined.v1` | `svc.sec.guard` | source id, reason, evidence, claims and decisions affected | `svc.data.catalog`, `svc.data.ingest`, `svc.know.memory` | [24](24-Data-Governance.md) |
| `evt.data.source-registered.v1` | `svc.data.catalog` | source id, case id, licence record digest, method, classification, review date | `svc.data.ingest`, `svc.data.voi` | [16](16-Data-Procurement.md) |
| `evt.data.source-retired.v1` | `svc.data.catalog` | source id, reason, what happens to held data | `svc.data.ingest`, `svc.data.store`, `svc.id.accounts` | [16](16-Data-Procurement.md) |
| `evt.data.voi-reviewed.v1` | `svc.data.voi` | source id, window, touched, changed, cost, verdict, next review date | `svc.data.procure`, `svc.data.catalog`, the weekly digest | [22](22-Value-of-Information.md) |
| `evt.eng.build-session-closed.v1` | `svc.eng.factory` | session id, story, tokens by kind, job-minutes, result (merged, handed over, abandoned) | `svc.acct.finops`, `svc.obs.slo` | [94](94-Development-Efficiency.md) |
| `evt.eng.capability-reviewed.v1` | `svc.eng.factory` | capability_id, day, used, predicted, observed, verdict | `svc.acct.finops`, `svc.ctl.command` | [74](74-Capability-Expansion.md) |
| `evt.eng.change-judged.v1` | `svc.eng.quality` | change_id, commit, attempt, verdict, reason class, record digest | `svc.eng.factory`, `svc.obs.audit` | [81](81-Autonomous-Testing.md) |
| `evt.eng.change-merged.v1` | `svc.eng.factory` | change_id, commit, class, judge_run_id, approval_id, merged_by | `svc.obs.audit` | [84](84-Autonomous-SDLC.md) |
| `evt.eng.change-requested.v1` | `svc.eng.factory` | change_id, source, class, level, prediction | `svc.ctl.scheduler` | [84](84-Autonomous-SDLC.md) |
| `evt.eng.class-tightened.v1` | `svc.eng.factory` | class, from, to, defect_ids | The approvals inbox, `svc.sec.authority` | [84](84-Autonomous-SDLC.md) |
| `evt.eng.core-change-refused.v1` | `svc.sec.authority` | request_ref, core_item, requester, reason | `svc.obs.audit`, `svc.ctl.command` | [75](75-Autonomous-Evolution.md) |
| `evt.eng.defect-closed.v1` | `svc.eng.factory` | defect_id, cause, escaped_from, test, commit | `svc.know.memory`, `svc.eng.quality` | [77](77-Autonomous-Bug-Repair.md) |
| `evt.eng.defect-recorded.v1` | `svc.eng.factory` | defect_id, source, harm, symptom digest, release_id | `svc.ctl.scheduler`, `svc.ctl.command` | [77](77-Autonomous-Bug-Repair.md) |
| `evt.eng.evolution-scored.v1` | `svc.eng.quality` | quarter, live_digest, frozen_digest, measures, verdict | `svc.ctl.command`, `svc.acct.finops` | [75](75-Autonomous-Evolution.md) |
| `evt.eng.feature-measured.v1` | `svc.eng.factory` | feature_id, day, used_days, predicted, observed, verdict | `svc.know.memory`, `svc.ctl.command` | [78](78-Autonomous-Feature-Development.md) |
| `evt.eng.fitness-breached.v1` | `svc.eng.factory` | function id, value, budget, the change that crossed it | The approvals inbox | [80](80-Architecture-Optimization.md) |
| `evt.eng.fitness-measured.v1` | `svc.eng.factory` | function id, value, budget, commit | `svc.obs.telemetry` | [80](80-Architecture-Optimization.md) |
| `evt.eng.gap-decided.v1` | `svc.eng.factory` | gap_id, answer, score, inputs_digest, reason | `svc.know.memory`, `svc.obs.audit` | [74](74-Capability-Expansion.md) |
| `evt.eng.gap-raised.v1` | `svc.eng.factory` | gap_id, target, source, evidence_ref, times_seen | `svc.ctl.scheduler` | [74](74-Capability-Expansion.md) |
| `evt.eng.healing-applied.v1` | `svc.eng.healing` | run_id, action, target, sign, check result, seconds | `svc.obs.slo`, `svc.obs.audit` | [83](83-Self-Healing.md) |
| `evt.eng.healing-refused.v1` | `svc.eng.healing` | sign, reason: none, two, undrilled, repeated or forbidden | `svc.eng.factory`, the digest | [83](83-Self-Healing.md) |
| `evt.eng.judge-examined.v1` | `svc.eng.quality` | window, planted, caught, good, wrongly refused, lower bound | `svc.eng.factory`, `svc.ctl.command` | [81](81-Autonomous-Testing.md) |
| `evt.eng.packet-issued.v1` | `svc.eng.factory` | packet_id, change_id, class, paths digest, budget, base commit | `svc.ctl.scheduler`, `svc.acct.finops` | [76](76-Autonomous-Engineering.md) |
| `evt.eng.release-completed.v1` | `svc.eng.factory` | release_id, digest, change_ids, differences seen in the dry run | `svc.obs.telemetry`, `svc.ctl.command` | [84](84-Autonomous-SDLC.md) |
| `evt.eng.release-rolled-back.v1` | `svc.eng.factory` | release_id, trigger, minutes to restore, defect_id | The approvals inbox, `svc.eng.healing` | [84](84-Autonomous-SDLC.md) |
| `evt.eng.repair-attempted.v1` | `svc.eng.factory` | defect_id, attempt, supposed cause, outcome, spend | `svc.acct.finops` | [77](77-Autonomous-Bug-Repair.md) |
| `evt.eng.slice-accepted.v1` | `svc.eng.factory` | slice_id, feature_id, release_id, spent, left of the cap | `svc.ctl.scheduler`, `svc.acct.finops` | [78](78-Autonomous-Feature-Development.md) |
| `evt.fin.attribution-computed.v1` | `svc.fin.portfolio` | book, period, total, components, residual | `svc.ai.evals`, `svc.fin.strategies` | [40](40-Portfolio-Management.md) |
| `evt.fin.execution-variance.v1` | `svc.fin.advisory` | request_id, expected, obtained, difference, statement_ref | `svc.sim.backtest`, `svc.ai.evals` | [43](43-Financial-Execution.md) |
| `evt.fin.paper-fill-recorded.v1` | `svc.fin.paper` | order_id, strategy_id, instrument, quantity, price, costs, money_kind | `svc.acct.ledger`, `svc.fin.portfolio` | [39](39-Paper-Trading.md) |
| `evt.fin.paper-reconciliation-break.v1` | `svc.fin.paper` | strategy_id, order_id, entry_record, drop_copy_record, difference | `svc.risk.market`, `svc.ctl.command` | [39](39-Paper-Trading.md) |
| `evt.fin.portfolio-proposed.v1` | `svc.fin.portfolio` | proposal_id, book, as_of, legs, cash_weight, turnover, cost, compromises, dull_alternatives | `svc.risk.market`, `svc.fin.paper` | [40](40-Portfolio-Management.md) |
| `evt.fin.portfolio-refused.v1` | `svc.fin.portfolio` | proposal_id, limit, observed, threshold | `svc.ctl.command` | [40](40-Portfolio-Management.md) |
| `evt.fin.shadow-signal-recorded.v1` | `svc.fin.paper` | strategy_id, instrument, direction, size, issued_at, reference_price | `svc.ai.evals` | [39](39-Paper-Trading.md) |
| `evt.fin.strategy-demoted.v1` | `svc.fin.strategies` | strategy_id, from, to, trigger, observed, threshold | `svc.fin.portfolio`, `svc.ctl.command` | [37](37-Strategy-Factory.md) |
| `evt.fin.strategy-registered.v1` | `svc.fin.strategies` | strategy_id, family, style, hypothesis_id, baseline, kill_conditions | `svc.ai.evals`, `svc.res.lab` | [37](37-Strategy-Factory.md) |
| `evt.fin.strategy-retired.v1` | `svc.fin.strategies` | strategy_id, reason, lifetime_trials, lesson_id | `svc.know.memory` | [37](37-Strategy-Factory.md) |
| `evt.fin.strategy-stage-changed.v1` | `svc.fin.strategies` | strategy_id, from, to, gate_outcome_digest, trials_lifetime, approvers | `svc.fin.portfolio`, `svc.risk.challenge`, `svc.ctl.command` | [37](37-Strategy-Factory.md) |
| `evt.fin.ticket-closed.v1` | `svc.fin.advisory` | ticket_id, outcome, reason | `svc.fin.strategies`, `svc.ctl.command` | [43](43-Financial-Execution.md) |
| `evt.fin.ticket-drafted.v1` | `svc.fin.advisory` | ticket_id, strategy_id, instrument, side, quantity, price_limit, expires_at, expected_cost, label | `svc.risk.challenge`, `svc.ctl.command` | [43](43-Financial-Execution.md) |
| `evt.fin.unplanned-act-found.v1` | `svc.fin.advisory` | statement_line_ref, amount, pool | `svc.risk.enterprise`, `svc.ctl.command` | [43](43-Financial-Execution.md) |
| `evt.gov.action-attested.v1` | `svc.sec.authority` | request id, what the owner did, when, evidence document hash | `svc.acct.ledger`, `svc.obs.audit` | [86](86-Autonomy-Authorization.md) |
| `evt.gov.action-decided.v1` | `svc.sec.authority` | request id, outcome, authorizer, approval id, reason | The author, `svc.obs.audit` | [86](86-Autonomy-Authorization.md) |
| `evt.gov.action-requested.v1` | `svc.sec.authority` | request id, class, level, author, parameters hash, amount, deadline | `svc.risk.challenge`, the approvals inbox | [86](86-Autonomy-Authorization.md) |
| `evt.gov.control-drifted.v1` | `svc.sec.policy` | control id, expected, observed, first seen, evidence hash | the approvals inbox, `svc.eng.healing`, `svc.obs.slo` | [89](89-Security-Architecture.md) |
| `evt.gov.egress-refused.v1` | `svc.sec.policy` | system user, run id, destination or port asked for, count in the window | `svc.eng.healing`, `svc.obs.slo` | [88](88-Network-Architecture.md) |
| `evt.gov.finding-expiring.v1` | `svc.sec.policy` | finding id, activity, days left, what stops when it ends | the approvals inbox | [90](90-Compliance-Governance.md) |
| `evt.gov.finding-recorded.v1` | `svc.sec.policy` | finding id, activity, place, verdict, conditions, end date, approval id | `svc.sec.authority`, `svc.obs.audit` | [90](90-Compliance-Governance.md) |
| `evt.gov.grant-changed.v1` | `svc.sec.authority` | principal, class, scope, budget, expiry, approval id | Every service that caches grants | [86](86-Autonomy-Authorization.md) |
| `evt.gov.stop-engaged.v1` | `svc.sec.authority` | who, why, scope | Every service | [86](86-Autonomy-Authorization.md) |
| `evt.gov.stop-released.v1` | `svc.sec.authority` | approval id, scope | Every service | [86](86-Autonomy-Authorization.md) |
| `evt.id.account-drift-found.v1` | `svc.id.accounts` | account id, what differs between registry, provider and statement, evidence | The approvals inbox, `svc.acct.finops` | [17](17-Account-Management.md) |
| `evt.id.account-required.v1` | `svc.id.accounts` | need id, provider, purpose, the decision or service that needs it, an existing account that may serve | `svc.data.procure`, the approvals inbox | [17](17-Account-Management.md) |
| `evt.id.account-state-changed.v1` | `svc.id.accounts` | account id, from state, to state, actor, request id or attestation, reason | `svc.id.secrets`, `svc.acct.finops`, `svc.obs.audit` | [17](17-Account-Management.md) |
| `evt.id.alias-changed.v1` | `svc.id.mail` | alias id, mailbox id, purpose, account id, change (recorded, paused, retired), attestation or request id | `svc.id.accounts`, `svc.obs.audit` | [18](18-Email-Management.md) |
| `evt.id.authentication-refused.v1` | `svc.id.principals` | principal claimed, method, reason class, count in the window, origin class | `svc.obs.audit`, the approvals inbox | [19](19-Identity-Architecture.md) |
| `evt.id.credential-expiring.v1` | `svc.id.secrets` | reference id, account id, expires at, rotation class | `svc.id.accounts`, the approvals inbox | [20](20-Secrets-Management.md) |
| `evt.id.credential-exposed.v1` | `svc.id.secrets` | reference id if known, where found, found by, action taken | The approvals inbox, `svc.obs.audit`, `svc.eng.healing` | [20](20-Secrets-Management.md) |
| `evt.id.credential-rotated.v1` | `svc.id.secrets` | reference id, account id, reason (schedule, expiry, incident), requested by, approval id where one was needed, old version disabled at | `svc.id.accounts`, `svc.data.ingest`, `svc.obs.audit` | [20](20-Secrets-Management.md) |
| `evt.id.credential-use-refused.v1` | `svc.id.secrets` | reference id, caller, destination asked, reason | `svc.obs.audit`, `svc.sec.guard` | [20](20-Secrets-Management.md) |
| `evt.id.mail-routed.v1` | `svc.id.mail` | message hash, alias id, received at, sender checks, route (feed, owner notice, held, quarantined), raw object hash | `svc.data.ingest`, `svc.sec.guard`, `svc.id.accounts` | [18](18-Email-Management.md) |
| `evt.id.mailbox-access-changed.v1` | `svc.id.mail` | mailbox id, from state, to state (reachable, refused, revoked), cause | `svc.data.ingest`, the approvals inbox | [18](18-Email-Management.md) |
| `evt.id.principal-changed.v1` | `svc.id.principals` | principal id, kind, change (registered, key enrolled, key revoked, suspended, reinstated, retired), key fingerprint where one applies, approval id | `svc.sec.authority`, `svc.sec.policy`, `svc.obs.audit` | [19](19-Identity-Architecture.md) |
| `evt.know.causal-claim-recorded.v1` | `svc.know.graph` | claim id, cause, effect, mechanism, unit, standing and the reason for it, strategy, estimate, standard error, sample size. Emitted again on every change of standing | `svc.res.lab`, `svc.risk.challenge`, `svc.fin.strategies` | [09](09-Causal-Intelligence.md) |
| `evt.know.entity-resolved.v1` | `svc.know.graph` | entity id, kind, decision (created, linked, held, merged, merge reversed), record source, identifiers matched, score, decided by | `svc.know.memory`, `svc.obs.audit` | [25](25-Knowledge-Graph.md) |
| `evt.know.lesson-changed.v1` | `svc.know.memory` | lesson id, state (candidate, lesson, superseded, expired, retracted), supporting episodes, independent sources, review date, authorizer | `svc.ai.evals`, `svc.risk.challenge`, `svc.obs.audit` | [26](26-Institutional-Memory.md) |
| `evt.know.memory-recorded.v1` | `svc.know.memory` | item id, kind, domain, case id, class, retention class, standing, source refs, occurred at, known at | `svc.obs.audit` | [26](26-Institutional-Memory.md) |
| `evt.know.memory-withdrawn.v1` | `svc.know.memory` | item ids, reason (source withdrawn, takedown, destruction, retraction), the decisions that read them | `svc.ai.evals`, `svc.obs.audit` | [26](26-Institutional-Memory.md) |
| `evt.know.ontology-changed.v1` | `svc.know.graph` | kind, family, version, change (added, retired), evaluation reference, authorizer | `svc.obs.audit` | [25](25-Knowledge-Graph.md) |
| `evt.know.relation-recorded.v1` | `svc.know.graph` | relation id, from, to, kind, valid interval, known at, standing, confidence, source ids. Emitted again on a retraction or a change of standing | `svc.sim.twin`, `svc.know.memory`, `svc.obs.audit` | [25](25-Knowledge-Graph.md) |
| `evt.obs.alert-raised.v1` | `svc.obs.slo` | alert id, kind (1 to 10), subject, first seen, runbook, action already taken | the approvals inbox, the notifier | [91](91-Observability-SRE.md) |
| `evt.obs.budget-spent.v1` | `svc.obs.slo` | objective id, window, budget used, last change released | `svc.eng.factory`, the digest | [91](91-Observability-SRE.md) |
| `evt.obs.environment-changed.v1` | `svc.obs.slo` | environment, from and to state (planned, up, degraded, unfunded, closing, closed), reason | `svc.ctl.command`, `svc.acct.finops` | [87](87-Cloud-Infrastructure.md) |
| `evt.obs.kpi-breached.v1` | `svc.obs.telemetry` | measure id, value, threshold, definition version, scenario ids it detects | The approvals inbox, `svc.eng.healing` | [98](98-Performance-Metrics.md) |
| `evt.obs.kpi-retired.v1` | `svc.obs.telemetry` | measure id, reason, last value | The command center | [98](98-Performance-Metrics.md) |
| `evt.ops.backup-completed.v1` | `svc.eng.healing` | backup id, data set, bytes, digest, chain head, copy number, nightly check result | `svc.obs.slo`, `svc.obs.audit` | [92](92-Disaster-Recovery.md) |
| `evt.ops.capital-call-recorded.v1` | `svc.ops.funds` | commitment id, notice reference, amount, due date, consequence | `svc.acct.capital`, `svc.risk.enterprise` | [66](66-Private-Equity-Fund-Investing.md) |
| `evt.ops.company-off-plan.v1` | `svc.ops.company` | company, measure, plan, actual, quarters under | `svc.ops.transformation`, `svc.acq.screening`, `svc.ctl.command` | [62](62-Portfolio-Company-Operations.md) |
| `evt.ops.company-report-issued.v1` | `svc.ops.company` | company, period, measures with sources, measures unknown | `svc.ctl.command`, `svc.risk.enterprise` | [62](62-Portfolio-Company-Operations.md) |
| `evt.ops.connection-changed.v1` | `svc.ops.company` | company, system kind, step, scope seen, granted or withdrawn | `svc.id.accounts`, `svc.obs.audit` | [62](62-Portfolio-Company-Operations.md) |
| `evt.ops.consolidation-completed.v1` | `svc.ops.holdco` | period, entities, eliminated_pairs, breaks, digest | `svc.ctl.command` | [67](67-Holding-Company-Management.md) |
| `evt.ops.exit-review-completed.v1` | `svc.ops.holdco` | review_id, entity, answer, value_low, value_high, net_low, net_high, next_review_on | `svc.acct.capital`, `svc.ctl.command` | [68](68-Exit-Strategies.md) |
| `evt.ops.exit-trigger-raised.v1` | `svc.ops.holdco` | entity, trigger, source_ref | `svc.ctl.command`, `svc.risk.enterprise` | [68](68-Exit-Strategies.md) |
| `evt.ops.experiment-closed.v1` | `svc.ops.ventures` | experiment_id, result, reached, number_observed, spent, owner_hours, cause_of_death | `svc.know.memory`, `svc.acct.capital` | [71](71-Revenue-Generation.md) |
| `evt.ops.experiment-opened.v1` | `svc.ops.ventures` | experiment_id, route, claim, number, reach_needed, cap, owner_hours_cap, ends_on, terms_hash | `svc.acct.finops`, `svc.ctl.command` | [71](71-Revenue-Generation.md) |
| `evt.ops.fund-evaluated.v1` | `svc.ops.funds` | evaluation id, fund id, eligibility state, net measures by case, routes compared, verdict | `svc.acct.capital`, `svc.risk.challenge` | [66](66-Private-Equity-Fund-Investing.md) |
| `evt.ops.improvement-plan-issued.v1` | `svc.ops.transformation` | subject, plan id, counts by class, none found, digest; no amount | `svc.acq.pipeline`, `svc.risk.challenge` | [60](60-Business-Transformation.md) |
| `evt.ops.incident-closed.v1` | `svc.obs.telemetry` | incident id, recovery steps, duration, lesson id, test added | `svc.know.memory` | [97](97-Failure-Scenarios.md) |
| `evt.ops.incident-opened.v1` | `svc.obs.telemetry` | incident id, scenario id, detection measure, severity, automated response taken | The approvals inbox, `svc.eng.healing` | [97](97-Failure-Scenarios.md) |
| `evt.ops.initiative-stage-changed.v1` | `svc.ops.transformation` | initiative id, from, to, reason, approval id | `svc.ops.company`, `svc.ctl.command` | [60](60-Business-Transformation.md) |
| `evt.ops.initiative-verified.v1` | `svc.ops.transformation` | initiative id, measure, baseline, observed, cost, measured by, kept or undone | `svc.acct.capital`, `svc.know.memory` | [60](60-Business-Transformation.md) |
| `evt.ops.plan-gate-evaluated.v1` | `svc.ops.company` | plan id, gate, green, red or waived, items missing | `svc.risk.enterprise`, `svc.ops.transformation`, `svc.ctl.command` | [61](61-Post-Acquisition-Planning.md) |
| `evt.ops.plan-issued.v1` | `svc.ops.company` | plan id, deal, version, item count, hours needed, hours available | `svc.acq.pipeline`, `svc.ctl.command` | [61](61-Post-Acquisition-Planning.md) |
| `evt.ops.plan-item-changed.v1` | `svc.ops.company` | item id, from, to, evidence reference, recorded by | `svc.ctl.command` | [61](61-Post-Acquisition-Planning.md) |
| `evt.ops.restore-failed.v1` | `svc.eng.healing` | backup id, kind of test, step that failed, last good backup | the approvals inbox, `svc.obs.slo` | [92](92-Disaster-Recovery.md) |
| `evt.ops.scaling-readiness-assessed.v1` | `svc.ops.transformation` | company id, tests passed and failed, evidence references, constraint named, lever proposed | `svc.acct.capital`, `svc.ctl.command` | [63](63-Business-Scaling.md) |
| `evt.ops.structure-changed.v1` | `svc.ops.holdco` | link or promise id, kind, from, to, amount, effective_on, document_hash | `svc.risk.enterprise`, `svc.obs.audit` | [67](67-Holding-Company-Management.md) |
| `evt.ops.synergy-decided.v1` | `svc.ops.transformation` | synergy id, key, counted or struck, amount, reason, measured by | `svc.risk.challenge`, `svc.ops.holdco` | [64](64-Mergers-and-Acquisitions.md) |
| `evt.ops.venture-assessed.v1` | `svc.ops.ventures` | venture_id, kind, answer, comparison rows, evidence classes, reason | `svc.acct.capital`, `svc.risk.challenge` | [70](70-Business-Creation.md) |
| `evt.ops.venture-closed.v1` | `svc.ops.ventures` | venture_id, cause_of_death, what_would_revive_it, spent, owner_hours | `svc.know.memory` | [70](70-Business-Creation.md) |
| `evt.res.advisory-matched.v1` | `svc.res.radar` | advisory_id, package, version, scope, severity, repair_version | `svc.eng.healing`, `svc.ctl.command` | [79](79-Technology-Intelligence.md) |
| `evt.res.experiment-concluded.v1` | `svc.res.lab` | experiment id, verdict, effect and interval, baseline result, lifetime trials, evidence digests, replication id | `svc.ai.evals`, `svc.know.memory`, `svc.fin.strategies` | [33](33-Scientific-Discovery.md) |
| `evt.res.experiment-registered.v1` | `svc.res.lab` | experiment id, hypothesis id, primary measure, baseline, sample rule, stopping rule, data cut-off, trial sequence | `svc.obs.audit`, `svc.risk.challenge` | [33](33-Scientific-Discovery.md) |
| `evt.res.hypothesis-registered.v1` | `svc.res.lab` | hypothesis id, family, statement, falsifier, source (gap, person, generator), screening result | `svc.know.memory`, `svc.obs.audit` | [33](33-Scientific-Discovery.md) |
| `evt.res.quantum-entry-test-decided.v1` | `svc.qnt.lab` | quarter, workload, the four condition results, decision, decided by | `svc.obs.audit`, `svc.ctl.command` | [36](36-Quantum-Architecture.md) |
| `evt.res.quantum-run-recorded.v1` | `svc.qnt.lab` | run id, experiment id, workload, instance digest and size, solver kind, provider kind (simulated or hardware), baseline value, candidate value, margin, verdict, cost, wall time | `svc.res.lab`, `svc.obs.audit`, `svc.acct.finops` | [36](36-Quantum-Architecture.md) |
| `evt.res.radar-moved.v1` | `svc.res.radar` | item_id, from_state, to_state, reason, evidence_ref | `svc.know.memory`, `svc.ctl.command` | [79](79-Technology-Intelligence.md) |
| `evt.res.refutation-run-recorded.v1` | `svc.res.lab` | claim id, test, seed, estimate before and after, passed or failed, trial id | `svc.know.graph`, which lowers the standing on a failure | [09](09-Causal-Intelligence.md) |
| `evt.res.sandbox-run-completed.v1` | `svc.res.sandbox` | run id, experiment id, code commit, lockfile digest, dataset digests, seed, exit status, manifest digest, processor time | `svc.res.lab`, `svc.acct.finops` | [33](33-Scientific-Discovery.md) |
| `evt.res.scenario-signpost-crossed.v1` | `svc.res.lab` | plan id, signpost, observed value, source, scenario indicated | `svc.ctl.command`, `svc.ops.company` | [12](12-Strategic-Intelligence.md) |
| `evt.res.technology-trial-concluded.v1` | `svc.res.radar` | trial_id, item_id, measure, baseline, result, spend, recommendation | `svc.acct.finops`, `svc.know.memory` | [79](79-Technology-Intelligence.md) |
| `evt.risk.challenge-recorded.v1` | `svc.risk.challenge` | request id, findings with severity and evidence links, alternatives considered | `svc.sec.authority`, the approvals inbox | [85](85-Independent-Challenge.md) |
| `evt.risk.challenge-scored.v1` | `svc.risk.challenge` | finding id, verdict against the outcome | `svc.ai.evals` | [85](85-Independent-Challenge.md) |
| `evt.risk.covenant-headroom.v1` | `svc.risk.enterprise` | entity, covenant_ref, headroom, trend, next_test_date | `svc.acct.capital`, `svc.ctl.command` | [42](42-Financial-Risk.md) |
| `evt.risk.limit-changed.v1` | `svc.risk.enterprise` | limit_id, old, new, direction, approval_id | `svc.obs.audit`, `svc.ctl.command` | [42](42-Financial-Risk.md) |
| `evt.risk.limit-refused.v1` | `svc.risk.enterprise`, `svc.risk.market` | request_ref, limit_id, value, threshold, missing_input | `svc.acct.capital`, `svc.ctl.command`, `svc.know.memory` | [42](42-Financial-Risk.md) |
| `evt.risk.stress-completed.v1` | `svc.risk.enterprise` | run_id, scenarios, worst_scenario, limits_breached | `svc.risk.challenge`, `svc.ctl.command` | [42](42-Financial-Risk.md) |
| `evt.sim.backtest-completed.v1` | `svc.sim.backtest` | run_id, strategy_id, family, input_digests, result_digest, net_return, baseline_return, trials_lifetime | `svc.fin.strategies`, `svc.ai.evals` | [38](38-Backtesting.md) |
| `evt.sim.bias-check-failed.v1` | `svc.sim.backtest` | run_id, check, detail | `svc.fin.strategies`, `svc.risk.challenge` | [38](38-Backtesting.md) |
| `evt.sim.run-completed.v1` | `svc.sim.twin` | run id, twin id and version, scenario ids, method, seed, paths, measure with interval and standard error, top assumptions by sensitivity | `svc.acq.valuation`, `svc.acq.financing`, `svc.risk.enterprise`, `svc.ai.evals` | [34](34-Digital-Twins.md) |
| `evt.sim.twin-calibrated.v1` | `svc.sim.twin` | twin id, target kind, subject ref, data digests, reconciliation error, assumptions version, checked by | `svc.acq.valuation`, `svc.obs.audit` | [34](34-Digital-Twins.md) |

208 rows, harvested from 84 documents.
<!-- events:end -->

## 5. Brief coverage

| The brief asks for | Where |
|---|---|
| Event schemas | Section 3.1 and the index in section 4 |
| Event-driven architecture, evaluated | Kept as events on an outbox; a broker deferred: verdicts in [100](100-Technology-Selection.md) |
| Failure handling | Section 3.2 and 3.4 |
| Auditability | The hash-chained log; [91](91-Observability-SRE.md) |

## 6. Controls and authorization

| Act | Level |
|---|---|
| Emit an event the service owns | L2, inside the transaction that changes its state |
| Add an event or a field | L3, through the gates, declared in the owning document first |
| Retire an event; change retention | L4 |
| Edit or delete a sealed record | Not possible by design; an attempt is a security incident |

Classification travels with the event. A consumer without clearance for
the classification of the record an event points to receives the event
and is refused the record.

## 7. Cost and value

Storage only: one row per event and one log record. No per-message
service fee exists in Version A because no message service exists. The
value is that every figure on every dashboard can be traced to the
events that produced it.

## 8. Validation

- `an_event_without_both_times_is_refused`,
  `a_state_change_and_its_event_commit_or_fail_together`,
  `a_redelivered_event_changes_nothing_the_second_time`,
  `a_consumer_refuses_a_schema_version_it_does_not_know`,
  `the_log_detects_a_record_altered_after_sealing`.
- Mutation: write the outbox row outside the transaction and confirm the
  atomicity test fails.
- `bp4.py check --only contracts` for the index itself.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| The outbox grows unbounded | Disk and slow reads | Delivered rows are deleted after the log seals them; backlog is alerted |
| A consumer acts twice | Double effect | Duplicate removal by `event_id`, tested |
| An event carries confidential content | Leak through logs | A classification check at write; a test that scans payload definitions |
| Two documents declare one event | Two meanings | The contracts gate |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-57 | Is the hash-chained log written by the relay, or is the outbox itself chained inside PostgreSQL and exported? One chain, not two | An ADR | Phase 1 |
| Q-58 | How long are delivered events kept in the database before only the sealed log holds them? | Engineering, with a measured size | Phase 2 |
