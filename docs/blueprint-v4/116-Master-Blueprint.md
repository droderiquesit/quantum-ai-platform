# 116. Master blueprint v4

> [Blueprint v4](README.md). Built today: see [document 02](02-Existing-Architecture-Audit.md). Authority: proposal until the owner accepts a decision record.

## 1. Purpose

Help one owner build durable wealth lawfully, mainly by **finding, checking, financing and improving small companies**, paying its own way with a product made from the same tools, and refusing most of what it sees. It never signs, borrows, pays or trades with real money by itself.

## 2. Starting point

A careful, very large trading research system that has never been deployed. Worth keeping: event log, clocks, trial counting, licence gate, risk rules, evidence habits. Worth stopping: more regions, agents, strategies, quantum work and documents.

## 3. Structure

```mermaid
flowchart TB
  O((Owner, phone, passkey))
  subgraph H[One host]
    IN[Intake: mail, files] --> CL[(Claims with labels)]
    GW[Model gateway: 8 roles, caps] --- IN
    CL --> DD[Deal desk: screen, value,<br/>finance, diligence, improve]
    RK[Risk rules] -. veto .-> DD
    DD --> CH[Challenger]
    CH --> AP[Approvals]
    LG[(Books by entity)] --> AP
    EV[(Hash-chained event log)]
    PT[Paper trading, frozen scope]
  end
  AP <--> O
  O --> W[Sellers, lenders, lawyers, customers]
  EV --> BK[(Copy at a second provider)]
```

## 4. Rules

1. Real acts are done by the owner. Silence is no.
2. Code computes, models read and draft, people sign.
3. Every figure has a label, a source and an age.
4. No purchase under 1.50 cover on verified earnings, under 1.00 after a 10% fall, or with less than a year of reserve in the worst single stress.
5. The guarantee stays under the owner's written number.
6. Caps are taken before spending.
7. Outside text can become a claim and nothing else.
8. Agents cannot merge, loosen limits, change tests or start agents.
9. Confidential content never enters the event log and goes to no vendor without permission.
10. What nobody uses is removed.

## 5. Parts

| Part | Reference |
|---|---|
| Mission, capabilities, versions A, B, C | [01](01-Platform-Mission.md), [06](06-Business-Capabilities.md), [05](05-Target-Architecture.md) |
| Intelligence and decisions | [07](07-Intelligence-Architecture.md), [08](08-Metacognition.md), [29](29-Decision-Intelligence.md), [85](85-Independent-Challenge.md) |
| Data, accounts, feeds, value of information | [14](14-Global-Data-Intelligence.md) to [26](26-Institutional-Memory.md) |
| Models and roles | [27](27-Agent-Organization.md), [28](28-Agent-Orchestration.md), [30](30-Advanced-AI.md), [31](31-Model-Routing.md) |
| Acquisition, financing, operation, exit | [45](45-Private-Equity-Architecture.md) to [69](69-Capital-Recycling.md) |
| Products and revenue | [70](70-Business-Creation.md), [71](71-Revenue-Generation.md) |
| Capital, risk, books | [41](41-Capital-Management.md) to [44](44-Financial-Accounting.md), [72](72-Enterprise-Capital-Allocation.md) |
| Trading research, quantum | [37](37-Strategy-Factory.md) to [40](40-Portfolio-Management.md), [36](36-Quantum-Architecture.md) |
| Engineering and self-improvement | [74](74-Capability-Expansion.md) to [84](84-Autonomous-SDLC.md) |
| Authority, security, law | [86](86-Autonomy-Authorization.md), [89](89-Security-Architecture.md), [90](90-Compliance-Governance.md) |
| Hosting, watching, recovery, cost | [87](87-Cloud-Infrastructure.md), [91](91-Observability-SRE.md), [92](92-Disaster-Recovery.md), [93](93-FinOps.md) |
| Phone | [95](95-Mobile-Command-Center.md) |
| Services, interfaces, events, tables | [102](102-Service-Catalog.md) to [105](105-Database-Design.md) |
| Plan and tasks | [107](107-Implementation-Roadmap.md), [108](108-Prioritized-Backlog.md) |

## 6. Numbers to remember

| Number | Meaning |
|---|---|
| $55 a month | Planned spend at the start |
| 1.50 | Lowest cover on verified earnings |
| 1,579,697 against 2,387,200 | What the example is worth to us against its asking price |
| 8 | Roles that use a language model |
| 28 | Tasks in the first wave |
| 19 of 100 | Readiness today |

## 7. First steps

Decide on this proposal. One host. Real listings. Fifty verdicts. Ten conversations. Then look again.

## 8. What would prove this blueprint wrong

- Eight weeks of listings hold nothing that passes: the region, the trade or the 1.50 rule is wrong.
- Buyers say the check is worthless.
- The owner does not want to run a company.
- A general agent does all of this for $20 a month. Then use that, and keep only the rules in section 4.

## 9. Relation to earlier blueprints

v14.0 and everything before it stay unchanged in `docs/blueprint`. This set reuses v14.0's locks, stages, doors and evidence rules, narrows the trading plan and adds the acquisition half. Where they conflict, v14.0 and the accepted decision records apply until the owner decides otherwise ([101](101-Architecture-Decisions.md), P2).
