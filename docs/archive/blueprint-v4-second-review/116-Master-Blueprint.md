# 116 — Master Blueprint

The whole design on a few pages, by reference. The brief ends by asking for "a
comprehensive architecture that can evolve from a low-cost personal research
platform into a scalable, continuously learning, self-improving, financially
disciplined AI-powered investment, technology development, business acquisition
and operating enterprise". This page says how the parts fit, which rules hold in
all of them, and what decides when it grows. The blueprint in force is still
v14.0 (ADR 0769). This set is advice to it.

## 1. Verdict

- **The design is one small machine with strict habits, and room to grow.** One
  process, one database, one store of files. What makes it more than a program
  is what it refuses to do without the owner. Class `CONSOLIDATE`, priority
  `P0`, Phase 1.
- **It grows on evidence, never on ambition.** Version B begins when income
  covers Version A for three months, or a business is owned. Neither has
  happened.
- **Sixteen planes, 58 services, four new crates.** 34 of the services exist in
  some form today. In the two planes that would buy and run a business, two of
  thirteen services have begun.
- **Its weakest part is not technical.** Nobody outside has paid for anything
  it makes, and no delivery phase has income as its result (`Q-92`).
- **What should not be built:** a part whose only reason is that this page has a
  box for it.

## 2. What exists today

| Thing | State | Document |
|---|---|---|
| An eight-stage cycle that senses, reasons, sizes, simulates and scores | TESTED on simulated prices. Down since 2026-11-14 | [02](02-Existing-Architecture-Audit.md) |
| Three layers that keep it on paper, and a hash-chained record | TESTED | [39](39-Paper-Trading.md), [91](91-Observability-SRE.md) |
| A portal that installs on a phone | IMPLEMENTED. It cannot sign an approval | [95](95-Mobile-Command-Center.md) |
| A way to value a business and test the debt it can carry | IMPLEMENTED and tested since 2026-12-30. It works on figures typed in, and reads no papers | [49](49-Business-Valuation.md) |
| Finding, checking, financing, closing on and running a business | DOCUMENTED | [46](46-Business-Acquisition-Engine.md) |
| Anything a customer uses | Nothing | [71](71-Revenue-Generation.md) |

Scores, on one scale: the architecture as found 42.0, as revised 72.6; readiness
as found 20.3, today 22.1 ([99](99-Architecture-Scorecard.md)).

## 3. Design

### 3.1 The platform on one page

```mermaid
flowchart TB
    OWNER["The owner: decides, signs, pays, talks to people"]
    CTL["Command: Today, Approvals, Deals, Money, System"]
    subgraph FLOOR["The protected floor"]
        SEC["Authority: nineteen acts that need the owner"]
        RISK["Risk and the challenger: may only tighten"]
        OBS["The record: added to, never edited"]
    end
    subgraph KNOWING["Knowing"]
        DATA["Data: lawful, licensed, checked"] --> KNOW["Knowledge: who, what, when, from where"]
        KNOW --> RES["Research: a claim, a test, a verdict"]
        AI["Models: one door, capped, scored"] --> RES
        SIM["Simulation: what if, always against a simple answer"] --> RES
    end
    subgraph DOING["Doing"]
        FIN["Investing: on paper"]
        ACQ["Acquiring: find, value, finance, check"]
        OPS["Operating: companies, ventures, funds"]
    end
    ACCT["Books: eight pools; real and simulated never mixed"]
    ENG["Engineering: change, judge, release, repair"]
    OWNER -->|"signs one act at a time"| CTL
    CTL --> SEC
    RES -->|"a case with its doubts"| FIN
    RES --> ACQ
    RES --> OPS
    FIN --> RISK
    ACQ --> RISK
    OPS --> RISK
    RISK -->|"passes or tightens"| SEC
    SEC -->|"one act, one use"| ACCT
    ACCT --> OBS
    OBS -->|"what it cost and what it earned"| CTL
    ENG -.->|"may change this"| KNOWING
    ENG -.->|"may only propose here"| FLOOR
```

### 3.2 The sixteen planes

`svc.<plane>` names are those of [102](102-Service-Catalog.md). "Exist" counts
services with some code today.

| Plane | What it is for | Services: exist, new | In Version A | Main documents |
|---|---|---|---|---|
| `ctl` | Starts work, holds cases, shows the owner the state | 1, 2 | Yes | [95](95-Mobile-Command-Center.md), [96](96-Improvement-Scheduler.md) |
| `id` | Who acts; which outside accounts exist; how a secret is used | 2, 2 | Yes | [17](17-Account-Management.md) to [20](20-Secrets-Management.md) |
| `sec` | What needs the owner; what outside text may not do | 3, 0 | Yes | [86](86-Autonomy-Authorization.md), [89](89-Security-Architecture.md) |
| `data` | Lawful sources, documents, quality, what a source was worth | 4, 3 | Public sources and the owner's own papers | [14](14-Global-Data-Intelligence.md) to [24](24-Data-Governance.md) |
| `know` | Entities, relations in time, memory with its source | 1, 1 | In the one database | [25](25-Knowledge-Graph.md), [26](26-Institutional-Memory.md) |
| `res` | Hypotheses, trials, a sandbox without keys, the technology radar | 1, 2 | Yes | [33](33-Scientific-Discovery.md), [79](79-Technology-Intelligence.md) |
| `ai` | One door to every model; roles; scores; routing | 4, 0 | Rented models only | [27](27-Agent-Organization.md) to [32](32-Continuous-Learning.md) |
| `sim` | Twins and backtests | 2, 0 | Trading; deals as arithmetic | [34](34-Digital-Twins.md), [38](38-Backtesting.md) |
| `qnt` | Quantum experiments, each with its classical answer | 1, 0 | Simulator runs started by hand; the quarterly entry test begins in Version B | [36](36-Quantum-Architecture.md) |
| `fin` | Strategies, portfolios, simulated fills, a ticket for the owner | 3, 1 | On paper; no ticket before `OD-08` | [37](37-Strategy-Factory.md) to [43](43-Financial-Execution.md) |
| `risk` | Limits across everything owned; the argument against | 1, 2 | Yes | [42](42-Financial-Risk.md), [85](85-Independent-Challenge.md) |
| `acct` | The books, the pools, the cost of each result | 3, 0 | Three pools hold money | [41](41-Capital-Management.md), [44](44-Financial-Accounting.md), [72](72-Enterprise-Capital-Allocation.md), [93](93-FinOps.md) |
| `acq` | From a listing to a signed case | 2, 6 | Up to a case for the owner | [46](46-Business-Acquisition-Engine.md) to [59](59-Negotiation-Intelligence.md) |
| `ops` | Owned companies, ventures, funds, the holding company | 0, 5 | Ventures; the rest when something is owned | [60](60-Business-Transformation.md) to [71](71-Revenue-Generation.md) |
| `eng` | Changes, their judge, repair | 3, 0 | Yes | [74](74-Capability-Expansion.md) to [84](84-Autonomous-SDLC.md) |
| `obs` | Telemetry, the record, ten alerts | 3, 0 | Yes | [91](91-Observability-SRE.md), [92](92-Disaster-Recovery.md) |

### 3.3 The rules that hold everywhere

| Rule | What holds it in this design | Today |
|---|---|---|
| No real order leaves this software | Terraform, the start-up check, the type system; then no venue adapter in the default build ([39](39-Paper-Trading.md)) | Built and tested. The adapter's own address check is there since 2026-12-30 |
| Nineteen acts need the owner, each time | One signature from the owner's device, for one request ([86](86-Autonomy-Authorization.md)) | Designed |
| Nothing happens by silence | Every request lapses into no | Designed. v14.0 section 54.3 says "Silence means go" for some changes (`Q-298`) |
| A stop stays until a person lifts it | A stored state every job reads ([95](95-Mobile-Command-Center.md)) | Not true: a restart lifts it |
| Every figure names its source, its date and how sure it is | Four classes ([README](README.md)); licence checked before use ([24](24-Data-Governance.md)) | In this set. In code, for sources only |
| Real and simulated money cannot meet | Different types in the books ([44](44-Financial-Accounting.md)) | Partly |
| A cap stops the work | Budgets that refuse ([93](93-FinOps.md)) | Partly |
| The author of a change is not its judge | Another identity runs private tests ([81](81-Autonomous-Testing.md)) | Not in force: 293 merges, no recorded review |
| The record is added to and never edited | One hash chain ([91](91-Observability-SRE.md)) | Built and tested |
| Everything has a condition that ends it | Section 7 of each document, and the checkpoints of [97](97-Failure-Scenarios.md) | Written, not yet dated (`Q-50`) |

### 3.4 How it grows

| | A, Bootstrap | B, Growth | C, Enterprise |
|---|---|---|---|
| Begins | When the four open decisions of Phase 0 are made | Income covers A for three months, or a business is owned | Several companies or paying customers, and a measured limit |
| Shape | One process, one database, one store | Three processes, a managed database, a rehearsal copy | Several regions; the built and unused parts switched on, each by its own decision |
| Costs a month | $100 to $500 | $1,000 to $2,500 | $5,000 and up |
| Phases of [107](107-Implementation-Roadmap.md) | 0 to 17, 22, 24 | 18 to 21, 23, 25 | 26 |
| Goes back when | A stop condition is met | Income falls below cost for three months | A region or a plane fails its quarterly review |

The rules of 3.3 are the same in all three. Only the machinery changes
([05](05-Target-Architecture.md)).

## 4. Contracts

This page declares none. Paths are in [103](103-API-Contracts.md), events in
[104](104-Event-Schemas.md), tables in [105](105-Database-Design.md), services in
[102](102-Service-Catalog.md), decisions in [101](101-Architecture-Decisions.md)
and questions in [113](113-Open-Questions.md). Each is declared in one document
and indexed by script. The diagrams are listed in
[114](114-Architecture-Diagrams.md).

## 5. Brief coverage

### 5.1 "Do not optimize for:"

| Not this | What is counted instead |
|---|---|
| Number of agents | Three roles for the new work: a reader, an author, a challenger. A fourth needs the owner ([27](27-Agent-Organization.md)) |
| Number of technologies | Of 163 judged, 64 are on hold ([100](100-Technology-Selection.md)) |
| Model parameter counts | Success on the owner's own tasks for each dollar ([31](31-Model-Routing.md), [82](82-Model-Evolution.md)) |
| Architecture complexity | Nine fitness functions, each with a budget ([80](80-Architecture-Optimization.md)) |
| Volume of information collected | Decisions a source changed, for each dollar it cost ([22](22-Value-of-Information.md)) |
| Number of accounts | Accounts with an owner, a purpose and a renewal date. The others are closed ([17](17-Account-Management.md)) |
| Number of transactions | Whether each beat doing nothing ([73](73-Opportunity-Cost.md)) |
| Number of business acquisitions | No second before the first has met its plan for twelve months ([63](63-Business-Scaling.md), [64](64-Mergers-and-Acquisitions.md)) |
| Volume of generated software | Share of changes whose predicted effect was measured ([75](75-Autonomous-Evolution.md)) |

### 5.2 "Optimize for:"

| This | How it is judged |
|---|---|
| Sustainable economic value | Income over the full cost, the owner's hours included ([01](01-Platform-Mission.md)) |
| Risk-adjusted profitability | Return over the hurdle of its risk ([73](73-Opportunity-Cost.md)) |
| Capital preservation | Loss floors by pool. The protected reserve is never lent ([41](41-Capital-Management.md)) |
| Long-term wealth creation | What the owner holds after debt, tax and guarantees ([67](67-Holding-Company-Management.md)) |
| Business ownership | One company that pays its debt with room to spare ([55](55-Acquisition-Financing.md)) |
| Recurring cash flow | Months in a row that income covered cost ([71](71-Revenue-Generation.md)) |
| Operational excellence | One page a week for each company, and what changed because of it ([62](62-Portfolio-Company-Operations.md)) |
| Verified intelligence | Stated confidence against what happened ([08](08-Metacognition.md)) |
| Scientific discovery | Hypotheses written down first that then held ([33](33-Scientific-Discovery.md)) |
| Continuous improvement | The live version against a frozen copy, each quarter ([32](32-Continuous-Learning.md)) |
| Technical simplicity | Crates the new program links: fewer than twenty ([80](80-Architecture-Optimization.md), [106](106-Repository-Structure.md)) |
| Cost efficiency | Dollars for each finished decision ([93](93-FinOps.md), [94](94-Development-Efficiency.md)) |
| Adaptability | Events and paths that did not change when the machinery did ([05](05-Target-Architecture.md)) |
| Controlled autonomy | Protected acts done without a signature: none ([86](86-Autonomy-Authorization.md)) |
| Long-term sustainability | Months the present cash lasts, and dated points at which to stop ([97](97-Failure-Scenarios.md)) |

### 5.3 "The platform should continuously improve its ability to:"

An ability with no measure cannot be said to improve, so each has one. State as
in [115](115-Executive-Recommendations.md): TESTED and working on simulated
inputs, PARTLY built, or DESIGN only.

| Ability | Measured by | Today | Where |
|---|---|---|---|
| Understand its own limitations | Gap between confidence and outcome, by category | PARTLY | [08](08-Metacognition.md) |
| Discover knowledge gaps | Gaps found before they cost something, against after | PARTLY | [74](74-Capability-Expansion.md) |
| Acquire useful information | Decisions changed for each dollar | PARTLY | [16](16-Data-Procurement.md), [22](22-Value-of-Information.md) |
| Create authorized accounts | Accounts the owner opened from a complete case | PARTLY: one seed record | [17](17-Account-Management.md) |
| Manage credentials securely | Secrets an agent could read: none | PARTLY | [20](20-Secrets-Management.md) |
| Create custom data feeds | Days from a request to a feed that passes its checks | PARTLY | [21](21-Custom-Data-Feeds.md) |
| Research emerging technologies | Adopted because a test said so, of all tried | DESIGN | [79](79-Technology-Intelligence.md) |
| Invent new solutions | Ideas that beat the simple alternative, of all recorded | DESIGN | [33](33-Scientific-Discovery.md) |
| Discover investment opportunities | Strategies that pass on data they never saw | TESTED; none has passed | [37](37-Strategy-Factory.md) |
| Identify companies for sale | Those the owner would open, of each week's list | DESIGN | [48](48-Business-Discovery.md) |
| Evaluate business acquisitions | The same price twice from the same papers | PARTLY | [49](49-Business-Valuation.md) to [54](54-Legal-Due-Diligence.md) |
| Identify financing opportunities | Lenders whose answer matched the prediction | DESIGN | [56](56-Lender-Discovery.md) |
| Identify investor opportunities | Fits with a source and a date. Nobody is approached | DESIGN | [57](57-Investor-Discovery.md) |
| Develop acquisition strategies | Refusals that still look right a year later | DESIGN | [58](58-Transaction-Structuring.md) |
| Improve acquired companies | Change against a baseline taken first, net of cost | DESIGN | [60](60-Business-Transformation.md) |
| Operate portfolio businesses | Room left under each promise to a lender | DESIGN | [62](62-Portfolio-Company-Operations.md) |
| Scale successful businesses | Cash that growth ties up, against cash it returns | DESIGN | [63](63-Business-Scaling.md) |
| Develop new products | A payment before the product was built | DESIGN | [70](70-Business-Creation.md) |
| Evaluate private equity investments | Return to the owner after every fee, against an index | DESIGN | [66](66-Private-Equity-Fund-Investing.md) |
| Allocate capital intelligently | Uses that beat Treasury bills after risk, of all chosen | PARTLY, on simulated capital | [72](72-Enterprise-Capital-Allocation.md) |
| Manage financial risk | Limits shown able to fire: all of them | PARTLY: markets, not obligations | [42](42-Financial-Risk.md) |
| Improve its own AI models | Better than the frozen copy in the next quarter | DESIGN | [82](82-Model-Evolution.md) |
| Discover and repair software defects | Defects that reached `main`; hours to a repair | PARTLY | [77](77-Autonomous-Bug-Repair.md) |
| Develop new functionality | Features still used after 30 days, of all shipped | PARTLY | [78](78-Autonomous-Feature-Development.md) |
| Optimize infrastructure | Cost and minutes of the night's work | DESIGN | [87](87-Cloud-Infrastructure.md) |
| Reduce operating expenses | Dollars for the same result, against last quarter | DESIGN | [93](93-FinOps.md) |
| Preserve institutional knowledge | Last year's question answered from a restored copy | PARTLY | [26](26-Institutional-Memory.md), [92](92-Disaster-Recovery.md) |

One of 27 is tested, twelve are partly built, and fourteen are design.

### 5.4 The directive, line by line

| The brief | What was done |
|---|---|
| "Be intellectually independent, technically rigorous, economically disciplined and brutally honest." "Challenge my assumptions." | The assumptions refused are listed with their arithmetic in [03](03-Gap-Analysis.md) and [115](115-Executive-Recommendations.md). Where this review leaned on another one, [99](99-Architecture-Scorecard.md) says so |
| "Every material improvement must be measurable, evidence-based, reproducible, auditable and appropriately authorized." | Measurable: 5.1 to 5.3 name one figure each. Evidence-based: four classes of evidence. Reproducible: every generated table has a script and an input file. Auditable: the record of [91](91-Observability-SRE.md). Appropriately authorized: the levels of [86](86-Autonomy-Authorization.md) |
| "Begin by inspecting the existing blueprint." | [02](02-Existing-Architecture-Audit.md) says what was read, measured and not reached; [audit-progress](audit-progress.md) keeps the log |
| "Complete the independent review and revised architecture." | 117 documents and what is still open in [113](113-Open-Questions.md) |
| "Preserve all original materials." | No earlier blueprint was changed or removed. All original materials stand, v14.0 and every edition before it |
| "During this review do not create external accounts, contact business owners, contact investors, submit loan applications, execute trades, purchase services, provision paid infrastructure or enter financial commitments." | None was done |

## 6. Controls and authorization

A plane may use another only through the contracts of section 4. Three things
stay apart in every version: who proposes, who argues against, and who signs. A
change to a rule in 3.3 is a change to governing objectives, so it is `L5`.

## 7. Cost and value

The recommended budget is $250 a month ([93](93-FinOps.md)). That is $3,000 a
year, what $67,265 would earn in Treasury bills at 4.46% (`R-33`). So the
question for every part is whether it earns more than leaving it out. **Value
hypothesis:** one bad purchase avoided, or one paying customer, covers years of
Version A. **Stop condition:** the checkpoints at months 3, 6, 9 and 12 of
[97](97-Failure-Scenarios.md).

## 8. Validation

`python3 docs/blueprint-v4-second-review/tools/bp4.py check` proves that every item of the
brief is named, that numbers add up and that each contract is declared once. It
cannot prove that a design is right. Three things would: a stranger's payment, a
memo that a real buyer's accountant agrees with, and a year in which the record
of forecasts beat a simple rule.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| This page is read as permission | Parts are built because they are drawn | It grants nothing. Phases and decisions do |
| Two sets of advice and one blueprint in force | Three sources of truth | The register holds what the owner accepted; the rest is history |
| The first business fails | It takes years of savings with it, not the platform | The price cap, the guarantee cap and the evidence come first ([55](55-Acquisition-Financing.md)) |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-94 | Which recommendations does the owner accept, and who writes them into v14.0? The proposal is one change for each accepted point, with its decision record, and no new edition | Owner | Recommendation 12 of [115](115-Executive-Recommendations.md) |
