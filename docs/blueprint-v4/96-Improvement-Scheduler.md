# 96. Improvement scheduler

> [Blueprint v4](README.md). Built today: loops inside the runtimes; scheduled CI jobs. Authority: runs jobs within budgets.

## Events first, clock second

Most "continuous" work should run when something happens: mail arrives, a file is uploaded, a price changes. A timer that finds nothing new costs money and hides failures in noise.

| Rhythm | Job | Trigger | Cost class |
|---|---|---|---|
| Continuously | Monitor platform health; enforce resource limits; detect operational failures | Always, in code | None |
| | Monitor information streams | On each arrival and by age | None |
| | Monitor financial exposure | On each posting | None |
| | Detect model drift | Daily fixed cases | Cents |
| Hourly | Validate reconciliation; assess data freshness | Timer | None |
| | Evaluate failures; identify performance bottlenecks | Only if there were any | None |
| Daily | Discover businesses for sale | Mail arrival; summary at 07:00 | Cents |
| | Generate executive summaries | 07:30 digest | Cents |
| | Review operating expenses | After provider totals | None |
| | Evaluate model performance; evaluate investment strategies | After market close, paper | None |
| | Discover financing opportunities; evaluate new technologies | **Moved to monthly.** Lenders and tools do not change daily | Dollars |
| Weekly | Review acquisition opportunities | Owner, Saturday | Time |
| | Run controlled experiments; benchmark new models | If one is queued | Dollars |
| | Review technical debt; review business development opportunities | One item each | Tokens |
| | Evaluate portfolio companies | If owned | Cents |
| | Assess capital allocation | **Moved to monthly**, or when a proposal arrives | None |
| Monthly | Validate disaster recovery; review identities and account permissions | First Sunday | 30 minutes |
| | Conduct architecture reviews; review technology adoption; evaluate platform evolution | One hour together | Tokens |
| | Evaluate financial sustainability; assess portfolio company transformations | With the month's books | Time |

```mermaid
flowchart LR
  EV[Event or timer] --> Q[(Job table)]
  Q --> B{Budget left?<br/>same job running?}
  B -->|no| W[Wait or drop, counted]
  B -->|yes| R[Run with time limit]
  R -->|ok| L[(Log)]
  R -->|fails| T[Retry twice, then alert]
```

## Rules

1. Each job may run twice without harm.
2. Each has a time limit, a money limit and an owner.
3. A job whose output nobody opened for 30 days is suspended.
4. Missed runs are not made up in a burst: only the latest runs.

The table and a timer replace a workflow product. Jobs that wait for people, such as a deal, are states in the deal record, not sleeping programs.

## Order when money is short

Safety, books, mail intake, deals in progress, digest. Then everything else. At the end of the month's budget the last group stops first, automatically.
