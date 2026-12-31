# 27. Agent organization

> [Blueprint v4](README.md). Built today: 31 manifests, 30 assembled; rules in Rust and templates, ten or so may use the model gate, which is off. Authority: level 1 to 3, never above.

## Verdict

The brief names 79 agent responsibilities. **Eight roles need a language model. The rest are programs, checklists or people.** An agent is justified only when the input is messy text or an open question. Everything else is cheaper, faster and testable as code.

## Every requested responsibility, placed

`Service` is deterministic code. A role in **bold** is one of the eight. `Person` means the owner or a professional.

| Area | Responsibility | Placed with |
|---|---|---|
| Executive management | Executive orchestration | Service: runner and scheduler |
| | Strategic planning | Person, with a draft by **Analyst** |
| | Economic intelligence | Service: official series |
| | Objective management, performance management | Service: monthly page |
| | Resource allocation | Service: budgets; Person decides |
| Global intelligence | Data discovery, global research, economic analysis, geopolitical analysis, scientific research, technology research, opportunity discovery | **Researcher**, one question at a time |
| Data operations | Data acquisition, data validation, data governance | Service |
| | Account administration | Service: registry; Person signs up |
| | Connector development, data engineering | **Engineer** |
| AI and machine learning | Model discovery | **Researcher** |
| | Model development, feature engineering, model optimization | **Engineer** |
| | Model training, model evaluation, experiment management | Service |
| | Quantum research | Frozen |
| Investment management | Quantitative research | **Engineer** writes tests, Service runs them |
| | Fundamental research | **Reader** and **Analyst** |
| | Technical research, strategy validation, portfolio management, capital allocation, treasury management, financial execution monitoring | Service |
| Private equity and acquisitions | Deal origination, acquisition sourcing | Service: mail intake |
| | Acquisition screening | Service: rules; **Sorter** extracts |
| | Business valuation, transaction modeling, acquisition financing | Service: arithmetic |
| | Financial due diligence, operational due diligence, technology due diligence, commercial due diligence | **Reader** extracts, Service reconciles, Person signs |
| | Investor research, lender research | Service: tables; **Researcher** fills gaps |
| | Deal structuring, integration planning, exit planning | Service computes, **Drafter** writes, Person decides |
| | Portfolio operations, business transformation | Service monitors; Person acts |
| Business development | Product discovery, market research, commercial opportunity analysis | **Researcher** |
| | Business model development, pricing intelligence, sales operations | Person, with **Drafter** |
| | Product development | **Engineer** |
| | Revenue analytics, customer retention analysis | Service |
| Engineering | Enterprise architecture | Person, with **Analyst** |
| | Software engineering, platform engineering, DevOps, technical debt management, performance engineering | **Engineer** |
| | Code review | **Reviewer**, separate from the author |
| | Site reliability engineering, testing, release management | Service: CI, alerts, rollback |
| Governance | Financial risk, compliance, financial auditing, security monitoring, identity governance, change authorization | Service |
| | Independent validation | **Challenger** and an outside person |

Seventeen private equity agents become extraction, arithmetic and drafting.

## The eight roles, in full

| Attribute | Sorter | Reader | Researcher | Analyst |
|---|---|---|---|---|
| Purpose | Turn mail into listings | Turn files into claims | Answer one open question | Explain what computed results mean |
| Inputs | Cleaned mail | Classified pages | Question, value, budget | Claims, calculations |
| Outputs | Listing record | Figures with page positions | Claims with links | Draft findings, open questions |
| Tools | None | None | Web search and fetch, public only | None |
| Dependencies | Mail intake | Confidentiality flag | Discovery rules | Deal service |
| Model requirements | Small | Middle, reads images | Middle | Large |
| Memory | None between runs | None | Earlier answers, read | Deal record, read |
| Permissions | Propose claims | Propose claims in one deal | Propose public claims | Propose text |
| Resource budgets | 1 step, 1 minute | 2 passes a page | 30 steps, 20 minutes | 5 steps |
| Financial budgets | $0.01 a mail | $10 a deal room | $1 a question | $1 a memo |
| Execution frequency | On arrival | On upload | On request, at most 5 a day | Per deal passing the screen |
| Performance metrics | Fields right, on 50 cases | Errors per 100 figures | Claims confirmed by a second source | Objections it missed |
| Failure handling | Raw mail kept, person sorts | Page to a person | Partial answer marked | Memo without comment |
| Escalation criteria | Unknown sender type | Readings disagree | Paid source needed | Deciding claim unverified |
| Termination conditions | One output | All pages or budget | Answer or limits | One output |

| Attribute | Drafter | Challenger | Engineer | Reviewer |
|---|---|---|---|---|
| Purpose | Write letters, briefs, plans | Prove the conclusion wrong | Change code with tests | Find faults in changes |
| Inputs | Approved findings, template | Evidence, **without** the author's reasoning first | One task, acceptance test | Diff, requirement |
| Outputs | Draft marked unsent | Objections with evidence | Branch with results | Findings, block or pass |
| Tools | None | Calculator service, read-only claims | Repository, sandbox, tests | Read-only repository, tests |
| Dependencies | Analyst | Deal service | CI, guard | CI |
| Model requirements | Middle | Large, other vendor if possible | Large | Large, not the author's run |
| Memory | Owner's style notes | Past objections and how they ended | Repository | Repository |
| Permissions | Propose text | Can block a memo until answered | Write to own branch only | Can block a merge |
| Resource budgets | 3 steps | 10 steps | 3 attempts, 2 hours | 1 pass, 1 recheck |
| Financial budgets | $0.30 | $1.20 | Weekly plan share | $1 |
| Execution frequency | On request | Every memo, every money change | Queue | Every change |
| Performance metrics | Edits by the owner | Objections that proved right | Accepted without rework | Defects found later |
| Failure handling | Template used unfilled | Memo shows "not challenged" and cannot be approved | Branch kept, handoff note | Person reviews |
| Escalation criteria | Any legal wording | Fraud signs | Touches a protected area | Disagreement after one round |
| Termination conditions | One draft | Objections or none, reasons given | Tests pass or limits | One verdict |

Dollar budgets are planning values from [document 93](93-FinOps.md).

## Attributes shared by all deterministic services

Purpose: one calculation or record. Inputs and outputs: typed. Tools and model requirements: none. Memory: the event log. Permissions: own store only. Resource and financial budgets: a time limit; cents. Execution frequency: per event or by timer. Performance metrics: correct on golden cases. Failure handling: refuse and keep the last good state. Escalation criteria: refused twice. Termination conditions: returns or times out.

## What happens to the 30 existing agents

They are fixed rules that vote on synthetic trades. They stay for the paper runtime, are called "panel rules" in new documents, and get no successor.

```mermaid
flowchart LR
  MAIL --> SO[Sorter] --> SCR[Screen, code]
  SCR --> RD[Reader] --> REC[Reconcile, code]
  REC --> VAL[Value and finance, code]
  VAL --> AN[Analyst] --> CH[Challenger]
  CH --> DR[Drafter] --> OW((Owner))
  RS[Researcher] -.-> SCR & VAL
```

Rules against runaway behaviour are in [document 28](28-Agent-Orchestration.md): depth one, no agent creates agents, hard caps.
