# 52. Operational due diligence

> [Blueprint v4](README.md). Built today: nothing. Authority: site access needs the owner.

## The question

What stops working on the first Monday without the seller?

## Owner-dependency test

Ask for four weeks of the owner's calendar, phone log summary and sent-mail counts by topic. Every recurring task goes into one of four boxes.

| Box | Meaning | Effect on price |
|---|---|---|
| Documented and delegated | Someone else already does it | None |
| Delegable | Could be handed over with training | Add the cost and time |
| Needs a hire | A manager, estimator or licensed person | Subtract the salary from earnings |
| Personal | Relationship, reputation or licence of the seller | Structure the deal around it, or stop |

```mermaid
flowchart LR
  T[List every weekly task] --> W{Who else<br/>can do it?}
  W -->|named person| OK[Safe]
  W -->|only the seller| D{Teachable in<br/>90 days?}
  D -->|yes| PL[Handover plan]
  D -->|no| M[Hire a manager,<br/>cost in the price]
  M --> F{Still passes 1.50?}
  F -->|no| S[Stop]
```

## Areas

| Area | What is checked |
|---|---|
| Business processes | The five that produce most revenue, walked end to end with the people who do them |
| Staffing | Tenure, overtime, vacancies, agency use |
| Management structure | Who decides when the owner is away; evidence of it happening |
| Owner dependency | The test above |
| Vendor concentration | Any supplier above 30% of cost, and whether the terms survive a sale |
| Operating expenses | Below-market rent from a related party, family on or off payroll |
| Supply chain | Lead times, single sources |
| Operational bottlenecks | The step where work waits; it limits growth whatever the sales plan says |
| Service delivery | Error, refund and rework rates; on-time rate |
| Business continuity | Backups restored, insurance claims, keys, passwords, licences |

## Human capital due diligence

The brief lists this without giving it a document, so it lives here.

| Item | Evidence | Action if weak |
|---|---|---|
| Employee retention | Leavers by year and reason | Retention payments for named roles, funded in sources and uses |
| Key person dependencies | Who holds unique knowledge or customers | Signed agreements before closing |
| Management capability | Decisions they made without the owner | Budget for a hired manager |
| Compensation structure | Pay against market; unpaid overtime | Correct it in the earnings, not after closing |
| Organizational culture | One day on site, watched by a person | Judgement. The platform does not score it |
| Succession requirements | Who could run it in three years | Integration plan |
| Training requirements | Certifications and expiry dates | Calendar entry |

Employee records are personal data. The platform receives counts and pay bands until closing, and no names unless the seller and the law allow it.

## What software can really do here

It can compare claims with exports from the scheduling, ticketing and payroll systems, and find steps where work waits. It cannot judge whether the foreman will stay. The brief's phrase "can operations be automated?" gets an honest answer only after someone has watched the work being done.

## Output

A list of things that break without the seller, each with an owner, a cost and a date. That list becomes the first page of the plan in [document 61](61-Post-Acquisition-Planning.md).
