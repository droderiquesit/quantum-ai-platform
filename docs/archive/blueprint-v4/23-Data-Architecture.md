# 23. Data architecture

> [Blueprint v4](README.md). Built today: event log, bitemporal records, many storage adapters. Authority: writes by service, never by agents.

## Shape of Version A

Files, an event log and memory. The whole expected volume of the first year, a few thousand listings and some thousands of pages, fits on a phone. That fact decides nearly every tool choice below.

```mermaid
flowchart LR
  S[Sources] --> RAW[(RAW<br/>as received, hashed)]
  RAW --> VAL[(VALIDATED)]
  VAL --> STD[(STANDARDIZED<br/>units, names)]
  STD --> ENR[(ENRICHED<br/>entity, region)]
  ENR --> DR[(DECISION READY<br/>claims)]
  ENR --> FR[(FEATURE READY)] --> MR[(MODEL READY<br/>frozen, versioned)]
  DR --> LOG[(HISTORICAL<br/>event log)]
  LOG --> ARC[(ARCHIVED<br/>second provider)]
```

| Layer | Rule |
|---|---|
| RAW | Never edited. Kept so that any later step can be repeated |
| VALIDATED | Passed the contract. Failures stay in quarantine with a reason |
| STANDARDIZED, ENRICHED | Repeatable from RAW with a versioned program |
| FEATURE READY, MODEL READY | Built only from what was knowable at the stated time |
| DECISION READY | Claims with label, source and confidence |
| HISTORICAL, ARCHIVED | Append-only; deletion only by the retention rule |

## Four clocks

| Clock | Question |
|---|---|
| Event time | When was it true? |
| Publication time | When could anyone know it? |
| Ingestion time | When did we know it? |
| Correction time | When was it changed, and what was it before? |

A historical test may use only records whose publication **and** ingestion-equivalent time precede the decision. This prevents future information from contaminating historical investment research. The type already exists in the tree and is one of its best parts.

## Processing

| Topic | Decision |
|---|---|
| Real-time ingestion, stream processing | Not needed. Smallest useful interval is a day for deals and a minute for monitoring |
| Batch ingestion | Default. Each run can be repeated without duplicates |
| Change data capture | For company accounting feeds later: compare exports, store differences |
| Schema evolution, data contracts | A contract per source; new optional fields allowed, removed or renamed fields refused |
| Data normalization, deduplication | At STANDARDIZED, by fingerprint |
| Entity resolution | One resolver. The second, unused one is removed. Uncertain matches wait for a person |
| Data enrichment, feature engineering | Small functions, versioned, tested on samples |
| Data lineage, source attribution | Each claim points to file, page and program version |
| Data quality monitoring | Freshness, count, range, agreement |
| Point-in-time datasets, historical versioning | From the event log by date |
| Feature stores, data catalogs | A folder and a generated index. A product when there are 50 datasets |
| Data retention, backup and recovery | [24](24-Data-Governance.md), [92](92-Disaster-Recovery.md) |

## Tools

| Tool | Verdict for this platform |
|---|---|
| PostgreSQL | Next step, for reading, in Version B. One database covers tables, text search, vectors and jobs |
| DuckDB | Trial for offline analysis of files |
| Object storage | Adopt for archive |
| Redis | Hold. Nothing needs a cache |
| Apache Iceberg, Delta Lake, ClickHouse, TimescaleDB | Hold until files exceed one disk |
| Kafka, Redpanda, Flink, Spark | Reject for A and B. The in-tree log and a queue table do the job |
| Airflow, Dagster, Temporal | Hold. A timer plus a job table with retries. Temporal first if workflows start to span weeks with many waits |
| dbt | Assess with PostgreSQL |
| OpenMetadata, DataHub, Great Expectations | Hold. Contracts in code cover it |

## Failure

Disk full: writes stop before the log is damaged, and alerts fire at 70%. Bad parser: rerun from RAW. Wrong claim: a correction is added, and decisions that used it are listed for review.
