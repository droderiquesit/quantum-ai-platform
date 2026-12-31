# 105. Database design

> [Blueprint v4](README.md). Built today: adapters for many stores; no ordinary SQL database in use. Authority: services only.

## The log is the truth

Version A rebuilds in-memory views from the log at start. Version B adds PostgreSQL as a copy to read from. It can be dropped and rebuilt at any time. **Nothing is written there first**, so there is no second truth.

## Entities

```mermaid
erDiagram
  ENTITY ||--o{ DEAL : "is target of"
  LISTING }o--|| ENTITY : describes
  DEAL ||--o{ STAGE_MOVE : has
  DEAL ||--o{ VALUATION : has
  DEAL ||--o{ STRUCTURE : has
  DEAL ||--o{ OBJECTION : receives
  DEAL ||--o{ DEAL_FILE : holds
  ENTITY ||--o{ CLAIM : has
  DEAL_FILE ||--o{ CLAIM : supports
  VALUATION }o--o{ CLAIM : uses
  STAGE_MOVE }o--|| APPROVAL : needs
  ENTITY ||--o{ LEDGER_ACCOUNT : owns
  LEDGER_ACCOUNT ||--o{ POSTING : receives
  JOURNAL ||--|{ POSTING : balances
  ENTITY ||--o{ INITIATIVE : runs
  PROVIDER ||--o{ EXT_ACCOUNT : issues
  FORECAST }o--o| DEAL : about
```

## Tables

| Table | Key columns | Rule in the database |
|---|---|---|
| `entity` | id, kind (own, target, lender, investor, person), name, region | Unique registry number where known |
| `listing` | id, source, external_id, entity_id, ask, first_seen, last_seen, status | Unique (source, external_id) |
| `claim` | id, entity_id, predicate, value, label, file_id, page, known_at, superseded_by | Label in four values; verified needs a source |
| `deal` | id, entity_id, stage, walk_away, locked_at, vendor_flag | Flag defaults to `not read yet` |
| `stage_move` | deal_id, from, to, approval_id, at | Only pairs in the allowed list |
| `valuation`, `structure` | deal_id, model_version, inputs_hash, results | Never updated |
| `deal_file` | id, hash, class, destroy_by, destroyed_at | Class not null |
| `approval` | id, level, text_hash, expires_at, decision, person | One use |
| `journal`, `posting` | journal_id, entity_id, account, amount numeric(20,4), currency | Sum per journal and currency is zero |
| `ext_account` | id, provider, purpose, secret_name, expires_on, monthly_cost | No column for a value |
| `initiative` | entity_id, baseline, predicted, measured, stop_on | Baseline not null to start |
| `forecast` | question, probability, baseline, resolves_on, outcome | Probability between 0 and 1; no update after the date |
| `model_call`, `job` | tags, cost; schedule, limits, last run | Cost not negative |

## Access

Rows are filtered by `entity_id` in the database itself, in addition to the API. The application's user cannot turn the filter off. Backups are encrypted. Personal data sits only in `deal_file` contents and in `entity` rows of kind person.

## Sizes

First year: about 20,000 listings, 100 deals looked at, 50,000 claims, under 5 GB including files. One small machine is ample.

## Vectors

One column of embeddings on claims and pages when search by meaning is needed. A separate vector database is not planned ([25](25-Knowledge-Graph.md)).

## Failure and migration

A rebuilt copy must match the log's totals by table before it serves. Changes add first, move readers and then remove. Old columns stay for one release.
