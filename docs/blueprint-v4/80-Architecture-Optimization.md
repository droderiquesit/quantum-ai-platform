# 80. Architecture optimization

> [Blueprint v4](README.md). Built today: architecture tests refuse some drift. Authority: proposes.

## Monthly, one hour

The review measures the shape of the system and suggests one change, usually a removal.

| Measure | Today | Direction |
|---|---:|---|
| Crates with no dependent and no binary | 7 | 0 |
| Largest file, lines | 52,165 | Stop growing; split what is touched |
| Lines of Rust | 1,407,586 | Down |
| Time from change to verdict | 16 to 17 minutes | Under 5 for small changes |
| Monthly fixed cost | 0, not deployed | Under $25 |
| Tokens before work starts | 117,072 | Under 60,000 |
| Decision records awaiting the owner | 12 files, 102 patches | Under 10 |

## Which problem is worth solving

```mermaid
flowchart LR
  M[Measure over its limit] --> Q{Does it slow<br/>this quarter's goal?}
  Q -->|no| L[Leave it]
  Q -->|yes| D[Can it be deleted?]
  D -->|yes| DEL[Delete]
  D -->|no| S[Can it be bypassed?]
  S -->|yes| BY[New small module outside]
  S -->|no| R[Refactor with tests]
```

The 52,165-line kernel file is ugly and harmless if new work goes elsewhere. Splitting it would take weeks and bring no user anything. **It is left alone on purpose.**

## Rules against churn

1. No rewrite of working code without a failing measure.
2. No second way of doing something without removing the first.
3. A change of architecture states how to go back.
4. Predicted gain is compared with the real one after 60 days.

## First candidates

| Change | Gain | Risk |
|---|---|---|
| Remove seven unused crates | 18,628 fewer source lines to build and read | Low; history keeps them |
| Merge trial ledgers | One true count of trials | Medium |
| Merge ledger types | One truth for money | Medium, needed for entities |
| Tiered checks: documents, one crate, everything | Minutes per change | Must not skip a needed test |
| Shorter root instructions | Tokens in every session | Low |

Unused crates might carry owner intentions this review does not know. So each removal is a separate proposal, listed in [document 101](101-Architecture-Decisions.md).

## Failure

Optimising what is measured and not what hurts. The review begins with the Friday notes of the user ([76](76-Autonomous-Engineering.md)), not with the table.
