# 23 — Data Architecture

Where data lives, how it moves through nine layers, and how four times keep
the future out of research. Classification, lineage, licences and retention
periods are in [24](24-Data-Governance.md); feeds are in
[21](21-Custom-Data-Feeds.md); the table index is
[105](105-Database-Design.md); recovery objectives are in
[92](92-Disaster-Recovery.md).

## 1. Verdict

- **The workspace has its own storage engine and no relational store, and its
  accepted records refuse one.** `qip-storage` holds an embedded crash-safe
  engine, file and bucket adapters and a write-once lake. ADR 0707, accepted
  on 2026-11-16, records that "ADR 0113 refuses AlloyDB, and no Postgres wire
  client is admitted". `BP4-D08` therefore cannot be adopted by writing code.
  It needs an ADR that supersedes that clause by name, states a measured need
  and a monthly ceiling, and admits a client crate under ADR 0109 (`Q-134`).
  Priority `P0`: every new domain waits on it.
- **Version A is four things**: PostgreSQL as the system of record for the
  new domains, object storage for the immutable raw layer and backups, Parquet
  for every layer after raw, DuckDB for analytics. The verdicts are those of
  [100](100-Technology-Selection.md). No broker, stream processor, warehouse,
  table format or cache.
- **Time discipline is the strongest data asset in the repository: `KEEP`.**
  Every record already carries when it was true and when it could first have
  been known. This design adds a stored publication time and a correction
  row; nothing else changes.
- **Nine layers are nine promotion rules, not nine stores.** In Version A
  five carry data for the new domains: RAW, VALIDATED, STANDARDIZED, ENRICHED
  and DECISION READY. FEATURE READY and MODEL READY stay empty until
  something is trained. Class `IMPROVE` for `svc.data.store` and
  `svc.data.quality`; priority `P1`.
- **Do not build**: a log cluster, a stream processor, a lakehouse, a cache
  or a catalogue platform in Version A; new domains on the embedded engine;
  the distributed ledger database before Version C.

## 2. What exists today

Paths are under `backend/crates/` unless they start elsewhere.

| Thing | Path | State | Note |
|---|---|---|---|
| Embedded storage engine | `libs/qip-storage` (`engine::DurableStore`) | IMPLEMENTED, TESTED | Write-ahead log, checkpoints, atomic multi-key transactions, checksums, crash recovery; one node |
| Blob stores | `libs/qip-storage/src/blob.rs`, `gcp` | IMPLEMENTED, TESTED | Memory, file and bucket adapters; create-if-absent is atomic; the bucket adapter never falls back to local disk |
| Relational store | `libs/qip-storage/src/lib.rs`, `provider.rs` | Absent, by decision | "their obstacle is a protocol this workspace has decided not to implement". The refusal text ends "or add a PostgreSQL driver deliberately" |
| The records that refuse it | ADR 0113; ADR 0707 decision 3 | Accepted | It "reopens only through an ADR that supersedes ADR 0113's AlloyDB clause", with "a measured need" and "a monthly ceiling". The cloud blueprint itself asks for this kind of store for operational records that are "not financial truth" (section 9) |
| Ledger table on a distributed database | `libs/qip-storage` (`gcp::spanner`), `apps/qip-ledgerd/tests/spanner.rs` | IMPLEMENTED, TESTED against an in-process double | One two-column table over REST. The test file says the double does not prove "that Google answers the way it does". ADR 0758, to deploy it on dev, is Proposed |
| Tick and internal lake | `libs/qip-storage/src/lake.rs`, `lake_history.rs` | IMPLEMENTED, TESTED | Sealed, partitioned, checksummed, write-once; manifest-pinned replay. "There is no variant for a world-source document, so one cannot be written" |
| Event envelope, hash-chained log, retention classes | `libs/qip-events` | IMPLEMENTED, TESTED | `occurred_at`, `recorded_at`; nine retention classes |
| Stream envelope and processing | `services/qip-streaming/src/processing.rs`, `schema.rs` | IMPLEMENTED, TESTED | Eight ordered steps; a key that returns different bytes is a correction; a newer body schema is refused |
| Six data ports | `services/qip-mesh` | IMPLEMENTED, TESTED on memory and file adapters | "Every read takes an as-of". Managed targets are declared and return Unavailable |
| Point-in-time types | `libs/qip-contracts/src/time.rs`, `libs/qip-compliance/src/pit.rs` | IMPLEMENTED, TESTED | `was_known_by` is "The only correct predicate for a point-in-time read"; a leakage detector |
| Knowable time in the connector kit | `services/qip-market-ingestion/src/connector/envelope.rs` | IMPLEMENTED, TESTED | Event, ingest and knowable time; a record is withheld until knowable |
| Revisions of documents | `services/qip-market-ingestion/src/narrative.rs`; `services/qip-data-finder/src/reference.rs`, `refetch.rs` | IMPLEMENTED, TESTED | A document states original or revision; revised extents are caught hash to hash. No correction instant; a silent in-place revision cannot be seen |
| World documents are not copied | ADR 0180 decision 4; ADR 0416 | Accepted | "no store keeps the body"; a capture "carries the payload's hash and never its bytes" |
| Entity resolution; feature store; feature graph | `services/qip-entity-resolution`, `services/qip-world-model/src/features.rs`, `edge/qip-feature-dag` | IMPLEMENTED, TESTED | An ambiguous link is held, not guessed; every feature value carries both times |
| Managed stores | `infrastructure/terraform/modules/data/main.tf` | Declared, gated off | Every environment sets the relational, wide-column, cache, distributed-database and bucket switches false; the warehouse is on in dev only [V] |
| Parquet, DuckDB, a PostgreSQL client | `scripts/dependency-allowlist.txt` | Absent | No line for any of them [V] |
| A transactional event outbox; change capture | — | Absent | Two things carry the name: a drafts outbox on the hash-chained log in `qip-agency` and a bounded queue of desk outcomes in `qip-kernel`. Neither commits an event with a database row, and no search finds change capture [V] |

## 3. Design

### 3.1 Version A

```mermaid
flowchart TB
    INT["Intake: connectors, alert mail, documents"] --> RAW
    subgraph OBJ["Object storage"]
        RAW["RAW: write-once, keyed by content hash"]
        ARC["ARCHIVED: locked retention"]
        BK["Encrypted database backups"]
    end
    subgraph PQ["Parquet files, one manifest row per partition"]
        VAL["VALIDATED"]
        STD["STANDARDIZED"]
        ENR["ENRICHED"]
        FEA["FEATURE READY"]
        MOD["MODEL READY"]
        HIS["HISTORICAL"]
    end
    subgraph PG["PostgreSQL: system of record for the new domains"]
        MAN["Manifests, lineage, quarantine, outbox"]
        DEC["DECISION READY: evidence packs"]
    end
    RAW --> VAL
    VAL --> STD
    STD --> ENR
    ENR --> FEA
    FEA --> MOD
    ENR --> DEC
    STD -->|"a superseded version"| HIS
    HIS --> ARC
    VAL -.->|"fails a check"| QR["Quarantine, with a reason"]
    DUCK["DuckDB: analytics from a job or the sandbox"] -->|"reads"| PQ
    PG --> BK
```

A partition becomes visible when its manifest row commits, and not before. An
event and the row it describes commit together through the outbox
(`BP4-D19`). The embedded engine keeps serving the existing paper cycle;
nothing new is written to it ([05](05-Target-Architecture.md)).

### 3.2 The nine layers

Promotion is done by `svc.data.quality` at `L3`. No layer is written by the
service that will read it for a decision. `svc.data.store` takes no action of
its own above `L1` ([102](102-Service-Catalog.md)): it holds what an
authorized caller writes and serves point-in-time reads.

| Layer | Holds | Store | Rule for entering | Who may write | Retention |
|---|---|---|---|---|---|
| RAW | The bytes as received, or a reference to them | Object storage, write-once; one row per object | Arrived on a channel its licence record permits; hash computed; classified ([24](24-Data-Governance.md)) | `svc.data.ingest` only | Held object: while any decision or frozen set cites it, then by class. Reference: the manifest is kept, the bytes never were |
| VALIDATED | Records that parse and match the declared schema | Parquet | Schema, required fields, types, ranges; not a duplicate. Failures are quarantined with a reason | `svc.data.quality` | Rebuildable where the raw object is held: current and previous build. Otherwise it is the earliest kept form, bounded per series |
| STANDARDIZED | One unit, currency, time zone and identifier scheme; the four times set | Parquet | Every row has its times and `known_at`; the original value is kept beside the converted one | `svc.data.quality` | As above |
| ENRICHED | Entities resolved; reference data joined; extracted values with citations | Parquet; links in PostgreSQL | Every link decided or held as ambiguous; every extracted value cites a page or span | `svc.data.quality`, with links from `svc.know.graph` | As above |
| FEATURE READY | Features keyed by entity and `known_at` | Parquet | Computed only from rows known earlier; the leakage check passes | `svc.data.quality`, from reviewed definitions | A bounded window per series |
| MODEL READY | A frozen training or evaluation set and its split | Parquet and a manifest hash | Split by time; labels embargoed by their horizon; manifest recorded | `svc.data.quality`, at the request of `svc.res.lab` or `svc.ai.evals` | While a model version or a result cites it |
| DECISION READY | The evidence pack of one decision | PostgreSQL rows pointing at Parquet and RAW | Lineage complete to RAW; the licence permits this use; fresh within its stated age; the reader's class allows it | `svc.data.quality`, at the request of the deciding service | Permanent, with the decision |
| HISTORICAL | Superseded versions and values as first published | Parquet, append-only | A correction or restatement arrived; the old version moves here | `svc.data.quality` | Bounded per series; a version a decision cited is permanent |
| ARCHIVED | Cold copies that a retention rule still requires | Object storage, archive class, locked where it is audit evidence | The rule fires and a restore test passes before the hot copy goes | `svc.data.quality`, by an approved retention rule | To the rule's end date, then deleted with a record |

RAW has two forms because the repository's accepted rule is that a world
document's body is re-fetched and never copied. A **held** object is content
that cannot be fetched again and that the platform has a right to keep: mail
delivered to the owner's mailbox, a document the owner supplies, an export of
an owned company's books. A **reference** is everything a publisher keeps
available: locator, retrieval time, content hash, licence snapshot. Blueprint
v14.0 section 51.3 would also hold public content that supported a decision;
that conflicts with ADR 0180 and ADR 0416 and is `Q-136`.

### 3.3 The four times

The repository's rule today is bitemporal: every record keeps the instant a
thing was true and the instant it became knowable. The brief's four times map
onto those two as follows, and exactly two things are added.

| Time | Meaning | In the repository today | Added |
|---|---|---|---|
| Event time | When the fact was true | `occurred_at`, `valid_at`, the envelope's event time | Nothing |
| Publication time | When the publisher made it public | Derived, not stored: event time plus the manifest's `publication_delay_ms`; for a document, its filing or release instant | A stored `published_at` with its basis: stated by the publisher, derived from the delay, or unknown |
| Ingestion time | When the platform received it | `recorded_at`, the envelope's ingest time, `retrieved_at` | Nothing |
| Correction time | When a later version replaced an earlier one | Flags (`is_revision`, `is_restatement`, `derived_from`) and hash comparison; no instant | `corrected_at` and `supersedes`: a correction is a new row, never an update |

`known_at` stays the one predicate every read uses. It is set by rule:

1. First-published value with a stated publication instant: `published_at`.
2. Publication derived from the manifest delay: event time plus the delay,
   which is today's rule.
3. A correction: `corrected_at`, or ingestion time if the publisher gives
   none.
4. A backfilled value from a source that serves only its latest version:
   ingestion time, never earlier.
5. Publication unknown: ingestion time.

### 3.4 Keeping the future out

- Every read names an as-of. There is no "latest" on a research path.
- A frozen set is pinned by its manifest hash; re-reading it later returns
  the same rows.
- Splits are by time, with an embargo as long as the label's horizon.
- The universe is read as of the date, with failed products still in it (the
  subject of ADR 0446).
- Rule 4 above makes revised history unusable for a backtest unless the
  source publishes vintages. That is the intended cost: point-in-time leakage
  is a defect however good a backtest looks.

### 3.5 What Versions B and C add, and on what measurement

Thresholds marked [A] are proposals to be replaced by a measured objective.

| Addition | Version | Measurement that justifies it | Until then |
|---|---|---|---|
| Managed PostgreSQL with point-in-time recovery | B | The entry condition of B; a restore on the single host exceeds the objective of [92](92-Disaster-Recovery.md) | Nightly backup and a restore test |
| A read replica | B | Interactive reads miss their objective while reports run [A] | Reports from DuckDB over Parquet |
| TimescaleDB | B | A time-series query on partitioned tables misses its target after indexing | Partitioned tables |
| Dagster; dbt | B | About thirty scheduled data assets [E]; more analytical models than SQL files with assertions can hold | Timers and a job table |
| A broker behind the same event names: the existing event fabric first | C | Outbox delivery lag exceeds a stated bound under measured load, or a second process must replay on its own | The outbox table and the hash-chained journal |
| ClickHouse | C | A DuckDB report over the largest dataset misses its window on one machine | DuckDB |
| Apache Iceberg | C | Two or more engines must write one dataset | Parquet files and a manifest table |
| The distributed ledger database of ADR 0113 | C | A second region exists and one PostgreSQL with a replica cannot meet the ledger's objectives. The provider's own rationale reads "only where a transaction must span regions" | PostgreSQL |

### 3.6 What happens to the stores that exist

| Store | Disposition |
|---|---|
| Embedded engine and hash-chained log | `KEEP` for the paper cycle; frozen for new domains |
| Tick and internal lake | `KEEP` for the paper cycle. It has no variant for a document, by design, so the nine layers do not reuse it |
| The six ports | `KEEP` the as-of read contract as the model for the read path below |
| Research warehouse, on in dev only | `HOLD`. ADR 0638 names it the one evidence store today's agents read; that record stands for the paper cycle and needs amending before new-domain agents read evidence elsewhere |
| Gated managed stores in Terraform | Left gated; ADR 0707 keeps them declined |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.data.raw-received.v1` | `svc.data.ingest` | object hash, source id, form (held or reference), ingested at, classification, licence record digest | `svc.data.quality`, `svc.sec.guard` |
| `evt.data.layer-promoted.v1` | `svc.data.quality` | dataset id, layer, partition, manifest hash, row count, rule version | `svc.know.graph`, `svc.obs.slo`, consumers of the dataset |
| `evt.data.record-quarantined.v1` | `svc.data.quality` | dataset id, layer, object hash, failing rule, reason | `svc.data.ingest`, `svc.sec.guard` |
| `evt.data.correction-recorded.v1` | `svc.data.quality` | dataset id, key, superseded row, new row, corrected at, decisions that cited the old row | The deciding services, `svc.data.voi` |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/data/datasets` | Datasets with layer, schema version, freshness and classification | L1 | layer and source filters |
| `GET /v1/data/datasets/{id}/rows` | A point-in-time read | L1, subject to classification | `as_of` is required; rows with their four times out |
| `POST /v1/data/promotions` | Promote a partition one layer, or quarantine it | L3 | dataset, partition, target layer, rule version, check results |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `data.raw_object` | content_hash, source_id, form, locator, ingested_at, published_at, classification, licence_digest | `svc.data.store` | internal; the object keeps its own class |
| `data.dataset` | id, layer, schema_version, key_columns, time_columns, freshness_bound, classification, owner | `svc.data.store` | internal |
| `data.partition_manifest` | dataset_id, partition, files, content_hash, row_count, rule_version, visible_at | `svc.data.store` | internal |
| `data.quarantine_item` | id, dataset_id, object_hash, rule, reason, state | `svc.data.quality` | as the object |

## 5. Brief coverage

The nine layers are decided in section 3.2.

| Directive | Decision |
|---|---|
| "Keep publication time, event time, ingestion time and correction time where applicable." | Section 3.3. "Where applicable" means publication time may be unknown, and then the stricter time is used |
| "Prevent future information from contaminating historical investment research." | Section 3.4; `known_at` is the only predicate, and it is never updated |

| Design | Decision for Version A | Exists today |
|---|---|---|
| Real-time ingestion | `DEFER` for new domains: no Version A decision needs data inside a minute. Polling at the manifest interval | The envelope path for the paper cycle |
| Batch ingestion | `ADOPT`: scheduled pulls, mail and documents on arrival, driven by `svc.ctl.scheduler` | Connector runtime |
| Stream processing | `HOLD`: scheduled jobs | Eight-step processing in `qip-streaming` |
| Change data capture | The outbox is the only change feed: a row and its event commit together. Log-based capture waits for a read replica in B | Absent [V] |
| Schema evolution | Additive inside a version; a breaking change is a new version. Forward-only migrations with a stated way back. New Parquet columns are nullable | Refuses a newer body schema; ignores an added field (ADR 0429) |
| Data contracts | The connector manifest on the way in; the dataset row on the way out. A consumer reads only through them | Manifest; contract harness |
| Data normalization | The STANDARDIZED layer; money as decimals; instants in one zone; the original kept | Typed decimals; envelope |
| Deduplication | Content hash at RAW; fingerprint window at VALIDATED. The same key with different bytes is a correction | `connector/dedup.rs`; stream processing |
| Entity resolution | At ENRICHED; explainable; an ambiguous match is held for a person | `qip-entity-resolution` |
| Data enrichment | Joins and extracted fields at ENRICHED; each is a lineage edge; a model-made value is marked and cited | For market data only |
| Data lineage | [24](24-Data-Governance.md) | Event lineage; mesh catalog |
| Source attribution | [24](24-Data-Governance.md) | `DataReference` |
| Data quality monitoring | [24](24-Data-Governance.md) | `SourceQuality`; quarantine |
| Point-in-time datasets | Every read takes an as-of; frozen sets by manifest | Mesh ports; `PointInTime` |
| Historical versioning | The HISTORICAL layer; values as first published | `lake_history.rs` |
| Feature engineering | Reviewed definitions as SQL with assertions; both times on every value | Feature graph |
| Feature stores | `HOLD` as a product: a Parquet dataset keyed by entity and `known_at`. Nothing is served online in A | A point-in-time store in `qip-world-model` |
| Data catalogs | [24](24-Data-Governance.md): the source catalogue and the dataset table | Mesh catalog |
| Data retention | Section 3.2 and [24](24-Data-Governance.md) | Nine retention classes |
| Backup and recovery | Nightly encrypted backup of PostgreSQL to object storage with a restore test; versioned buckets; replay from RAW | A journal snapshot schedule and a locked archive bucket, declared and not applied |

The verdicts below are the rows of [100](100-Technology-Selection.md),
unchanged. The brief's "Apache Iceberg" is that document's "Iceberg".

| Evaluate | Verdict | Used in | Why, for this platform | What is used instead |
|---|---|---|---|---|
| Kafka | HOLD | C | No measured throughput needs a log cluster | A transactional outbox table and the hash-chained journal |
| Redpanda | HOLD | C | Same need, same answer; source-available licence [A] | As above |
| Flink | HOLD | — | Stream processing at a scale that is not present | Scheduled jobs |
| Spark | HOLD | — | Batch at a scale that is not present | DuckDB on one machine |
| Apache Iceberg | ASSESS | C | A table format earns its place when several engines write one lake | Parquet files and a manifest table |
| Delta Lake | HOLD | — | At most one table format; Iceberg is the candidate | — |
| PostgreSQL | ADOPT | A B C | The system of record for accounts, deals, valuations, financing, companies and approvals. The workspace has no relational store today (`qip-storage` module documentation) | — |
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

## 6. Controls and authorization

| Action | Level | Note |
|---|---|---|
| Read a dataset as of a time | L1 | The reader's class must allow the data's class |
| Write a raw object from an activated feed | L3 | The feed's activation was `L4` |
| Promote or quarantine a partition | L3 | By rules the promoter cannot edit at run time |
| Freeze a set for training or evaluation | L2 to request | Within an experiment budget; `svc.data.quality` writes it |
| An additive schema change | L3 | |
| A breaking schema change or a migration | L4 | With a stated way back |
| Admit a store or a client crate | L5 | By ADR, under ADR 0109 |

- **Protected**: the raw layer (write-once, no update, no delete before its
  date); `known_at` (never updated); backups (encrypted, restore-tested).
- **Financial control**: a size ceiling per bucket and per layer. A job
  whose inputs would not fit does not start.
- **On failure**: decisions continue on the last promoted partition; an
  input past its stated age is not used; recovery is replay from RAW
  ([102](102-Service-Catalog.md)). If the database is down nothing is
  promoted or decided; raw objects already written are found again by their
  hash keys.

## 7. Cost and value

- **Drivers**: the database instance, object bytes per month, one machine's
  compute for Parquet jobs, backups. Prices are [U] (`Q-20` in
  [100](100-Technology-Selection.md)). The unit is one dataset-month
  ([93](93-FinOps.md)).
- **Not paid for in Version A**: a broker, a warehouse, a cache, a table
  format, a catalogue platform.
- **Value hypothesis**: one store to back up and reason about; a raw layer
  that outlives every schema; research results that can be believed because
  the read path cannot see the future.
- **Stop condition**: the client crate is not admitted until the first new
  domain is about to store a record; that is the "measured need" ADR 0707
  asks for. A layer with no reader after two reviews is collapsed into its
  neighbour.

## 8. Validation

Existing test files, named and not run here:
`services/qip-mesh/tests/point_in_time_reads.rs`,
`services/qip-streaming/tests/schema_evolution.rs`,
`libs/qip-storage/tests/lake_history.rs`.

Proposed tests:

- `a_read_without_an_as_of_is_refused`.
- `a_row_is_invisible_as_of_any_time_before_its_known_at`: the fixture first
  asserts the row's event time is earlier than the as-of.
- `a_correction_is_a_new_row_and_the_old_row_still_reads_as_of_its_time`: a
  mutation that updates in place must fail it.
- `a_backfilled_value_takes_ingestion_time_unless_it_is_a_stated_vintage`.
- `a_raw_object_cannot_be_overwritten`.
- `a_partition_is_visible_only_after_its_manifest_row_commits`.
- `a_set_with_a_label_inside_the_embargo_is_refused`.
- `last_nights_backup_restores_and_reads_back_a_known_record`.

Measures: leakage findings in a dataset a backtest reads, none; a layer
rebuilt from a held raw object matches its content hash; nightly restore
succeeds inside the objective of [92](92-Disaster-Recovery.md).

## 9. Risks and open questions

The scenarios are in [97](97-Failure-Scenarios.md).

| Risk | Effect | Response |
|---|---|---|
| The store ADR is not accepted | No new domain can hold a record | `Q-134`; nothing else in this document is blocked on it |
| Two stores in Version A | Two backup regimes | The embedded engine serves only the paper cycle |
| A publisher removes or silently changes a referenced document | The raw bytes cannot be re-read | The hash check detects it; the canonical record and the extracted values remain with the decision |
| Publication time is unknown | History from that source cannot be backtested | Accepted: unusable is better than leaked |
| Parquet and DuckDB live outside the Rust workspace | Two toolchains | `Q-135` |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-134 | Which PostgreSQL does Version A run: the gated cluster already declared, a smaller managed instance, or a container on the one host? And will the owner accept an ADR superseding the refusal in ADR 0113 and ADR 0707, with a ceiling? Price is [U] | Owner, by ADR | `BP4-D08`; every table in [105](105-Database-Design.md) |
| Q-135 | Do Parquet and DuckDB enter the Rust workspace by ADR 0109, or stay in the research sandbox toolchain (`OD-17`), with the always-on process reading only manifests? The review recommends the sandbox first | Owner, by ADR | Who writes the layers after RAW |
| Q-136 | Is public content that supported a decision ever held, as v14.0 section 51.3 says, or always re-fetched, as ADR 0180 and ADR 0416 decided? And which retention class does a held mail or owner-supplied object take, given "Data with no class does not get written"? | Owner, by ADR | The retention of RAW; whether a decision can be replayed after a publisher removes a page |
