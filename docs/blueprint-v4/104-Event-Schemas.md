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
  dormant ([106](106-Repository-Structure.md)).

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
    R->>L: append; record hash links to the previous record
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
| `evt.acct.hurdle-updated.v1` | `svc.acct.capital` | rate, source, read date, after-tax rate | Every engine that proposes a use of capital | [73](73-Opportunity-Cost.md) |
| `evt.acct.pool-floor-breached.v1` | `svc.acct.capital` | pool, balance, floor, cause | `svc.risk.enterprise`, the approvals inbox | [72](72-Enterprise-Capital-Allocation.md) |
| `evt.acct.renewal-due.v1` | `svc.acct.finops` | account id, amount, renewal date, decisions the source changed in the period | `svc.data.voi`, the approvals inbox | [93](93-FinOps.md) |
| `evt.acct.transfer-recorded.v1` | `svc.acct.capital` | transfer id, pools, amount, approval id, ledger entry ids | `svc.risk.enterprise`, the command center | [72](72-Enterprise-Capital-Allocation.md) |
| `evt.acq.adjustment-decided.v1` | `svc.acq.valuation` | deal id, adjustment id, accepted or excluded, document reference, amount | `svc.acq.pipeline` | [49](49-Business-Valuation.md) |
| `evt.acq.candidate-identified.v1` | `svc.acq.sourcing` | candidate id, company id, signals with sources, label | `svc.acq.screening` | [48](48-Business-Discovery.md) |
| `evt.acq.contact-attested.v1` | `svc.acq.relationships` | counterparty id, deal id, date, channel, summary, attested by | `svc.acq.pipeline` | [47](47-Deal-Origination.md) |
| `evt.acq.deal-reopened.v1` | `svc.acq.pipeline` | deal id, the dead reason, what changed | The command center | [46](46-Business-Acquisition-Engine.md) |
| `evt.acq.deal-screened.v1` | `svc.acq.screening` | deal id, screen results, verdict, profile | `svc.acq.pipeline` | [46](46-Business-Acquisition-Engine.md) |
| `evt.acq.deal-stage-changed.v1` | `svc.acq.pipeline` | deal id, from, to, reason, evidence links, actor | The command center, `svc.acct.finops` | [45](45-Private-Equity-Architecture.md) |
| `evt.acq.listing-changed.v1` | `svc.acq.sourcing` | listing id, field, old, new | `svc.acq.pipeline` | [48](48-Business-Discovery.md) |
| `evt.acq.listing-received.v1` | `svc.acq.sourcing` | listing id, channel, raw object reference, parsed fields with confidence, company id if resolved | `svc.acq.screening` | [48](48-Business-Discovery.md) |
| `evt.acq.memo-issued.v1` | `svc.acq.pipeline` | deal id, memo id, recommendation, the seventeen answers with evidence classes | `svc.risk.challenge`, the approvals inbox | [45](45-Private-Equity-Architecture.md) |
| `evt.acq.outreach-drafted.v1` | `svc.acq.relationships` | draft id, counterparty id, kind, facts relied on | The approvals inbox | [47](47-Deal-Origination.md) |
| `evt.acq.rule-reread.v1` | `svc.acq.financing` | rule id, source, read date, changed or unchanged | `svc.acq.pipeline` | [55](55-Acquisition-Financing.md) |
| `evt.acq.structure-evaluated.v1` | `svc.acq.financing` | deal id, structure id, the computed quantities, pass or reject with reason, rule versions used | `svc.acq.pipeline`, `svc.risk.challenge` | [55](55-Acquisition-Financing.md) |
| `evt.acq.thesis-updated.v1` | `svc.acq.sourcing` | thesis id, version, change, reason, next review | `svc.acq.screening`, the command center | [47](47-Deal-Origination.md) |
| `evt.acq.valuation-computed.v1` | `svc.acq.valuation` | deal id, valuation id, methods run, the range, governing price, weakest provenance, comparables read dates | `svc.acq.financing`, `svc.acq.pipeline` | [49](49-Business-Valuation.md) |
| `evt.ai.abstention-recorded.v1` | `svc.ai.evals` | forecast or decision id, reason, evidence that would end it | `svc.data.voi`, `svc.res.lab` | [08](08-Metacognition.md) |
| `evt.ai.calibration-updated.v1` | `svc.ai.evals` | category, horizon, component, resolved count, coverage, score, baseline score, standard error, weight, drift flag | `svc.ai.agents`, `svc.fin.portfolio`, `svc.risk.enterprise` | [08](08-Metacognition.md) |
| `evt.ai.counterfactual-scored.v1` | `svc.ai.evals` | decision id, alternative, kind, fixed at, settled at, outcome typed as simulated, regret, sample size, trial id | `svc.risk.challenge`, `svc.res.lab` | [10](10-Counterfactual-Intelligence.md) |
| `evt.ai.decision-recorded.v1` | `svc.ai.evals` | decision id, class, terminal state, evidence refs, options, chosen option, forecast ids, challenge id, request id, size, money kind, versions | `svc.obs.audit`, `svc.sim.twin`, `svc.acct.finops` | [29](29-Decision-Intelligence.md) |
| `evt.ai.decision-replayed.v1` | `svc.ai.evals` | decision id, build, result, first divergence, parts re-read | `svc.obs.audit`, `svc.eng.quality` | [10](10-Counterfactual-Intelligence.md) |
| `evt.ai.decision-scored.v1` | `svc.ai.evals` | decision id, forecast scores, counterfactual ids, findings confirmed and refuted | `svc.risk.challenge`, `svc.ai.agents`, `svc.res.lab` | [29](29-Decision-Intelligence.md) |
| `evt.ai.forecast-issued.v1` | `svc.ai.evals` | forecast id, category, subject, issued at, inputs as of, input digest, point, interval, baseline, forecaster, money kind | `svc.obs.audit`, `svc.ai.agents` | [11](11-World-Models.md) |
| `evt.ai.forecast-scored.v1` | `svc.ai.evals` | forecast id, outcome, resolver, resolved at, score, baseline score, inside interval | `svc.know.graph`, `svc.res.lab`, `svc.fin.strategies` | [11](11-World-Models.md) |
| `evt.ai.panel-convened.v1` | `svc.ai.agents` | session id, question, members, model tier of each, dossier digest, budget | `svc.acct.finops`, `svc.obs.audit` | [13](13-Collective-Intelligence.md) |
| `evt.ai.panel-disagreed.v1` | `svc.ai.agents` | session id, spread, bar, crux, evidence requested | `svc.risk.challenge`, `svc.data.voi`, `svc.fin.portfolio` | [13](13-Collective-Intelligence.md) |
| `evt.data.candidate-assessed.v1` | `svc.data.catalog` | candidate id, requirement id, verdict (permitted, refused, dropped, redundant), reason, licence record digest | `svc.data.procure`, `svc.obs.audit` | [15](15-Data-Discovery.md) |
| `evt.data.classification-assigned.v1` | `svc.sec.guard` | object hash, class, basis (channel, declared source or content finding) | `svc.data.store`, `svc.ai.gateway` | [24](24-Data-Governance.md) |
| `evt.data.correction-recorded.v1` | `svc.data.quality` | dataset id, key, superseded row, new row, corrected at, decisions that cited the old row | The deciding services, `svc.data.voi` | [23](23-Data-Architecture.md) |
| `evt.data.decision-touched.v1` | `svc.data.voi` | decision id, source ids in its evidence, changed or not, method | `svc.acct.finops`, `svc.ai.evals` | [22](22-Value-of-Information.md) |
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
| `evt.eng.fitness-breached.v1` | `svc.eng.factory` | function id, value, budget, the change that crossed it | The approvals inbox | [80](80-Architecture-Optimization.md) |
| `evt.eng.fitness-measured.v1` | `svc.eng.factory` | function id, value, budget, commit | `svc.obs.telemetry` | [80](80-Architecture-Optimization.md) |
| `evt.gov.action-attested.v1` | `svc.sec.authority` | request id, what the owner did, when, evidence document hash | `svc.acct.ledger`, `svc.obs.audit` | [86](86-Autonomy-Authorization.md) |
| `evt.gov.action-decided.v1` | `svc.sec.authority` | request id, outcome, authorizer, approval id, reason | The author, `svc.obs.audit` | [86](86-Autonomy-Authorization.md) |
| `evt.gov.action-requested.v1` | `svc.sec.authority` | request id, class, level, author, parameters hash, amount, deadline | `svc.risk.challenge`, the approvals inbox | [86](86-Autonomy-Authorization.md) |
| `evt.gov.grant-changed.v1` | `svc.sec.authority` | principal, class, scope, budget, expiry, approval id | Every service that caches grants | [86](86-Autonomy-Authorization.md) |
| `evt.gov.stop-engaged.v1` | `svc.sec.authority` | who, why, scope | Every service | [86](86-Autonomy-Authorization.md) |
| `evt.gov.stop-released.v1` | `svc.sec.authority` | approval id, scope | Every service | [86](86-Autonomy-Authorization.md) |
| `evt.know.causal-claim-recorded.v1` | `svc.know.graph` | claim id, cause, effect, mechanism, unit, standing and the reason for it, strategy, estimate, standard error, sample size. Emitted again on every change of standing | `svc.res.lab`, `svc.risk.challenge`, `svc.fin.strategies` | [09](09-Causal-Intelligence.md) |
| `evt.obs.kpi-breached.v1` | `svc.obs.telemetry` | measure id, value, threshold, definition version, scenario ids it detects | The approvals inbox, `svc.eng.healing` | [98](98-Performance-Metrics.md) |
| `evt.obs.kpi-retired.v1` | `svc.obs.telemetry` | measure id, reason, last value | The command center | [98](98-Performance-Metrics.md) |
| `evt.ops.incident-closed.v1` | `svc.obs.telemetry` | incident id, recovery steps, duration, lesson id, test added | `svc.know.memory` | [97](97-Failure-Scenarios.md) |
| `evt.ops.incident-opened.v1` | `svc.obs.telemetry` | incident id, scenario id, detection measure, severity, automated response taken | The approvals inbox, `svc.eng.healing` | [97](97-Failure-Scenarios.md) |
| `evt.res.refutation-run-recorded.v1` | `svc.res.lab` | claim id, test, seed, estimate before and after, passed or failed, trial id | `svc.know.graph`, which lowers the standing on a failure | [09](09-Causal-Intelligence.md) |
| `evt.res.scenario-signpost-crossed.v1` | `svc.res.lab` | plan id, signpost, observed value, source, scenario indicated | `svc.ctl.command`, `svc.ops.company` | [12](12-Strategic-Intelligence.md) |
| `evt.risk.challenge-recorded.v1` | `svc.risk.challenge` | request id, findings with severity and evidence links, alternatives considered | `svc.sec.authority`, the approvals inbox | [85](85-Independent-Challenge.md) |
| `evt.risk.challenge-scored.v1` | `svc.risk.challenge` | finding id, verdict against the outcome | `svc.ai.evals` | [85](85-Independent-Challenge.md) |

65 rows, harvested from 27 documents.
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
