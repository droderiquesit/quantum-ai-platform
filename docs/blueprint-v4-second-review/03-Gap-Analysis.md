# 03 — Gap Analysis

What is wrong, ranked, and where each finding is answered. The measurements
behind it are in [02](02-Existing-Architecture-Audit.md); the target that
closes the gaps is in [05](05-Target-Architecture.md); the order of work is
in [107](107-Implementation-Roadmap.md).

## 1. Verdict

- **The widest gap is not technical.** Direction was written in three places
  that disagree: the rules files, blueprint v14.0, and the brief this review
  answers. On 2026-12-30 the owner settled which governs: v14.0. What is left
  is narrower and still decides the order of work. Two of its rules wait for a
  record, and no route to income is open (section 3, `OD-20`, `OD-21`).
- **The second gap is evidence.** Nothing has run, earned or lost. The
  platform has 13,291 tests and no outcome.
- **The third gap is the brief's own centre.** Finding, checking, buying and
  operating a business has no code, no data model and no data source. One
  piece arrived on 2026-12-30: a screen that prices a business by the debt it
  can carry ([49](49-Business-Valuation.md)).
- **The excess is as important as the gaps.** Regional cells, an in-tree
  infrastructure stack, a 219,575-line composition crate and a quantum path
  are all carried by one person and none of them is on the path to the first
  dollar. They are deferred, not deleted.
- **What should not be done**: start building the acquisition plane on top of
  everything that exists. A lean runtime comes first, or the new work
  inherits the old cost.

## 2. What exists today

The inventory is document 02. This document adds only the comparison of the
three statements of direction, because the conflicts between them are
findings in their own right.

| Layer | What it says | Where |
|---|---|---|
| Rules files and accepted decisions | Paper trading is absolute. The users are the research and risk desk. Live orders, retail distribution and a trading venue are non-goals. Rust everywhere. Dependencies by allow-list | `CLAUDE.md`, `.claude/rules/`, ADR 0003, `docs/product/VISION.md` |
| Blueprint v14.0, the blueprint of record | Five locks instead of per-action approval. Earn first, by thirteen routes, one of which is buying small businesses at the last gate. Four doors to real money, each opened by the owner. Start lean | `docs/blueprint/source/algorik-master-blueprint-v14.0.md` sections 45, 47, 58, 59 |
| The brief | An enterprise that acquires and operates businesses, with that as "a primary business capability". Five autonomy levels with a protected list that always needs a person | `source/review-brief-2026-12-30.txt` sections 17 to 31 and 39 |

## 3. Conflicts between the three layers

The owner settled conflicts 1 and 7 on 2026-12-30, after this list was drawn
up ([decision-register.md](decision-register.md)). They stay in the table
because two older texts have not caught up.

Existing architectural decisions were treated as unverified proposals, the
ones this reviewer's predecessors wrote included. Where a decision survived,
the reason is stated; none is defended because of who made it.

| # | Conflict | Layers | This review's position | Owner decision |
|---|---|---|---|---|
| 1 | Who the platform is for, and whether acquisitions are in scope | Rules versus brief | **Settled**: in scope, as one engine of eight. Left to do: amend the non-goals in `CLAUDE.md` and the vision document | `OD-01` |
| 2 | Approval: v14.0 section 45.1 removes per-action approval; the brief's Level 5 requires it for a named list | v14.0 versus brief | The protected list wins for irreversible acts. That is v14.0's own test in section 45.2 | `OD-16` |
| 3 | Lock 2 forbids debt the owner is personally liable for, and section 47.1 lets a small business be bought only from 250,000 dollars of capital; programme lending requires a guarantee and starts far lower | v14.0 versus brief | Keep both as defaults; decide one capped, written exception per deal, or a narrower and later search | `OD-02` |
| 4 | Rust everywhere versus a research sandbox in another language | Rules versus v14.0 section 59.1 and the brief | Allow Python in a sandbox with no credentials and no authority | `OD-17` |
| 5 | Paper trading absolute versus Door 3 | Rules versus v14.0 | The rules govern. No venue credential or adapter in any version designed here | `OD-08` |
| 6 | Budget: 50 dollars a month, or 940 to 1,290, or up to 10,000 | v14.0 versus the November plan versus the brief | 250 dollars until the first income | `OD-06` |
| 7 | v14.0 governs but is not in the requirement register | v14.0 versus the register | **Settled**: v14.0 governs and is updated in place (ADR 0769); this set is advice. Whether its rows enter the register is open (`Q-02`) | `OD-07` |
| 8 | v14.0 starts small and ends the daily profit quota, but both wait for ADR 0768. Until then the cloud blueprint's placement and v13.0's quota stand | v14.0 versus the older editions ([02](02-Existing-Architecture-Audit.md) section 4.4) | v14.0 is right. Put these two rows in force by a record of their own | `OD-20` |
| 9 | The plan must earn, and v13.0 section 34.7 blocks outside customers until the owner records a decision. `CLAUDE.md` and the vision exclude them | v14.0 and brief versus v13.0 and rules | Open one named route, with real books for what it receives | `OD-21` |

```mermaid
flowchart TB
    R["Rules files and accepted ADRs"] -->|"govern"| D{"Conflict"}
    V["Blueprint v14.0"] -->|"is the record"| D
    B["The brief"] -->|"asks for more"| D
    D --> O["Owner decisions OD-01 to OD-21"]
    O --> A["ADR in docs/adr"]
    A --> N["Next blueprint edition or register rows"]
    D -.->|"until decided"| H["The stricter rule holds"]
```

## 4. Contracts

This document owns no events, paths or tables.

## 5. Brief coverage

### 5.1 The sixteen kinds of finding

The preamble asks for everything that falls under sixteen heads. Each head
has its principal findings here; the full ranked list is section 6.

| Kind | Principal findings | Answered in |
|---|---|---|
| Missing | The acquisition research plane; portfolio operations; an account registry; a relational store; document intake; enterprise risk; an approvals inbox | [45](45-Private-Equity-Architecture.md), [62](62-Portfolio-Company-Operations.md), [17](17-Account-Management.md), [23](23-Data-Architecture.md), [42](42-Financial-Risk.md), [95](95-Mobile-Command-Center.md) |
| Incorrect | `CLAUDE.md` and the vision state non-goals that v14.0 and the brief contradict. v14.0's Lock 2 cannot coexist with the financing route the brief names. The register reads as 680 complete things when none runs | Section 3; [55](55-Acquisition-Financing.md); [02](02-Existing-Architecture-Audit.md) |
| Incomplete | The learning loop: scoring exists and nothing calls it. The ledger: simulated money only. Authorization: spread over three crates | [32](32-Continuous-Learning.md), [44](44-Financial-Accounting.md), [86](86-Autonomy-Authorization.md) |
| Unnecessary | A daily profit quota, which v14.0 would end and which still stands (`OD-20`). A second web interface. A fleet of forty agent tasks for a platform with no user | [106](106-Repository-Structure.md), [95](95-Mobile-Command-Center.md), [27](27-Agent-Organization.md) |
| Redundant | Two operator interfaces. Several crates that each hold part of capital or approval. Three documents that each claim to be the direction | [80](80-Architecture-Optimization.md), section 3 |
| Overengineered | Seven regional cells and a peer mesh for simulated orders. An in-tree transport, storage engine and broker. A quantum path. Thirty-five Terraform modules for nothing deployed | [05](05-Target-Architecture.md), [36](36-Quantum-Architecture.md), [87](87-Cloud-Infrastructure.md) |
| Underengineered | Cost by cause. Document handling. Anything that touches a private company. The owner's side of approval: no hardware-backed step exists | [93](93-FinOps.md), [50](50-Financial-Due-Diligence.md), [19](19-Identity-Architecture.md) |
| Inefficient | 16 to 17 minutes of CI per change. 117,072 tokens to open a session. Every change rebuilds a 219,575-line crate's dependents | [94](94-Development-Efficiency.md), [80](80-Architecture-Optimization.md) |
| Unreliable | Unknown: nothing has run long enough to fail. Delivery depends on one vendor's sessions, whose limit stopped work twice in one day | [92](92-Disaster-Recovery.md), [94](94-Development-Efficiency.md) |
| Unscalable | The owner's attention: 1,584 register rows, 337 decision records and 1,084 commits in 25 days are more than one person can verify | [96](96-Improvement-Scheduler.md), [80](80-Architecture-Optimization.md) |
| Financially unsustainable | A running cost planned at 940 to 1,290 dollars a month against no income. Trading as the first income route, against the evidence v14.0 itself cites | [93](93-FinOps.md), [71](71-Revenue-Generation.md) |
| Technically unrealistic | Self-directed evolution without a judge the author cannot edit. Demonstrable benefit from quantum hardware at this scale. Full autonomy over acts that law requires a person to make | [75](75-Autonomous-Evolution.md), [36](36-Quantum-Architecture.md), [86](86-Autonomy-Authorization.md) |
| Insufficiently intelligent | No scored record of any forecast. Agents not ranked by track record. Confidence that is not checked against outcomes | [08](08-Metacognition.md), [13](13-Collective-Intelligence.md) |
| Insufficiently automated | The dull work is manual: reading alert mail, reconciling statements, renewing or cancelling accounts, weekly digests | [18](18-Email-Management.md), [96](96-Improvement-Scheduler.md) |
| Insufficiently governed | Public identifiers in the repository. A root file that asserts a waiver of approval. A development environment left without billing and without a teardown. No recorded review on 293 merged changes. No list of protected actions in code | `OD-10`, `OD-11`, [86](86-Autonomy-Authorization.md) |
| Insufficiently adaptable | New domains must enter a kernel that every crate depends on. No small composition root. One model vendor | [05](05-Target-Architecture.md), [31](31-Model-Routing.md) |

### 5.2 The review board

The brief names twenty-nine roles. One reviewer wore all of them, so the
independence of this review is in its method, not its headcount: evidence
classes, a checker that the author cannot argue with, and a challenge step
([85](85-Independent-Challenge.md)). Each role's findings are written where
that role would look.

| Role | Findings are in |
|---|---|
| Chief Executive Officer | [00](00-Executive-Summary.md), [01](01-Platform-Mission.md), [115](115-Executive-Recommendations.md) |
| Chief Operating Officer | [62](62-Portfolio-Company-Operations.md), [96](96-Improvement-Scheduler.md) |
| Chief Technology Officer | [05](05-Target-Architecture.md), [100](100-Technology-Selection.md) |
| Chief Artificial Intelligence Officer | [07](07-Intelligence-Architecture.md), [30](30-Advanced-AI.md), [31](31-Model-Routing.md) |
| Chief Data Officer | [14](14-Global-Data-Intelligence.md), [23](23-Data-Architecture.md), [24](24-Data-Governance.md) |
| Chief Quantum Computing Scientist | [36](36-Quantum-Architecture.md) |
| Chief Investment Officer | [37](37-Strategy-Factory.md), [40](40-Portfolio-Management.md), [72](72-Enterprise-Capital-Allocation.md) |
| Chief Financial Officer | [44](44-Financial-Accounting.md), [93](93-FinOps.md), [41](41-Capital-Management.md) |
| Chief Risk Officer | [42](42-Financial-Risk.md), [97](97-Failure-Scenarios.md) |
| Chief Information Security Officer | [89](89-Security-Architecture.md), [20](20-Secrets-Management.md) |
| Chief Research Scientist | [33](33-Scientific-Discovery.md), [35](35-Mathematical-Intelligence.md) |
| Private Equity Managing Partner | [45](45-Private-Equity-Architecture.md), [66](66-Private-Equity-Fund-Investing.md) |
| Investment Banking Managing Director | [49](49-Business-Valuation.md), [58](58-Transaction-Structuring.md) |
| Mergers and Acquisitions Director | [46](46-Business-Acquisition-Engine.md), [64](64-Mergers-and-Acquisitions.md) |
| Corporate Development Director | [47](47-Deal-Origination.md), [65](65-Roll-Up-Strategies.md) |
| Venture Capital Partner | [70](70-Business-Creation.md), [66](66-Private-Equity-Fund-Investing.md) |
| Business Acquisition Specialist | [48](48-Business-Discovery.md), [50](50-Financial-Due-Diligence.md) |
| Commercial Lending Specialist | [55](55-Acquisition-Financing.md), [56](56-Lender-Discovery.md) |
| Capital Markets Specialist | [57](57-Investor-Discovery.md), [69](69-Capital-Recycling.md) |
| Portfolio Operations Director | [62](62-Portfolio-Company-Operations.md), [67](67-Holding-Company-Management.md) |
| Business Transformation Director | [60](60-Business-Transformation.md), [61](61-Post-Acquisition-Planning.md) |
| Principal Enterprise Architect | [04](04-Enterprise-Architecture.md), [05](05-Target-Architecture.md) |
| Principal Software Architect | [102](102-Service-Catalog.md), [106](106-Repository-Structure.md) |
| Principal Platform Engineer | [87](87-Cloud-Infrastructure.md), [88](88-Network-Architecture.md) |
| Principal Quantitative Researcher | [35](35-Mathematical-Intelligence.md), [38](38-Backtesting.md) |
| Principal Machine Learning Engineer | [32](32-Continuous-Learning.md), [82](82-Model-Evolution.md) |
| Principal Data Engineer | [21](21-Custom-Data-Feeds.md), [23](23-Data-Architecture.md) |
| Principal Site Reliability Engineer | [91](91-Observability-SRE.md), [92](92-Disaster-Recovery.md) |
| Independent Technical Auditor | [02](02-Existing-Architecture-Audit.md), [99](99-Architecture-Scorecard.md), [110](110-Production-Readiness.md) |

### 5.3 Traceability

The brief asks for a complete requirements traceability matrix. It is
generated, not written: [requirements-matrix.md](requirements-matrix.md)
carries one row for each of the 393 requirements parsed from the brief, and
[111](111-Requirements-Traceability.md) explains how it is built and how it
relates to the repository's own 1,584-row register.

## 6. The twenty-five deficiencies that matter most

Ranked by consequence, not by effort to fix.

| # | Deficiency | Evidence | Answer |
|---|---|---|---|
| 1 | Nothing has run, earned or lost; every capability is unproven in the world | Deployment paused; no income | [107](107-Implementation-Roadmap.md) phase 1 |
| 2 | Three statements of direction disagree | Section 3 | `OD-01`, `OD-07`, `OD-16` |
| 3 | The acquisition and operating mission has one screen for a price, fed by hand, and no source, document reader, case record or operating model | Term scan in [02](02-Existing-Architecture-Audit.md); `qip-private-markets` | [45](45-Private-Equity-Architecture.md) to [69](69-Capital-Recycling.md) |
| 4 | Authority is spread across crates; v14.0's small kernel is not built; the approval model is contested | [102](102-Service-Catalog.md) | [86](86-Autonomy-Authorization.md) |
| 5 | Lock 2 contradicts the standard financing route | `R-62` | `OD-02`, [55](55-Acquisition-Financing.md) |
| 6 | The carrying cost of breadth taxes every change | 79 crates, 16 to 17 minutes of CI | [80](80-Architecture-Optimization.md) |
| 7 | Forecasts are not scored against outcomes, so learning has nothing true to learn from | v14.0 section 58.2 | [08](08-Metacognition.md), [32](32-Continuous-Learning.md) |
| 8 | No relational database; the workspace declined the protocol, and two accepted records hold that refusal | `qip-storage` head comment; ADR 0113; ADR 0707 | `BP4-D08`, `OD-19`, [23](23-Data-Architecture.md) |
| 9 | No document intake: the platform cannot read a tax return, a statement or a lease | No document lane in ingestion | [50](50-Financial-Due-Diligence.md), [21](21-Custom-Data-Feeds.md) |
| 10 | Risk covers the simulated market book only. Its limits include leverage, liquidity and concentration, and `qip-financial` holds a covenant type for credit the platform holds; nothing measures what the owner owes: runway, debt service, covenants, guarantees, fraud | `LimitKind`; `qip-financial/src/credit.rs` | [42](42-Financial-Risk.md) |
| 11 | No registry of accounts and subscriptions; data spend cannot be justified | v14.0 section 70 is unbuilt | [17](17-Account-Management.md), [22](22-Value-of-Information.md) |
| 12 | A public repository carries personal and account identifiers, a file that asserts a waiver of approval, and purchased template source whose licence forbids redistribution | Two files at the repository root; `vendor/templates` (`R-39`) | `OD-10` |
| 13 | Infrastructure is designed for a cost the platform cannot carry; the development environment was abandoned, not closed | `R-31`, `R-45` | [87](87-Cloud-Infrastructure.md), `OD-11` |
| 14 | Regional cells and a mesh solve a latency problem that simulated orders do not have | 115,188 lines under `edge/` | [106](106-Repository-Structure.md) |
| 15 | An in-tree protocol, storage and numerics stack rests on one maintainer | About 60,000 lines | [80](80-Architecture-Optimization.md) |
| 16 | The composition crate is 16% of the workspace | 219,575 lines | [05](05-Target-Architecture.md) |
| 17 | Real books do not exist | Ledger holds simulated money only | [44](44-Financial-Accounting.md) |
| 18 | Agent contribution is scored only for investment theses, on simulated outcomes; the roster has no cap | `manifests::roster()` builds 31 manifests where the crate text says eighteen; weights are adjusted in `qip-learning-engine/src/feedback.rs` | [27](27-Agent-Organization.md) |
| 19 | One model provider and no evaluation set per task | `qip-language-providers` | [31](31-Model-Routing.md) |
| 20 | Two web interfaces, no approvals inbox, no mobile flow | `qip-web`, portal, a README | [95](95-Mobile-Command-Center.md) |
| 21 | Governance documents exceed the capacity to keep them true | 1,584 rows, 337 records, 76 proposed | [80](80-Architecture-Optimization.md), `Q-03` |
| 22 | Delivery depends on one vendor's agent sessions | A session limit stopped work twice in one day (commit `5ab680f8`) | [94](94-Development-Efficiency.md) |
| 23 | Quantum work has no demonstrated benefit at this scale | `R-28` | [36](36-Quantum-Architecture.md) |
| 24 | No strategy has passed the proof ladder, and the cited evidence says the odds are poor | `R-32` | [37](37-Strategy-Factory.md), [71](71-Revenue-Generation.md) |
| 25 | Failure planning stops at the software: no scenario for a bad purchase, a covenant breach, a called loan or fraud in a seller's statements | No such scenario in the repository | [97](97-Failure-Scenarios.md) |

## 7. What the blueprint gets right

A review that only finds fault is not independent either. These are kept
without change, and the target architecture leans on them.

| Strength | Why it matters to the new mission |
|---|---|
| Three independent layers hold the paper boundary | The same pattern, structure before policy, is what the protected list needs |
| The hash-chained log and exact attribution | A lender, a buyer and a tax authority all ask "show me how you know" |
| Limits proven able to fire | The template for covenant and liquidity limits |
| Licence before use for every data source | Exactly the discipline listing and company data need |
| A classical baseline every time | The same rule generalizes: a simpler baseline for every clever method |
| Evidence quoted, never asserted | The reason this review could measure the repository at all |
| v14.0's stop conditions (sections 60.1 and 63), its rule of zero (section 46.1) and its lean start (section 58.3) | They are right; the gap is that they were not yet followed, and that the lean start waits for a signature (`OD-20`) |

## 8. Validation

- Every finding in section 6 names its evidence and the document that answers
  it. `bp4.py check` proves the links resolve.
- The findings are revisited at the first quarterly review
  ([96](96-Improvement-Scheduler.md)); a finding closed there cites the
  commit or the owner decision that closed it.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| The owner accepts the additions and declines the freeze. **This happened on 2026-12-30** | Every change still pays for the whole tree, and progress slows as it grows | Tiered checks and a shorter session start, which cost no scope ([80](80-Architecture-Optimization.md)) |
| The review is read as approval to act | Outreach or spending before the decisions are made | Every action above `L3` is gated; this set enables nothing |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-04 | The single statement of direction is now v14.0 section 73. Which of the older texts are amended to match it, and by whom? | Owner, for `CLAUDE.md`; a documentation session for the rest | Phase 0 |
