# Two reviews of one brief

Two sessions got the same brief. Each wrote 117 documents: FIRST is [`blueprint-v4`](../blueprint-v4/README.md), SECOND is [this folder](README.md).
Both are advice. Blueprint [v14.0](../blueprint/source/algorik-master-blueprint-v14.0.md) governs, with [the owner's decisions of 2026-12-30](../blueprint/owner-decisions-2026-12-30.md) ([ADR 0769](../adr/0769-v14-governs-scope-and-architecture-the-full-vision-is-kept-and-building-is-separated-from-switching-on.md)).

## 1. Verdict

- **They agree on most of what matters.** Section 2 lists 26 shared answers. The core is short. The platform is careful, very large and used by nobody. Its first useful product is a reasoned no to a bad purchase. No outside act happens without the owner.
- **Their agreement is stronger than one opinion and weaker than two people.** Models of one vendor wrote both. The scores were close before SECOND had read FIRST's: 45, 76 and 19 against 42.7, 72.5 and 23.5 ([99](99-Architecture-Scorecard.md)).
- **The largest difference is settled.** Each asked the owner to do less: FIRST a narrower purpose, SECOND a freeze. The owner declined both. The scope stays whole, and building is separate from switching on.
- **Twelve differences wait for the owner** (section 3.2). Start with the public repository (`OD-10`), because anyone can copy it today. Then the budget (`OD-06`), the small start (`OD-20`) and the guarantee (`OD-02`).
- **Follow FIRST** on a version by hand in four weeks, on starting numbers for a first business, on a margin above the lender's floor, and on how the paper boundary holds. This set has since taken all four, and sixteen smaller points (section 4).
- **Follow SECOND** on what was deployed, what the tests prove, the stop switch, the loan terms and the public repository.
- **Neither knows whether anyone will pay.** Both want ten conversations with possible customers before anything is built to sell ([115](../blueprint-v4/115-Executive-Recommendations.md), [71](71-Revenue-Generation.md)). Those cost no money.

Marks: [V] checked against a named source, [E] estimate, [A] assumption, [U] not known. A figure without a mark is copied from the linked document and has the class it has there.

## 2. Where both arrive at the same answer

| Point | FIRST says | SECOND says |
|---|---|---|
| State today | Careful, very large ([116](../blueprint-v4/116-Master-Blueprint.md)), never used ([00](../blueprint-v4/00-Executive-Summary.md)) | A careful laboratory that has never worked in the world ([00](00-Executive-Summary.md)) |
| What raises readiness | Use. A design on paper earns nothing ([99](../blueprint-v4/99-Architecture-Scorecard.md)) | Use. Documents add nothing ([99](99-Architecture-Scorecard.md)) |
| First product | A daily verdict on real businesses for sale ([107](../blueprint-v4/107-Implementation-Roadmap.md)) | A valuation memo a stranger can reproduce ([107](107-Implementation-Roadmap.md)) |
| What sets the price | Almost always what verified cash can repay ([49](../blueprint-v4/49-Business-Valuation.md)) | The price the debt can carry, after the owner is paid ([49](49-Business-Valuation.md)) |
| The ordinary deal | "A typical listing cannot carry a typical loan" ([55](../blueprint-v4/55-Acquisition-Financing.md)) | The median deal covers its loan 1.23 times. The lender wants 1.25 ([55](55-Acquisition-Financing.md)) |
| Loan terms | 10% equity, half of it from the buyer. Cover 1.25. Loan at most $5 million. Rate at most 10.25% today ([55](../blueprint-v4/55-Acquisition-Financing.md)) | The same, and read in the agency's own rulebook ([55](55-Acquisition-Financing.md) section 3.3, `R-58` to `R-65`). The fee was read in its notice, and FIRST's row S13 agrees with it (`R-56`) |
| Buying with little cash | "A small deposit on a large personal debt" ([55](../blueprint-v4/55-Acquisition-Financing.md)) | The least cash, $21,049, sits under the largest guarantee, $378,888 ([55](55-Acquisition-Financing.md)) |
| Finding listings | Alert mail and public files. No crawling ([48](../blueprint-v4/48-Business-Discovery.md)) | The same, once each site's terms are read ([48](48-Business-Discovery.md), `OD-15`) |
| Contact with people | The platform drafts, the owner sends ([18](../blueprint-v4/18-Email-Management.md)) | The same ([18](18-Email-Management.md)) |
| Money from others | A securities lawyer before the first message ([57](../blueprint-v4/57-Investor-Discovery.md)) | The same. "Never" is a complete answer ([57](57-Investor-Discovery.md), `OD-14`) |
| Who may do what | Five levels, nineteen protected acts, silence is never consent, five weighty requests a week at most ([86](../blueprint-v4/86-Autonomy-Authorization.md)) | The same four rules ([86](86-Autonomy-Authorization.md), [95](95-Mobile-Command-Center.md)) |
| Trading as income | Last of seven ideas ([71](../blueprint-v4/71-Revenue-Generation.md)) | Not a first route ([71](71-Revenue-Generation.md)) |
| Proving a strategy | Every trial counted, unseen data, then paper, then shadow ([37](../blueprint-v4/37-Strategy-Factory.md)) | The same ladder ([37](37-Strategy-Factory.md)) |
| Quantum | No economic benefit today. The ordinary way first ([36](../blueprint-v4/36-Quantum-Architecture.md)) | No benefit at this size. A tie goes to the ordinary answer ([36](36-Quantum-Architecture.md)) |
| Model calls | One gateway. The cap is taken before the call ([31](../blueprint-v4/31-Model-Routing.md)) | One gateway. A budget that stops work ([31](31-Model-Routing.md)) |
| Agents | Programs first. An agent cannot start an agent ([27](../blueprint-v4/27-Agent-Organization.md), [28](../blueprint-v4/28-Agent-Orchestration.md)) | Programs first. A helper cannot start a helper ([27](27-Agent-Organization.md), [28](28-Agent-Orchestration.md)) |
| Learning | Real outcomes are the bottleneck ([32](../blueprint-v4/32-Continuous-Learning.md)) | Much is measured, almost nothing changes from it ([32](32-Continuous-Learning.md)) |
| Who judges a change | Never its author ([81](../blueprint-v4/81-Autonomous-Testing.md)) | Never its author ([81](81-Autonomous-Testing.md)) |
| Self-repair | Tested steps only, never money or authority ([83](../blueprint-v4/83-Self-Healing.md)) | Reviewed steps only, never money, access or trust ([83](83-Self-Healing.md)) |
| Accounts, mail, secrets | The owner signs up. Mail only comes in. No agent reads a secret ([17](../blueprint-v4/17-Account-Management.md), [18](../blueprint-v4/18-Email-Management.md), [20](../blueprint-v4/20-Secrets-Management.md)) | The same three rules ([17](17-Account-Management.md), [18](18-Email-Management.md), [20](20-Secrets-Management.md)) |
| Paid data | Only for a named decision ([16](../blueprint-v4/16-Data-Procurement.md), [22](../blueprint-v4/22-Value-of-Information.md)) | The same ([16](16-Data-Procurement.md), [22](22-Value-of-Information.md)) |
| Knowledge | Every fact keeps its source. No graph database ([25](../blueprint-v4/25-Knowledge-Graph.md)) | The same ([25](25-Knowledge-Graph.md)) |
| Phone | One web app, approval by passkey ([95](../blueprint-v4/95-Mobile-Command-Center.md)) | The same ([95](95-Mobile-Command-Center.md)) |
| Recovery | A restore on an empty machine every month ([92](../blueprint-v4/92-Disaster-Recovery.md)) | The same ([92](92-Disaster-Recovery.md)) |
| After a sale | Wait 90 days before anything large ([69](../blueprint-v4/69-Capital-Recycling.md)) | Ninety days in Treasury bills ([69](69-Capital-Recycling.md)) |
| A year without income | Decisions at months 3, 6, 9 and 12 ([97](../blueprint-v4/97-Failure-Scenarios.md)) | The same four dates ([97](97-Failure-Scenarios.md)) |

## 3. Where they differ

A row marked **Taken** shows what SECOND said before. It has adopted FIRST's answer since.

### 3.1 Already settled by the owner

| Point | FIRST | SECOND | Which to follow, and why |
|---|---|---|---|
| Purpose | A tool that helps one person buy a small company well ([00](../blueprint-v4/00-Executive-Summary.md)) | Freeze what the new work does not need (first draft, [register](decision-register.md)) | Neither. The whole scope stays. Buying a business is one engine of eight (`OD-01`, ADR 0769) |
| Order of work | Real listings 4th, first sale 9th, paper trading 15th ([107](../blueprint-v4/107-Implementation-Roadmap.md)) | Sourcing, then valuation. An income test runs beside them ([107](107-Implementation-Roadmap.md)) | Delivery phases 0 to 18 are the plan of record. [107](107-Implementation-Roadmap.md) section 3.5 maps to them. Still open: no phase has income as its result (`Q-92`) |
| Crates nothing uses | Remove seven ([106](../blueprint-v4/106-Repository-Structure.md)) | Keep all, run their tests less often ([106](106-Repository-Structure.md)) | Connect them (v14.0 section 75). Two are connected since, five are not [V] |
| Quantum work | Freeze it, look once a year ([36](../blueprint-v4/36-Quantum-Architecture.md)) | Small capped research, a test each quarter from Version B ([36](36-Quantum-Architecture.md)) | The freeze was declined. v14.0 section 57.1 wants the test every quarter. Neither spends on hardware |
| Where deal code lives | Two new crates ([106](../blueprint-v4/106-Repository-Structure.md)) | The existing `qip-private-markets`, and four other new crates ([106](106-Repository-Structure.md)) | SECOND. That crate is on `main`, and v14.0 section 75 did not take the separate deal desk |

### 3.2 Waiting for the owner

| Point | FIRST | SECOND | Which to follow, and why |
|---|---|---|---|
| Public repository | Not mentioned | It shows identifiers and 971 purchased files. Make it private ([90](90-Compliance-Governance.md)) | SECOND. `OD-10`, first. It has a price: about $46 a month of pipeline time, or $11 with a smaller gate, and SECOND says to double both [E] ([94](94-Development-Efficiency.md) section 3.5) |
| Monthly budget | $55 of a $100 plan. Later $202 of a $250 plan ([93](../blueprint-v4/93-FinOps.md)) | $250: 100 build, 75 models, 35 machine, 0 data, 40 reserve ([93](93-FinOps.md)) | `OD-06`. FIRST leaves out the coding subscription. Without building and reserve it is $55 against $110 [E] |
| The small start | Assumed ([05](../blueprint-v4/05-Target-Architecture.md)) | v14.0 asks for it, but three regions are still the written start ([02](02-Existing-Architecture-Audit.md) section 4.4) | `OD-20`. A short record puts the small start in force and ends the daily profit quota. FIRST did not see this |
| Personal guarantee | Allowed, up to a written loss number ([55](../blueprint-v4/55-Acquisition-Financing.md)) | Lock 2 of v14.0 forbids it, and section 47.1 allows a purchase only from $250,000 of capital ([02](02-Existing-Architecture-Audit.md) section 4.4) | `OD-02`. Default: both rules stand. FIRST saw neither clash |
| First machine | One 8 GB low-cost server, about $10 ([87](../blueprint-v4/87-Cloud-Infrastructure.md)) | One 4 GB machine in a new, empty project of the present cloud. Ceiling $35, price not read ([87](87-Cloud-Infrastructure.md)) | `OD-18`. SECOND pays more and stores no key. Until then all work is local, as the plan of record says |
| Database | Files and the event log. PostgreSQL later, as a copy ([05](../blueprint-v4/05-Target-Architecture.md), [105](../blueprint-v4/105-Database-Design.md)) | PostgreSQL from the start, for new records ([05](05-Target-Architecture.md)) | `OD-19`. Accepted records refuse PostgreSQL today ([101](101-Architecture-Decisions.md)). FIRST's way needs no new record, so use it until the owner decides |
| Releases and new connections | The owner taps each one ([86](../blueprint-v4/86-Autonomy-Authorization.md)) | An independent judge decides and the owner is told ([86](86-Autonomy-Authorization.md), `Q-16`) | FIRST, until a judge exists. Today none does ([81](81-Autonomous-Testing.md)). **Taken** ([84](84-Autonomous-SDLC.md) section 3.5). Settle the rest with `OD-16` |
| Outside investors | People who know the owner are "the realistic answer" ([57](../blueprint-v4/57-Investor-Discovery.md)) | $105,247 from others cuts the guarantee by 22% and the owner's yearly cash by 69% [E] ([57](57-Investor-Discovery.md)) | `OD-14`. Judge it with SECOND's sum |
| A good first business | Revenue $0.5m to $3m, verified earnings $150k to $750k, seven knock-out rules ([47](../blueprint-v4/47-Deal-Origination.md)) | Nine screens and two profiles. The owner sets the numbers ([46](46-Business-Acquisition-Engine.md), [48](48-Business-Discovery.md)) | `OD-04`, `OD-05`. Until then FIRST's numbers, as [A]. **Taken** |
| Safety margin on a loan | Cover 1.50, still 1.00 after a 10% fall in revenue, twelve months of reserves ([55](../blueprint-v4/55-Acquisition-Financing.md)) | Cover 1.25, and 1.0 in the worst single stress ([42](42-Financial-Risk.md)) | FIRST. 1.25 protects the lender, not the owner. **Taken** as [A], and put to the owner as `Q-380` |
| First income | A paid screening tool. Contests second ([71](../blueprint-v4/71-Revenue-Generation.md)) | A fixed-price service for one small business. Contests as an exam ([71](71-Revenue-Generation.md)) | SECOND first: it needs a buyer and no software. Then FIRST's tool. Both wait until the owner opens a route to income (`OD-21`) and picks one (`Q-14`) |
| Models | Two vendors, $35 a month ([31](../blueprint-v4/31-Model-Routing.md), [93](../blueprint-v4/93-FinOps.md)) | One vendor in Version A, $75 a month ([31](31-Model-Routing.md), [93](93-FinOps.md)) | `OD-06` for the money, `Q-09` for a second vendor |

### 3.3 Settled by evidence or by rule

| Point | FIRST | SECOND | Which to follow, and why |
|---|---|---|---|
| Scores: before, design, readiness | 45, 76, 19 ([99](../blueprint-v4/99-Architecture-Scorecard.md)) | 42.0, 72.6, 22.1 ([99](99-Architecture-Scorecard.md)) | Neither. Each judged its own design. SECOND changed forty scores after it read FIRST's, so its first draft is the independent one |
| Time to the first product | Ten weeks of evenings for 28 tasks. Or four weeks with a spreadsheet ([107](../blueprint-v4/107-Implementation-Roadmap.md)) [A] | 21 to 34 weeks, $1,213 to $1,961 ([107](107-Implementation-Roadmap.md)) [E] | Start FIRST's four weeks by hand. **Taken** ([107](107-Implementation-Roadmap.md) section 3.6). Plan with SECOND's range: it includes a cost ledger, signed approvals and an income test |
| Break-even | $80 to $88 a month ([93](../blueprint-v4/93-FinOps.md)) | $357 of sales at a 70% margin [A] ([93](93-FinOps.md)) | SECOND, for cash. FIRST's is a rule: fixed costs take at most a quarter of net income. It says itself that covering cost needs the whole planned spend |
| Services | Twelve, in at most three processes ([102](../blueprint-v4/102-Service-Catalog.md)) | 58, in one process ([102](102-Service-Catalog.md)) | The same idea in different units. Count processes: one is enough |
| Model roles | Eight ([27](../blueprint-v4/27-Agent-Organization.md)) | Three new ones: reader, author, challenger ([27](27-Agent-Organization.md)) | Start with three. Split one when a measurement asks for it. The cap is `Q-112` |
| Example deal | Invented. Earnings $640,000, verified $430,000. Asked $2,387,200, 3.73 times. Cover 1.04. Most to pay $1,579,697 ([49](../blueprint-v4/49-Business-Valuation.md), [55](../blueprint-v4/55-Acquisition-Financing.md)) | The market's median. Earnings $155,921. Price $420,987, 2.7 times. Cover 1.26, or 1.23 with the fee and today's top rate. Most to pay $412,606 ([55](55-Acquisition-Financing.md)) | Compare the rules, never the prices. FIRST uses sales above $1 million and takes off a manager. SECOND uses the median and pays the owner $80,000 [A] |
| What breaks that deal | Revenue 10% lower: cover 0.76 at the asked price, 1.09 at the lower one ([55](../blueprint-v4/55-Acquisition-Financing.md)) | Earnings 10% lower: 1.00. 20% lower: 0.74. Owner paid $100,000: fails at every rate ([55](55-Acquisition-Financing.md)) | Use both tests. A tenth of revenue costs more than a tenth of earnings |
| Reading a seller's papers | The model returns figures, each with its page ([27](../blueprint-v4/27-Agent-Organization.md), [50](../blueprint-v4/50-Financial-Due-Diligence.md)) | The model says where a figure stands. Code reads it there ([50](50-Financial-Due-Diligence.md)) | SECOND. A rule in force and the code refuse a number from a model [V]. Keep FIRST's second reading |
| Paper boundary | The trading loop takes only the simulated venue, by type ([02](../blueprint-v4/02-Existing-Architecture-Audit.md)) | One last path that the code could not close, it said ([39](39-Paper-Trading.md)) | FIRST [V]. **Taken**. See section 6 |
| Stop switch | Built, untried in operation ([110](../blueprint-v4/110-Production-Readiness.md)) | Built, and a restart lifts it ([95](95-Mobile-Command-Center.md)) | SECOND [V]: `docs/ops/RUNBOOK.md` line 265. Mend it before anything runs |
| Past deployments | It "has never been deployed" ([116](../blueprint-v4/116-Master-Blueprint.md)) | Development came up on 13 of 66 tries, last on 2026-11-14 ([02](02-Existing-Architecture-Audit.md)) | SECOND read the code host's history. FIRST read the tree. Nothing runs today |
| What the tests prove | "Plenty" of unit tests ([81](../blueprint-v4/81-Autonomous-Testing.md)) | 155 of 2,407 acceptance tests cannot fail. Seven of eight behind a deployment gate cannot ([109](109-Testing-Strategy.md)) | SECOND counted. Those eight were read again for this page, and it is right [V] |
| The judge | Hidden answers, the author sees pass or fail, ten invented deals ([81](../blueprint-v4/81-Autonomous-Testing.md)) | A second private repository, proved first with 59 planted changes ([81](81-Autonomous-Testing.md)) | Both. The ten deals first, because they are cheap. The judge needs a change to ADR 0124 (`Q-320`) |
| Proof of a strategy | Costs doubled in a second run. A second program checks the backtester. 90 days on paper ([38](../blueprint-v4/38-Backtesting.md), [37](../blueprint-v4/37-Strategy-Factory.md)) | Seven stages in code. Each gate recomputes its evidence ([37](37-Strategy-Factory.md), [38](38-Backtesting.md)) | SECOND's ladder with FIRST's checks. **Taken**. No strategy has passed. Real trading is `OD-08` |
| Proof of learning | Checked after 30 days. Frozen copy yearly ([75](../blueprint-v4/75-Autonomous-Evolution.md)) | Checked after thirty and sixty days. Frozen copy each quarter ([75](75-Autonomous-Evolution.md)) | SECOND. v14.0 section 51.9 says every quarter |
| A model vendor is gone | A 72-hour test once a year ([31](../blueprint-v4/31-Model-Routing.md)) | A queue, and no test ([31](31-Model-Routing.md)) | FIRST's test at v14.0's pace: every quarter (section 55.4). **Taken** |
| Limits on self-repair | Three restarts an hour, ten steps a week ([83](../blueprint-v4/83-Self-Healing.md)) | Three automatic actions a day ([83](83-Self-Healing.md)) | Both limits together [A] |
| Money for data | $40 in the $250 plan ([93](../blueprint-v4/93-FinOps.md)) | Nothing before the $500 scenario ([16](16-Data-Procurement.md)) | SECOND, until a live deal needs a court record |
| Memory of facts | Claims in files ([25](../blueprint-v4/25-Knowledge-Graph.md)) | Today's graph forgets at a restart, and a merge cannot be undone ([25](25-Knowledge-Graph.md)) | Mend what SECOND found. Where it is stored is `OD-19` |
| Phone screens | Today, Deals, Money, Machine ([95](../blueprint-v4/95-Mobile-Command-Center.md)) | Five screens, with approvals apart ([95](95-Mobile-Command-Center.md)) | Either. Keep SECOND's warning that a passkey does not show what it signs |
| Data that may be lost | One hour of the log ([92](../blueprint-v4/92-Disaster-Recovery.md)) | One day ([92](92-Disaster-Recovery.md)) | FIRST, if the hourly copy stays at $1 to $2 a month. **Taken** with that condition. Keep it outside the main account, which was lost in November (`OD-11`) |
| Ways to fail | 82 ([97](../blueprint-v4/97-Failure-Scenarios.md)) | 88, eleven of them existential ([97](97-Failure-Scenarios.md)) | One list: SECOND's, because its gates and backlog use it |
| Gates | Four, none passed ([110](../blueprint-v4/110-Production-Readiness.md)) | 35: three have evidence, five have part of it ([110](110-Production-Readiness.md)) | SECOND's 35, with FIRST's list of who confirms a purchase |

### 3.4 What neither set answers

- Whether anyone will pay for anything.
- Who would run a company, with what capital, and whether they qualify for a loan (`OD-03`, `OD-04`, `OD-05`).
- The rate a lender would quote (`R-40`) and the lawyer's price (`R-42`).
- What the coding subscription (`R-43`) and the first machine (`Q-350`) cost.
- Whether listing sites let software read their alert mail (`R-46`).
- Whether any strategy beats an index fund after costs.
- What a person who has bought a small company would say about either set.

## 4. What this set took from FIRST

All twenty were taken on 2026-12-30, after the comparison was written. Every number among them is [A] unless it says otherwise.

1. **Starting numbers and seven knock-out rules**, such as one customer above 35% of revenue without a long contract ([47](../blueprint-v4/47-Deal-Origination.md)). Into [48](48-Business-Discovery.md) section 5.5 and [46](46-Business-Acquisition-Engine.md) section 3.2. Five of the seven, because this set had the other two.
2. **One more screen:** would its customers still pay if a capable AI agent cost them $200 a month? ([47](../blueprint-v4/47-Deal-Origination.md)). Into [48](48-Business-Discovery.md) section 5.3.
3. **A table of what flips the verdict:** price, revenue, a manager's pay ([10](../blueprint-v4/10-Counterfactual-Intelligence.md)). Into the memo of [46](46-Business-Acquisition-Engine.md) section 3.3, which had the question and no numbers.
4. **The owner's own margin:** 1.50, 1.00 after a 10% fall in revenue, twelve months of reserves ([55](../blueprint-v4/55-Acquisition-Financing.md)). Into `EL-04` and `EL-05` of [42](42-Financial-Risk.md), and a new column in [55](55-Acquisition-Financing.md): at 1.50 the median deal is worth 323,284 dollars at most [E].
5. **Discounts on promised gains:** 90% of a signed saving, 60% of a cost cut, 50% of a price rise, 20% of new sales ([60](../blueprint-v4/60-Business-Transformation.md)). Into [60](60-Business-Transformation.md) section 3.2, for the plan. The price still counts none.
6. **The roll-up sum with managers paid:** a gain of $1,144,000 becomes a loss of $348,000 ([65](../blueprint-v4/65-Roll-Up-Strategies.md)). Into [65](65-Roll-Up-Strategies.md) section 3.3, with this set's own sum beside it: a manager at 83,337 dollars a business takes the whole gain [E].
7. **A decoy key, and 15 minutes to revoke a leaked one** ([20](../blueprint-v4/20-Secrets-Management.md)). Into [20](20-Secrets-Management.md). An hour stays the limit and fifteen minutes is the aim.
8. **72 hours without the main model vendor, with 80% of the work going on** ([31](../blueprint-v4/31-Model-Routing.md)). Into [31](31-Model-Routing.md) section 8 and [92](92-Disaster-Recovery.md) section 3.4, every quarter.
9. **The deal screen tried on 30 past companies with the outcome hidden** ([38](../blueprint-v4/38-Backtesting.md)). Into [46](46-Business-Acquisition-Engine.md) section 8.
10. **A second program that checks the backtester, and costs doubled in a second run** ([38](../blueprint-v4/38-Backtesting.md)). Into [38](38-Backtesting.md) section 8.
11. **A label that results so far come from generated prices** ([38](../blueprint-v4/38-Backtesting.md)). Into [39](39-Paper-Trading.md) and [95](95-Mobile-Command-Center.md).
12. **The trace of the paper boundary** ([02](../blueprint-v4/02-Existing-Architecture-Audit.md)). Into [39](39-Paper-Trading.md) section 3.1.
13. **One page typed by hand once a month:** owned, owed, reachable in a week, guaranteed ([40](../blueprint-v4/40-Portfolio-Management.md)). Into the Money screen of [95](95-Mobile-Command-Center.md). It need not wait for the books.
14. **A night in between for every large or irreversible decision** ([29](../blueprint-v4/29-Decision-Intelligence.md)). Into [86](86-Autonomy-Authorization.md). This set had it only for a walk-away price ([59](59-Negotiation-Intelligence.md)), money from a sale ([69](69-Capital-Recycling.md)) and wider grants (`Q-377`).
15. **A monthly date on the page for a stranger, and what must be paid this month** ([26](../blueprint-v4/26-Institutional-Memory.md)). Into [92](92-Disaster-Recovery.md) section 3.6, whose page had no date.
16. **Weeks in which the owner used it, 45 of 52** ([98](../blueprint-v4/98-Performance-Metrics.md)). Into [98](98-Performance-Metrics.md) section 5.1.
17. **The four-week version with a spreadsheet** ([107](../blueprint-v4/107-Implementation-Roadmap.md)). Into [107](107-Implementation-Roadmap.md) section 3.6. `qip deal screen` was run on its own example first, and it works [V].
18. **Under 400 changed lines a task** ([78](../blueprint-v4/78-Autonomous-Feature-Development.md)). Into [78](78-Autonomous-Feature-Development.md) section 3.4.
19. **A cost per case:** a listing $0.0011, a memo $0.45, a challenge $1.20, a 2,000-page data room read twice $8.00 ([93](../blueprint-v4/93-FinOps.md)) [E]. Into [46](46-Business-Acquisition-Engine.md), [49](49-Business-Valuation.md) and [50](50-Financial-Due-Diligence.md) section 7, which said tens to hundreds of dollars. This set's own sum for the data room is about 9 dollars [E].
20. **Rejected companies looked up again after 12 and 24 months** ([73](../blueprint-v4/73-Opportunity-Cost.md)). Into [10](10-Counterfactual-Intelligence.md) section 3.3. This set reviewed a sample ([08](08-Metacognition.md)) and named no date.

## 5. What this set has that FIRST lacks

- **The delivery history:** 293 merges without a recorded review, and a main branch that passed its gate in 4 of 55 runs in December ([02](02-Existing-Architecture-Audit.md) section 2.1).
- **The lost billing account, the cloud projects nobody closed** ([87](87-Cloud-Infrastructure.md), [92](92-Disaster-Recovery.md), `OD-11`) and the public repository ([90](90-Compliance-Governance.md), `OD-10`).
- **Two rules of v14.0 that forbid the usual purchase**, and a small start that is not in force ([02](02-Existing-Architecture-Audit.md) section 4.4).
- **"Silence means go"** in v14.0 section 54.3, against its own section 73.5 ([75](75-Autonomous-Evolution.md), `Q-298`).
- **Accepted records that refuse the database both reviews expect** ([101](101-Architecture-Decisions.md), `OD-19`).
- **A stop that a restart lifts** ([95](95-Mobile-Command-Center.md)), and tests that cannot fail, counted ([109](109-Testing-Strategy.md)).
- **A judge whose tests the author cannot read**, proved with planted changes ([81](81-Autonomous-Testing.md)).
- **Loan terms and the fee from the agency's own text, with the cases where the fee is waived** ([55](55-Acquisition-Financing.md), [112](112-Research-References.md)). It adds what neither review had from a summary: the buyer's home, the spouse, no price tied to results, and an easier second purchase.
- **What outside money costs the owner** ([57](57-Investor-Discovery.md)), and how many people a test must reach before its answer counts ([71](71-Revenue-Generation.md)).
- **A model that points while code reads** ([50](50-Financial-Due-Diligence.md) section 3.3).
- **A confidence score that is measured and never used** ([32](32-Continuous-Learning.md)).
- **35 gates with today's evidence** ([110](110-Production-Readiness.md)) and a backlog of 211 tasks ([108](108-Prioritized-Backlog.md)).
- **A deal model checked against the code:** 27 deals agree to the cent ([55](55-Acquisition-Financing.md) section 8).

## 6. Mistakes found

Lines are as read on 2026-12-30 at `d5d64acb`. SECOND was being corrected during this work, and mistakes already mended are left out. FIRST stands as it was: this set does not edit it.

**In FIRST**

| Where | It says | What is true |
|---|---|---|
| [116](../blueprint-v4/116-Master-Blueprint.md) line 11; [02](../blueprint-v4/02-Existing-Architecture-Audit.md) 44; [39](../blueprint-v4/39-Paper-Trading.md) 13; [76](../blueprint-v4/76-Autonomous-Engineering.md) 42; [87](../blueprint-v4/87-Cloud-Infrastructure.md) to [89](../blueprint-v4/89-Security-Architecture.md) line 3 | Never deployed, never applied | Development came up 13 times, last on 2026-11-14 ([02](02-Existing-Architecture-Audit.md) section 2.1; `docs/ops/runbooks/dev-redeploy-readiness.md` lines 44 and 75) |
| [45](../blueprint-v4/45-Private-Equity-Architecture.md) and [46](../blueprint-v4/46-Business-Acquisition-Engine.md) line 3 | "Built today: nothing" | `qip-private-markets` came with the same merge: 995 lines with its tests, and the command `qip deal screen` [V] |
| [39](../blueprint-v4/39-Paper-Trading.md) 17; [110](../blueprint-v4/110-Production-Readiness.md) 13 | The venue login is open or unproven | Closed by `a41d7485`: only the proxy on its own machine is accepted, before the credential is read [V] |
| [01](../blueprint-v4/01-Platform-Mission.md) 9 | The five locks "are kept" | Its loan plan needs a personal guarantee, which Lock 2 forbids |
| [27](../blueprint-v4/27-Agent-Organization.md) 57; [50](../blueprint-v4/50-Financial-Due-Diligence.md) 45 | The model returns figures | The code refuses a number in a model's answer (`qip-ai`, `language.rs`) [V] |
| [31](../blueprint-v4/31-Model-Routing.md) 54; [81](../blueprint-v4/81-Autonomous-Testing.md) 20; [92](../blueprint-v4/92-Disaster-Recovery.md) 40 | The 72-hour test is yearly | v14.0 line 1044: every quarter |
| [75](../blueprint-v4/75-Autonomous-Evolution.md) 32; [115](../blueprint-v4/115-Executive-Recommendations.md) 30 | The frozen copy is yearly | v14.0 line 776: every quarter |
| [16](../blueprint-v4/16-Data-Procurement.md) 22 | $20 and $120 for data | Its own [93](../blueprint-v4/93-FinOps.md) has $40 and $180 in those plans |
| [02](../blueprint-v4/02-Existing-Architecture-Audit.md) 65; [76](../blueprint-v4/76-Autonomous-Engineering.md), [81](../blueprint-v4/81-Autonomous-Testing.md), [84](../blueprint-v4/84-Autonomous-SDLC.md) line 3 | Seven required checks | The committed file names seven. The code host enforces 24 ([02](02-Existing-Architecture-Audit.md) section 2.1) |

**In SECOND**, all mended the same day. The main session checked each one before it changed a page

| Where | It said | What is true |
|---|---|---|
| [39](39-Paper-Trading.md) 87, 91, 251 | On another machine a real order could go out, and "the code cannot close" that path | The loop takes only the simulated venue (`qip-edge-node`, `pass.rs` line 363). A node on the other adapter runs no pass (`main.rs` line 1757). A session may open. No order of a node can go out this way [V]. The test that holds it was run: 1 passed. The adapter's one other user, the command-line demo, talks only to itself |
| [116](116-Master-Blueprint.md) 103 | Acquisition plane: 0 services exist, 8 are new | 2 and 6. [102](102-Service-Catalog.md) lines 183 and 185 say IMPROVE. The table adds to 32 and 26, and its own line 20 says 34 |
| [05](05-Target-Architecture.md) 31 | "never deployed" | [02](02-Existing-Architecture-Audit.md) section 2.1: it was |
| [16](16-Data-Procurement.md) 49; [31](31-Model-Routing.md) 35 | Nothing is applied, the egress proxy neither | [92](92-Disaster-Recovery.md) line 33: "development ran it". The manifests of `dev` carry the proxy |
| [110](110-Production-Readiness.md) 119; [108](108-Prioritized-Backlog.md) 417 | `FE-1.3.4` lists failure detection | It is `FE-1.3.5` ([108](108-Prioritized-Backlog.md) 182). `FE-1.3.4` is the weekly digest (181) |
| [108](108-Prioritized-Backlog.md) 27; [101](101-Architecture-Decisions.md) 13, 42, 222 | Waits for `OD-07` | Answered on 2026-12-30: advice |
| [03](03-Gap-Analysis.md) 12 | Every build decision is a guess until the owner settles what governs | Line 58 of the same page: settled. Only `OD-20` and ADR 0768 are left |
| [116](116-Master-Blueprint.md) 99 | The quarterly quantum test is in Version A | [36](36-Quantum-Architecture.md) lines 119 and 120 start it in Version B |
| [102](102-Service-Catalog.md) 173; [44](44-Financial-Accounting.md) 22, 43; [106](106-Repository-Structure.md) 261 | The rest of `qip-money-engine` retires | [106](106-Repository-Structure.md) line 11: "connected, not retired". So does v14.0 section 75 |
| [27](27-Agent-Organization.md) 79, 84, 112, 146, 238; [13](13-Collective-Intelligence.md) 104, 214; [113](113-Open-Questions.md) 211, 256, 285 | A frozen roster; `qip-quantum-profit` "frozen" or "removed" | [113](113-Open-Questions.md) line 16: "nothing is frozen". [27](27-Agent-Organization.md) line 21 already says "hold" |
| [87](87-Cloud-Infrastructure.md) 19 | It disagrees with `OD-18` over the word "existing" | `OD-18` now recommends the same: a new, empty project |
| [97](97-Failure-Scenarios.md) 12 | 23 runbooks | 22, and an index [V]. Line 37 says 22 |
| [00](00-Executive-Summary.md) 38 | Make the repository private today, with no price beside it | [94](94-Development-Efficiency.md) section 3.5: cut the gate first, or accept a month over the allowance. Hosted code scanning is lost |
| [100](100-Technology-Selection.md) 18 | The workspace took "two years" | No source is given. The merged pull requests start on 2026-08-31 ([02](02-Existing-Architecture-Audit.md)). The older history was not visible here [U] |

## 7. How the comparison was made

- **FIRST:** all 117 documents, its README and its phone summary were read in full. Its generated matrix was not.
- **SECOND, in full:** README, register, progress page and documents 00, 02, 03, 05, 16 to 18, 20, 22, 25 to 27, 31, 32, 36 to 39, 46 to 50, 55, 57, 70 to 73, 75, 76, 81, 83 to 87, 92, 93, 95 to 97, 99, 100, 107 to 110, 115 and 116. Later edits were read where a row quotes them.
- **SECOND, in part:** 59, 60, 64, 65, 69, 74, 78, 88, 89, 102, 106 and 113. Of 38 others only the verdict or single facts were read.
- **SECOND, not read:** 01, 06, 07, 09, 11, 15, 21, 23, 30, 33, 34, 66, 77, 82, 104, 105 and 114. Nothing here describes them.
- **Owner's texts:** the decisions and ADR 0769 in full. Of v14.0, the opening, sections 73 to 76 and every section cited.
- **Code:** claims were checked with commands that only read, and no network was used. Afterwards the main session ran one test, on the paper boundary, and one command, `qip deal screen`. The code host's history is quoted from SECOND and was not checked again.
- **Not independent to the end:** SECOND had read FIRST's scores and the owner's answers before it finished ([log](audit-progress.md)). A session of the same vendor wrote this page too.
