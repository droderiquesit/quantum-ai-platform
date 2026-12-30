# 33. Scientific discovery

> [Blueprint v4](README.md). Built today: hypothesis registry, trial ledger, deflated Sharpe ratio; two copies of the ledger. Authority: research budget only.

## Purpose

Not science for its own sake. A small platform discovers things about **its own** decisions: which signals in a listing predict trouble, which lender profile says yes, which strategies are chance. It has private data on those questions, and nobody else does.

## A study

1. Question and the decision it serves.
2. Hypothesis, with the result that would refute it.
3. Data, frozen and hashed. Sample size worked out before.
4. Test chosen before looking.
5. Run once. All variants tried are counted.
6. Result with a range, whichever way it falls.
7. Someone else repeats it from the text.
8. Use, or file as negative.

```mermaid
flowchart LR
  Q[Question] --> P[Registered plan]
  P --> F[Frozen data]
  F --> R[One run]
  R --> C{Survives correction<br/>for all trials?}
  C -->|no| N[(Negative results)]
  C -->|yes| X[Replication]
  X -->|fails| N
  X -->|holds| U[Used, watched]
  N --> Q
```

## Guarding the exam

The holdout is readable only by the evaluation service, which returns pass or fail and a count of remaining looks. Every look spends some of it. When the looks are used up, new data must be waited for. Agents that design tests have no file access to it. The existing registry has the counting; the access split is to be built.

One registry: the two trial ledgers are merged, since two counters mean each undercounts.

## First studies

| Study | Data | Time |
|---|---|---|
| Does listing age predict the size of the price cut? | Own listing history | 6 months |
| Which add-back types fail verification most? | Own deals | 20 deals |
| Do SBA charge-offs differ by trade and region? | Published loans | 2 weeks |
| Does a second reading cut extraction errors enough to pay? | 200 pages checked by hand | 1 week |
| Can the model spot planted fraud in made-up accounts? | Synthetic files | 2 weeks |

The last two protect money at once and come first.

## Reading outside research

Papers enter as claims with the label "reported". A paper's gain is assumed to be half as large here until measured. Preprints are not evidence for spending.

## Limits

One person, small samples, weak budgets. Most studies will end "not enough data". Publishing methods and negative results may earn attention later ([71](71-Revenue-Generation.md)).
