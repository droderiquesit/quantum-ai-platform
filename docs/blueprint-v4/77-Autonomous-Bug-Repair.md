# 77. Autonomous bug repair

> [Blueprint v4](README.md). Built today: CI repair skill, incident skill, manual rollback. Authority: proposes; class may earn automatic.

## Pipeline

```mermaid
flowchart LR
  D[Discovery:<br/>alert, failed check, report] --> R{Reproduced<br/>by a test?}
  R -->|no, 2 tries| H[Person]
  R -->|yes| C[Root cause,<br/>one sentence]
  C --> F[Smallest fix]
  F --> V{New test passes,<br/>all old pass, mutation fails?}
  V -->|no, 3 tries| H
  V -->|yes| RV[Independent review]
  RV --> CA[Canary] --> M{Error rate and<br/>money checks normal?}
  M -->|no| RB[Automatic rollback]
  M -->|yes| K[(Defect record)]
  RB --> H
```

**No fix without a failing test first.** A repair that cannot show the fault may be removing the symptom.

| Capability | How |
|---|---|
| Autonomous bug discovery | Errors, slow calls, reconciliation differences, property tests at night |
| Reproduction of defects | From the event log: the failed input is replayed |
| Root cause analysis | Which change introduced it; which assumption was wrong |
| Regression test generation, proposed repairs | Same change |
| Automated validation, independent code review | CI and Reviewer |
| Controlled deployment, production monitoring, automatic rollback | [83](83-Self-Healing.md) |
| Institutional learning | Defect record |

## Defect knowledge base

One file per defect: symptom, trigger, cause, fix, test name, how it escaped, class. Before a new repair, the search for the same class runs first. Three of a class in 90 days open a design task, because repairing one by one no longer pays.

## Not eligible

Money arithmetic, limits, approvals, identity, guard and evaluation code: a diagnosis and a draft are welcome, and a person repairs. Fixing by weakening a test, catching and ignoring an error, or raising a timeout is refused by the reviewer's checklist.

## Measures

Share reproduced, share fixed at first try, returned within 30 days (target under 5%), time to repair, cost per repair. Outside research reports repair agents doing well on benchmark tasks and less well on unfamiliar code. Our own first 20 repairs decide.

## Failure

The agent repairs the same thing in a loop: the third attempt at one signature is refused for seven days.
