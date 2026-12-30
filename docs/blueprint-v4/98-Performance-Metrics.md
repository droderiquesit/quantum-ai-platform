# 98. Performance metrics

> [Blueprint v4](README.md). Built today: latency and strategy measures only. Authority: none.

## Few, and each tied to an action

| Area | Measure | Target, first year | If missed |
|---|---|---|---|
| Use | Weeks in which the owner used the product | 45 of 52 | Cut scope |
| Financial performance | Net economic contribution by line | One line above zero by month 12 | Table in [97](97-Failure-Scenarios.md) |
| Financial performance | Planned against real spend | Within 10% | Find the line |
| Intelligence | Calibration against baseline, by topic | Better in 3 topics | Abstain there |
| Intelligence | Extracted figures corrected by hand | Under 1 in 100 | More second readings |
| Intelligence | Objections that proved right | Over half | Revise the challenger |
| Acquisitions | Listings screened in 24 hours | 95% | Repair intake |
| Acquisitions | Owner agrees with verdict | 45 of 50 | Fix rules |
| Acquisitions | Conversations with brokers and owners a month | 4 | More of the owner's time, or stop |
| Acquisitions | Cost of each dead deal | Falling | Cheaper killers first |
| Business operations | Cover ratio, weeks of cash, on-time close, staff leaving, customer retention | Per company plan | [61](61-Post-Acquisition-Planning.md) |
| Data quality | Decisions made with stale or single-source claims | Under 5% | Block |
| Evolution | Changes whose predicted gain appeared | Over half | Fewer changes |
| Evolution | Lines of code without a caller | Falling | Remove |
| Engineering | Change to merge; returned defects | Under a day; under 5% | Smaller tasks |
| Investment performance | Paper result against an index, with its range | Reported, no target | None: 90 days prove nothing |
| Infrastructure reliability | Restore time; days since last restore | Under 24 h; under 31 | Drill |

## Measures refused

Number of agents, models, sources, accounts, transactions, deals, lines or documents. The brief forbids optimising for them, and today's repository shows what happens when activity is counted: 1.4 million lines, no user.

## One number

If only one could be kept: **net worth minus what a plain index fund and Treasury bills would have given, and minus the owner's hours at their stated price.** Yearly. It can be negative for years and must then be shown as negative.

## The abilities named in the final directive

| Ability | Measure |
|---|---|
| Understand its own limitations, discover knowledge gaps | Calibration; open questions closed |
| Acquire useful information, create custom data feeds | Sources that changed a decision |
| Create authorized accounts, manage credentials securely | Nothing expired unnoticed; days since rotation |
| Research emerging technologies, invent new solutions | Trials adopted and still used after 60 days |
| Discover investment opportunities, identify companies for sale, evaluate business acquisitions | Verdict agreement; later outcome of rejects |
| Identify financing opportunities, identify investor opportunities | Lenders who replied yes among those named |
| Develop acquisition strategies, improve acquired companies, operate portfolio businesses, scale successful businesses | Cash after debt against memo |
| Develop new products, develop new functionality | Paying customers; features in use |
| Evaluate private equity investments, allocate capital intelligently | Yearly against index |
| Manage financial risk | Breaches caught before harm |
| Improve its own AI models | Exam scores on new cases |
| Discover and repair software defects | Returned defects |
| Optimize infrastructure, reduce operating expenses | Cost per accepted answer |
| Preserve institutional knowledge | Time for a stranger to find what is owed this month |

```mermaid
flowchart LR
  L[(Event log and books)] --> C[Computed, never typed]
  C --> P[One page a month]
  P --> A{Outside target?}
  A -->|yes| N[One action, dated]
  A -->|no| D[Nothing]
```
