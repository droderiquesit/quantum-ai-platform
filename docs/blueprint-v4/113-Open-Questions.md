# 113. Open questions

> [Blueprint v4](README.md). Built today: n/a. Authority: the owner answers.

## Only the owner can answer

| # | Question | Why it matters | Default if unanswered |
|---:|---|---|---|
| 1 | Do you want to own and run a small company, for real, for years? | Half of this blueprint depends on it | The desk is built as a tool to sell |
| 2 | How many hours a week do you have, and until when? | Sets everything | 8 |
| 3 | What is the largest loss your household can bear, in writing? | Guarantee limit | Zero: no letters signed |
| 4 | Region and one or two trades you understand? | Search is useless without it | Home region, commercial services |
| 5 | Platform budget each month? | [93](93-FinOps.md) | $100 plan |
| 6 | Are you a US citizen or national living in the US? | Loan rule S1 | SBA cases hidden |
| 7 | May the seven unused crates go? | [101](101-Architecture-Decisions.md) P7 | They stay |
| 8 | Which blueprint governs? | P2 | v14.0 text as it stands |
| 9 | Add a second barrier to the venue login? | P1 | It stays as it is; recommended yes, not urgent |
| 10 | Who holds the sealed letter? | [92](92-Disaster-Recovery.md) | Nobody; a real gap |

## A professional must answer

| Question | Who |
|---|---|
| Exact loan rules today, and whether an earnout is possible | Lender |
| Which exemption, if investors join | Securities lawyer |
| Entity and purchase structure | Tax adviser, lawyer |
| Privacy duties for payroll and customer data in a data room | Lawyer |
| Terms for selling screening reports without giving regulated advice | Lawyer |
| Insurance for product and company | Broker |

## The world must answer

| Question | Test | Date |
|---|---|---|
| Will buyers pay for a checked listing? | Ten conversations, then a price | Month 3 |
| Is there anything worth buying at 1.50 cover in the region? | 8 weeks of screening | Month 3 |
| Does a second reading cut errors enough? | 200 pages | Phase 6 |
| Do rules agree with the owner? | 50 verdicts | Phase 11 |
| Does any strategy beat an index after costs? | v14.0 evidence rules | Years |

## Technical, still open

Whether Cloud Run can carry the log safely instead of a server. Whether replay stays fast after a year. Which second model vendor passes the exams. How much of the existing portal can be kept for four tabs. Whether any of the seven crates holds the only copy of an idea.

```mermaid
flowchart TB
  Q[Question] --> W{Who can answer?}
  W --> O[Owner: 10 minutes]
  W --> P[Professional: costs money,<br/>ask in one meeting]
  W --> X[World: test with a date]
  W --> E[Engineer: two-day trial]
```

Questions 1, 3 and 8 first. The rest can wait a month.
