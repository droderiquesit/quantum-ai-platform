# 109. Testing strategy

> [Blueprint v4](README.md). Built today: house rules exist and stay. Authority: none.

## What is tested hardest

Effort follows harm. [Document 81](81-Autonomous-Testing.md) lists the kinds of test; this one says how much of each goes where.

| Area | Harm if wrong | Depth |
|---|---|---|
| Boundaries: paper, approvals, stages, confidentiality | Irreversible | Types first, then one test per forbidden path, mutation-checked |
| Money: schedules, cover, books | Large | Golden cases by hand, second program, property tests |
| Extraction | Large | 200 pages checked by a person, repeated per model |
| Rules and verdicts | Medium | Pass and fail case per rule |
| Connectors | Small | Saved samples |
| Screens | Small | One path, phone width |
| Laboratory code | None | Its own premise only |

## House rules kept

Test names are sentences. A test states its premise before its claim. Every new test is shown to fail when the code is broken. Nothing is skipped to get green. The full run uses `--no-fail-fast`.

## Levels and time

```mermaid
flowchart LR
  C[Change] --> D{What changed?}
  D -->|words| A[Links, facts, secrets<br/>about 1 min]
  D -->|one crate| B[That crate and<br/>its dependents]
  D -->|boundary, money, CI| F[Everything]
  A & B --> M[Merge]
  F --> M
  M --> R[Release: everything,<br/>restore, one real path]
```

The full gate still runs before every release and nightly, so a tier that misses something is caught within a day.

## Properties for the deal model

1. Sources equal uses in every case.
2. A payment schedule ends at exactly zero.
3. A lower price never lowers cover.
4. Adding a cost never raises the maximum price.
5. A total never has a stronger label than its weakest part.
6. The same inputs give the same bytes.

`deal_model.py` already checks the first two on its cases. The rest are to be written with the Rust version.

## Testing models

Fifty real cases a task, corrected by a person, with wrong, missing and invented figures counted separately. Planted traps: a missing page, two contradictory totals, an instruction hidden in the text. Any invented figure that reaches a claim fails the exam, whatever the average.

## Evidence

A result counts with its command, its summary line and the commit. "Should pass" is not evidence. This review ran the checks named in [audit-progress.md](audit-progress.md) and no others.
