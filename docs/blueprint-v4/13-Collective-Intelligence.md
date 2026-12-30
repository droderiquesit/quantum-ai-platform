# 13. Collective and swarm intelligence

> [Blueprint v4](README.md). Built today: panel of rule-based agents in `qip-agents`. Authority: advises.

## When several views help

Several views help when they are **independent and scored**. Ten copies of one model asked the same question give one view, ten times the bill, and false comfort.

| Source of independence | Strength |
|---|---|
| Different evidence | Strong |
| Different method: rule, statistic, model | Strong |
| Different model vendor | Medium |
| Different instruction to the same model | Weak |
| Same model, asked again | Checks only for random error |

## Evidence

Published measurements in 2026 found single agents faster and cheaper than teams on many tasks, and equal-budget comparisons in which one agent matched or beat a group (S11). Teams helped when work split into parts that did not depend on each other. The design follows: **parallel for reading, single for deciding, independent for checking.**

## Pattern used

```mermaid
flowchart LR
  Q[Question] --> R1[Reading A<br/>model 1]
  Q --> R2[Reading B<br/>model 2 or other method]
  R1 & R2 --> CMP{Same figure?}
  CMP -->|yes| CL[Claim: two readings agree]
  CMP -->|no| H[Marked disputed,<br/>shown to a person]
  CL --> D[One decision memo]
  D --> CH[One challenger]
```

Used for document figures, where errors cost most. The $8 data-room reading in [document 93](93-FinOps.md) already includes the second reading.

## Combining forecasts

Average in log-odds, weighted by past score, with a floor so that no member vanishes. Members unscored get an equal share. The combination is kept only if it beats its best member over 100 resolved questions.

## Swarm search

Many cheap workers looking through public records in parallel is useful, and it is a queue, not a mind. Limits: a fixed budget per search, a duplicate filter, a maximum of eight workers, and one judge at the end. No worker may create another ([28](28-Agent-Orchestration.md)).

## People count too

A panel of three humans who know the trade beats any number of models on whether a company is good. Five paid 30-minute calls cost less than one wrong purchase. The platform prepares the questions and records the answers as claims.

## Failure

Agreement is mistaken for truth. The guard: each agreement states how the views differ in source. If they share a source, it counts as one.
