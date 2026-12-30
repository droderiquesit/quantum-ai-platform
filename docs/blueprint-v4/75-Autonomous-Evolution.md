# 75. Autonomous evolution

> [Blueprint v4](README.md). Built today: development guard, evidence rule; no self-change in the product. Authority: low-risk, reversible changes only, once earned.

## What "evolves by itself" can honestly mean

The system may repair, test and tune inside fixed walls, and propose anything beyond. It may not change its purpose, its limits, its judges or its permissions. **An organism that can edit its own conscience has none.**

| May change alone, once earned | Proposes only | Never touches |
|---|---|---|
| Documentation, extra tests, parser repairs that pass all samples, dependency patches with green checks | Features, new sources, prompts, models, thresholds that loosen | Limits file, approval code, guard hooks, holdout, event log, stop switch, its own role manifests |

## Earning it

Each class of change starts at "propose". After 20 accepted proposals of that class in a row with no rollback, the owner may switch that class to automatic. One rollback for cause sends it back. The switch belongs to the owner alone and is recorded.

```mermaid
stateDiagram-v2
  Propose --> Automatic: 20 clean in a row,<br/>owner switches
  Automatic --> Propose: one bad change,<br/>or 90 days unused
  Propose --> Closed: 5 rejected in a row
  Closed --> Propose: owner reopens
```

## Proof of improvement

1. Before: name the measure, its present value and the least gain worth having.
2. Test against the current version on cases the author has not seen.
3. After: the measure over 30 days, against the prediction.
4. Undo if the gain did not appear, **even if nothing broke.** Useless changes are a cost.

The yearly question is v14.0's frozen copy: would last year's version have done as well? If yes, a year of evolution was decoration.

## Preventing ineffective self-improvement

| Danger | Guard |
|---|---|
| Optimising the measure instead of the goal | Two opposed measures, such as speed and errors |
| Changing the exam | Tests and holdout in a protected path, changed only by the owner |
| Endless polishing | At most a fifth of weekly budget on the platform itself |
| Copying outside text into rules | Outside text can create claims only |
| Growing | Size of code and documents is reported monthly, as a cost |

## Capabilities in the final directive

The brief ends with a list of abilities that should keep improving, from understanding limitations to preserving institutional knowledge. Each has a home and a measure in [document 98](98-Performance-Metrics.md). An ability without a measure cannot be said to improve.
