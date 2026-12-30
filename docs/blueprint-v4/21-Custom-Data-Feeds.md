# 21. Custom data feed engine

> [Blueprint v4](README.md). Built today: seven hand-written connectors in Rust. Authority: generates proposals; approval before use.

## A connector is a small, dull thing

It fetches, checks, stamps and stores. About 200 lines and one saved sample. A coding agent writes one in an hour. What takes care is the licence, the test sample and the repair.

## What a generated proposal contains

| Part | Content |
|---|---|
| Connector implementations | Fetch and parse, no other logic |
| Data schemas | Types, units, allowed ranges |
| Transformation logic | From raw to claim, reversible |
| Scheduling policies | How often, back-off, quota share |
| Authentication configurations | Registry account name only |
| Validation rules | Counts, ranges, freshness, duplicates |
| Error handling, monitoring | Refuse and keep last good; age visible |
| Integration tests | Against recorded samples, no network |
| Documentation | One paragraph, terms, contact |

## Formats

| Family | Handling |
|---|---|
| REST APIs, GraphQL | Existing HTTP client through the allowed-host proxy |
| WebSockets, streaming protocols | Only when a decision needs data faster than a minute. None does today |
| Webhooks | Signature checked, body treated as hostile |
| RSS, CSV, JSON, XML, Parquet | Fixed parsers |
| PDF, HTML | Text and tables extracted, figures read twice ([50](50-Financial-Due-Diligence.md)) |
| Email reports | [Document 18](18-Email-Management.md) |
| Authorized file transfers | Upload by the owner; file kept unchanged with its hash |
| Authorized browser extraction | Last choice, terms on file, never behind a human check |

## Detect and repair

| Fault | Detected by | Automatic step | Person needed? |
|---|---|---|---|
| Incompatible schemas | Unknown or missing field | Stop, keep raw, open repair with sample | To approve the fix |
| Missing values | Count under usual range | Mark gap, never fill silently | No |
| Broken integrations | Three failed runs | Back off, alternative source if listed | If over 24 hours |
| Duplicate information | Stable fingerprint | Drop, count | No |
| Provider outages | Timeouts | Wait, show age | No |
| Expired credentials | Refused sign-in | Stop, registry alert | Yes |
| Stale data | Age over limit | Block decisions that depend on it | No |
| Incorrect values | Range, jump, second source | Quarantine the batch | Yes |

A repair is tried on the saved failing sample **and** all older samples, in isolation, and then runs beside the old version for a day. Test connectors in isolation before production deployment: this is the only path.

```mermaid
flowchart LR
  F[Failure sample] --> A[Agent proposes patch]
  A --> T{Old and new<br/>samples pass?}
  T -->|no| A
  T -->|yes| S[Shadow run, 24 h]
  S --> R[Review] --> L[Live, one-step rollback]
```

A maximum of three attempts applies, and then it waits for a person.

## Tools compared

| Tool | Verdict |
|---|---|
| Custom connectors | Adopt for production, in Rust, as today |
| Playwright | Adopt for tests; trial for permitted extraction |
| dlt | Trial for one-off research loads, offline |
| Scrapy, Crawlee | Hold. Built for crawling, which our terms mostly forbid |
| Airbyte | Hold. Heavy for ten sources; revisit with a second company |
| Apache NiFi | Reject. Too large |
