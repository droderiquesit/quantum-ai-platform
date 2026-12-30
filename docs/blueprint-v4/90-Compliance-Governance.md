# 90. Compliance and governance

> [Blueprint v4](README.md). Built today: licence gate, paper boundary, decision records. Authority: flags; professionals and the owner decide.

## Not legal advice

This is a list of questions to take to a lawyer or accountant, with the design's safe default until they answer.

| Topic | Question | Default until answered |
|---|---|---|
| Investment advice | Does telling others what to buy need registration? | No advice to others, no personal recommendations sold |
| Securities offering | Does taking investors into a deal need an exemption, and which? | No contact with investors ([57](57-Investor-Discovery.md)) |
| Brokerage | Would paid introductions make us a broker? A federal exemption exists for some merger brokers, with conditions, and states differ (S7) | No introductions for a fee |
| Lending | Are statements to lenders accurate and complete? | Owner signs after professional review |
| Privacy | Which state and federal rules apply to staff and customer data in a data room? | Mask, minimise, short retention |
| Marketplace and data terms | May we store, process, resell? | No, unless read and recorded |
| Outreach | Rules on commercial email and calls | None is sent |
| Employment | Hiring, changes at an owned company | Counsel first |
| Tax | Entity, state, sales, payroll, deal structure | Adviser first |
| Competition and merger notice | Far above our size, but thresholds change | Check at letter stage |
| AI rules | Disclosure to customers when text is machine-made; local laws | Say so always |
| Record keeping | How long | Seven years, to be confirmed |

## Regulatory intelligence

A table of rules with source, date read, next check and the function that depends on it. A rule past its date blocks what depends on it. The acquisition rules changed on 1 October 2026, three months before this review, which shows why. Official text is read before use, not a blog about it.

```mermaid
flowchart LR
  T[Rule table] --> D{Checked in<br/>90 days?}
  D -->|no| B[Dependent memo blocked]
  D -->|yes| U[Used, version stored]
  N[Official notices] --> T
  L[Lawyer's answer] --> T
```

## Governance of the platform

| Body | In practice |
|---|---|
| Board | Owner, quarterly, one hour with an outside adviser |
| Risk committee | Risk rules; limits change with a day's wait |
| Audit | Outside accountant yearly; challenger always |
| Change board | Level 4 and 5 approvals |

Standing decisions of the repository, such as paper trading, Rust, allow-list and baselines, remain in force until a new record is accepted. **This blueprint proposes; it does not amend.** The proposals are listed in [document 101](101-Architecture-Decisions.md).

## The waiting queue

Twelve owner-decision files and 102 patches wait. A queue nobody clears is not governance. Proposal: the owner spends one hour, accepts or closes in groups, and lets anything older than 60 days expire as "no".
