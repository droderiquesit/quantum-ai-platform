# 74. Capability expansion

> [Blueprint v4](README.md). Built today: requirement register with 1,584 rows. Authority: proposes.

## A capability is added when its lack cost something

| Trigger | Evidence needed |
|---|---|
| A decision was delayed or wrong | Decision record naming the missing piece |
| A person did the same step ten times | Log of the ten |
| A buyer asked and would pay | Name and amount |
| A rule requires it | The rule |

"It would be intelligent" is not on the list. This one filter would have prevented the seven unused crates.

## Path

```mermaid
flowchart LR
  T[Trigger] --> M[Manual version<br/>5 to 10 times]
  M --> B{Still wanted?}
  B -->|no| X[Closed]
  B -->|yes| A[Smallest automated version]
  A --> U{Used 3 weeks<br/>in a row?}
  U -->|no| R[Removed]
  U -->|yes| K[Kept, tested, documented]
```

The manual version comes first because it shows which steps matter. The first three deals should be screened by the owner with a spreadsheet and `deal_model.py`, before the service is finished.

## One in, one out

While Version A lasts, the number of services does not rise: each new one names an old one to delete. The current count is 78 crates. A good first year ends with fewer.

## Finding its own limits

Each week, failed tasks, manual corrections and abstentions are grouped by cause. The largest group becomes next week's candidate. This is the practical form of a system identifying its limitations, and it takes a query, not an agent.

## Queue score

`(money or hours saved in a year x chance it works) / days to build`, less a penalty for risk to protected areas. Scores are shown with the guess and later with the truth, since builders overrate their own ideas.

## Register

The 1,584-row register describes the old ambition. Its open rows are **not** a backlog. Rows needed by [document 107](107-Implementation-Roadmap.md) are linked there, and the others are marked parked. Nothing is deleted from the record.
