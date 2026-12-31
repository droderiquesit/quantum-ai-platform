# 113 — Open Questions

Everything this set assumes, does not know, or leaves to the owner, in one
place. Questions are raised once, in the document where they arise, and
indexed here by generation. Owner decisions are in the
[decision register](decision-register.md); outside facts and their
evidence class are in [112](112-Research-References.md).

## 1. Verdict

- **The set is a proposal with a known list of holes, and the list is
  long on purpose.** A design that states no open question has hidden
  them. Every question here names who answers it and what it blocks.
- **Twenty-one decisions belong to the owner and block more than any
  engineering question.** Two were answered on 2026-12-30 and a third in
  part: the scope is kept whole, v14.0 governs, and nothing is frozen. Four
  still gate Phase 0. This set is advice, whatever they turn out to be.
- **Nine outside facts are unresolved and two would change a
  conclusion**: the rate a lender would actually quote this owner, under a
  ceiling and a fee that are now known (`R-40`), and whether listing
  marketplaces allow their alerts to be parsed (`R-46`). No figure in this set depends on a value that was
  guessed; where a rate was needed, a grid was used.
- **This set departs from accepted records in four places.** They are
  named in section 3.3 and argued in
  [101](101-Architecture-Decisions.md). A document cannot overrule an
  accepted record; only the owner can, by a new one.

## 2. What exists today

| Thing | Path | State |
|---|---|---|
| Owner decision files, by date | `docs/blueprint/owner-decisions-*.md` | DOCUMENTED |
| A requirement register with 34 rows marked BLOCKED | `docs/blueprint/assessment/`, `docs/blueprint/traceability-matrix.md` | DOCUMENTED |
| Decision records with a "what would make this wrong" section | `docs/adr/` | DOCUMENTED |
| One list of every open question across a design | — | Absent before this set |

## 3. Design

### 3.1 Four kinds of not-knowing

| Kind | Mark | Meaning | Who closes it | Where listed |
|---|---|---|---|---|
| Owner decision | `OD-nn` | A choice of mission, money, risk or law that only the owner may make | The owner | [Decision register](decision-register.md) |
| Open question | `Q-nn` | A design or engineering question with a named answerer | Named per row | The index in section 4 |
| Unresolved fact | `[U]`, `R-nn` | A fact about the outside world this review could not verify | A read of the primary source, by a person | [112](112-Research-References.md) |
| Assumption | `[A]` | A judgement used because no measurement exists | The measurement that replaces it, named beside it | In place, in each document |

An estimate, `[E]`, is arithmetic on stated inputs and is not a
question: the inputs are.

### 3.2 What blocks what

| Phase | Blocked by owner decisions | Blocked by questions |
|---|---|---|
| 0: decide, connect, measure | `OD-06`, `OD-09`, `OD-10`, `OD-11` | `Q-56` |
| 1 and 2: lean runtime, authority | `OD-16`, `OD-18`, `OD-19`, `OD-20` | `Q-53`, `Q-54`, `Q-55`, `Q-57`, `Q-59`, `Q-60`, `Q-61`, `Q-134` |
| 3 and 4: sourcing, valuation | `OD-04`, `OD-05`, `OD-12`, `OD-15` | The questions raised in [47](47-Deal-Origination.md), [48](48-Business-Discovery.md), [49](49-Business-Valuation.md) |
| 5 to 7: financing, diligence, counterparties | `OD-02`, `OD-03`, `OD-13`, `OD-14` | The questions raised in [55](55-Acquisition-Financing.md) |
| 8: the first income | `OD-21` | `Q-14`, `Q-66`, `Q-89`, `Q-291` to `Q-293`, `Q-379` |
| Any real act | A separate L5 approval each time | — |

The order is argued in [107](107-Implementation-Roadmap.md).

### 3.3 Where this set departs from an accepted record

| This set recommends | Record that says otherwise, and its status | Settled by |
|---|---|---|
| PostgreSQL as system of record for the new domains (`BP4-D08`) | ADR 0113 and ADR 0707, both accepted | `OD-19` |
| Agents of the new domains read evidence from that store | ADR 0638, accepted: only the warehouse, through one gated port | `OD-19` |
| A Python research sandbox (`BP4-D09`) | ADR 0001, accepted, and the half of ADR 0011 that stands: Rust everywhere but the browser | `OD-17` |
| Events of the new domains leave by an outbox, not the fabric (`BP4-D19`) | ADR 0100, accepted: the event fabric's first build is the in-tree broker | An ADR in Phase 1 (`Q-57`) |
| Five levels and a protected list as the one authorization vocabulary (`BP4-D03`) | Blueprint v14.0 section 45.1, which removes per-action approval inside the locks; its ADR 0768 is proposed. The six postures in code are kept and mapped, not replaced | `OD-16` |
| A new composition root, `qip-hq` (`BP4-D04`) | ADR 0759, proposed: "no further service is split" | The ADR that admits the root; ADR 0759 amended or declined |
| One small machine as the starting placement (`BP4-D04`) | Cloud blueprint v3.0: three execution regions. ADR 0769 decision 5 keeps it in force until ADR 0768 is accepted | `OD-20` |
| Income from outside customers in Phase 8 (`BP4-D25`) | Blueprint v13.0 section 34.7, kept in force the same way: blocked until the owner records a decision | `OD-21` |

The first four rows are accepted records. The others are a blueprint of
record, a proposed record, and two older blueprints that an accepted record
keeps in force. The search behind this table read
record titles for the subjects of the twenty-five review decisions and
then the records found, status line included. It did not read all 335
records, so the table may be incomplete (`Q-63`).

### 3.4 Unresolved outside facts

| Fact | Effect if it goes the wrong way | Reference |
|---|---|---|
| The rate and fees a lender would quote, under a ceiling that is now known (`R-54` to `R-56`) | At the ceiling, with the programme's fee, the median deal fails already | `R-40` |
| Default rates for acquisition loans by year | The base rate of failure is unknown | `R-41` |
| Legal and closing costs | The smallest sensible deal is larger | `R-42` |
| The developer subscription's price | The bootstrap budget's largest fixed line | `R-43` |
| Free-tier limits of the cloud runtime | Version A may not fit at no infrastructure cost | `R-44` |
| Whether applied development infrastructure still runs | An unowned cost and attack surface | `R-45`, `OD-11` |
| Whether marketplaces permit parsing their alerts | Sourcing falls back to the owner forwarding listings by hand | `R-46`, `OD-15` |
| Payment mix by deal size | No figure used | `R-15` |
| Two marketplaces' terms | No automated access assumed | `R-22` |

## 4. Contracts

This document owns no question of another document. The index is
generated by `bp4.py contracts` from the question tables in section 9 of
each document; `bp4.py check` fails if an identifier is used twice or if
this index is stale.

<!-- questions:begin -->
| ID | Question | Who answers | Blocks | Raised in |
|---|---|---|---|---|
| Q-01 | Billing is absent on the project that held the development environment. Did the owner close it on purpose, and what data, keys and identities are still in it? | Owner, from the cloud console | Phase 0 | [02](02-Existing-Architecture-Audit.md) |
| Q-02 | Should v14.0 enter the requirement register now that ADR 0769 makes it the governing blueprint? | Owner | Phase 0 | [02](02-Existing-Architecture-Audit.md) |
| Q-03 | Which of the 76 proposed decision records are still wanted? An unaccepted record is a design nobody has agreed to | Owner, in a pruning session | Phase 1 | [02](02-Existing-Architecture-Audit.md) |
| Q-04 | The single statement of direction is now v14.0 section 73. Which of the older texts are amended to match it, and by whom? | Owner, for `CLAUDE.md`; a documentation session for the rest | Phase 0 | [03](03-Gap-Analysis.md) |
| Q-05 | Is `svc.sec.authority` extracted from the existing gates in the capital, treasury and governance crates, or written fresh and the old gates pointed at it? Extraction keeps tested behaviour; a fresh kernel is easier to keep under 5,000 lines | The solution-architect session that writes the ADR for `qip-authority` | Phase 2 | [102](102-Service-Catalog.md) |
| Q-06 | Which is the one operator interface: the server-rendered `qip-web` or the portal? Two interfaces for one operator drift | Owner, on a recommendation in [95](95-Mobile-Command-Center.md) | Phase 1 | [102](102-Service-Catalog.md) |
| Q-07 | Which existing crates may `qip-hq` link? The proposal is the core libraries for events, storage, financial types, compliance, observability and the model gateway, and nothing from the kernel's closure | The solution-architect session that writes the ADR | Phase 1 | [05](05-Target-Architecture.md) |
| Q-08 | Does the daily paper job run on the same host as the process, or on a workflow runner? | Owner (`OD-18`), on measured duration | Phase 1 | [05](05-Target-Architecture.md) |
| Q-09 | Is a second hosted model provider admitted, and under which ADR, given that ADR 0037 admits one? | Owner, on a recommendation in [31](31-Model-Routing.md) | Phase 1 | [05](05-Target-Architecture.md) |
| Q-10 | Do the twenty-two operations runbooks describe the Version A deployment, or the larger one that was planned? Most assume services Version A will not run | The session that builds Version A | Phase 1 | [04](04-Enterprise-Architecture.md) |
| Q-11 | What wording of the non-goals in `CLAUDE.md` and the vision document matches the owner's decision of 2026-12-30? Section 3.1 is the proposal | Owner (`OD-01`) | Phase 0 | [01](01-Platform-Mission.md) |
| Q-12 | Is the one number measured for the owner alone, or for a legal entity that may later have other investors? | Owner, with counsel (`OD-14`) | Phase 7 | [01](01-Platform-Mission.md) |
| Q-13 | Does the owner want real estate and alternative investments designed at all, or left as declined? | Owner | Phase 22 | [06](06-Business-Capabilities.md) |
| Q-14 | Which one income experiment runs first: a research product, a service, or a small software product? | Owner, on the ranking in [71](71-Revenue-Generation.md) | Phase 8 | [06](06-Business-Capabilities.md) |
| Q-15 | Which device and key type holds the owner's approval key, and where is the offline second key kept? | Owner | Phase 2 | [86](86-Autonomy-Authorization.md) |
| Q-16 | For L4, is the owner only notified, or is there a waiting period in which the owner can veto before a release proceeds? | Owner (`OD-16`) | Phase 2 | [86](86-Autonomy-Authorization.md) |
| Q-17 | Is an advisory trade ticket ever produced (`OD-08`), and if so does it print "PAPER" until Door 2 has real books? | Owner | Phase 12 | [86](86-Autonomy-Authorization.md) |
| Q-18 | Should the challenger run on a different model vendor from the author where one is admitted, so that their errors are less correlated? | Owner, with `Q-09` | Phase 2 | [85](85-Independent-Challenge.md) |
| Q-19 | Who challenges a decision the owner makes against the challenger's findings? The proposal is: nobody; it is recorded and reviewed at the quarter | Owner | Phase 2 | [85](85-Independent-Challenge.md) |
| Q-20 | What do the Version A database, object store and host cost on the day they are adopted? Only two host prices were read (`R-30`) | Owner, from the providers' price pages at adoption | Phase 1 | [100](100-Technology-Selection.md) |
| Q-21 | What are the free-tier limits of the managed runtime the Terraform targets (`R-44`)? They decide whether Version A can run at no infrastructure cost | Owner, from the provider's price page | Phase 1 | [100](100-Technology-Selection.md) |
| Q-22 | What does the developer subscription cost, and what are its session limits (`R-43`)? It is the largest fixed cost of the bootstrap budget | Owner, from the invoice | Phase 0 | [100](100-Technology-Selection.md) |
| Q-23 | Is the licence of every `ADOPT` and `TRIAL` component still the one assumed here? Several data projects have changed licence in recent years | The session that admits each component, quoting the licence file in its ADR | The ADR for each component | [100](100-Technology-Selection.md) |
| Q-24 | Do the retention terms of each model tier permit the documents it is meant to read (`R-27`, `OD-12`)? | Owner, with counsel for documents under a confidentiality agreement | Phase 4 | [100](100-Technology-Selection.md) |
| Q-25 | What did the platform actually cost in each of the last three months, across every account? No total exists in the repository | Owner, from statements | Phase 0 | [93](93-FinOps.md) |
| Q-26 | Is the 25 dollar daily ceiling of ADR 0102 still wanted? Used in full it is three times the recommended budget | Owner | Phase 0 | [93](93-FinOps.md) |
| Q-27 | What gross margin should break-even use for each income route? 70% is an illustration | Owner, per route in [71](71-Revenue-Generation.md) | Phase 3 | [93](93-FinOps.md) |
| Q-28 | What are the current rate, fees and term a lender would actually offer this owner (`R-40`)? | A lender, asked by the owner | Phase 5 | [55](55-Acquisition-Financing.md) |
| Q-29 | What yearly pay does the owner need from an acquired business, and for how long could it be lower? | Owner (`OD-05`) | Phase 3 | [55](55-Acquisition-Financing.md) |
| Q-30 | What is the largest amount the owner will personally guarantee, if any? | Owner (`OD-02`) | Phase 5 | [55](55-Acquisition-Financing.md) |
| Q-31 | Does the seller's guarantee of at least two years (`R-61`) make equity rollover unattractive to sellers in practice? | A lender or broker, asked by the owner | Phase 5 | [55](55-Acquisition-Financing.md) |
| Q-32 | Which acquisition thesis does the owner want tested first: a small business the owner operates, or a larger one bought with investors? | Owner (`OD-05`) | Phase 3 | [45](45-Private-Equity-Architecture.md) |
| Q-33 | Does the owner have, or want, relationships with business brokers? A broker's inbound flow is the main lawful channel | Owner (`OD-15`) | Phase 3 | [45](45-Private-Equity-Architecture.md) |
| Q-34 | How many decision memos a month does the owner want to read? The funnel is sized to this number | Owner | Phase 3 | [46](46-Business-Acquisition-Engine.md) |
| Q-35 | Which soft screens should be hard for this owner, for example owner dependence? | Owner (`OD-05`) | Phase 3 | [46](46-Business-Acquisition-Engine.md) |
| Q-36 | For each marketplace the owner uses: do its terms allow software to read alert mail sent to the account holder (`R-46`)? | Owner (`OD-15`) | Phase 3 | [48](48-Business-Discovery.md) |
| Q-37 | Which mailbox receives the alerts, and is it dedicated to this purpose? | Owner ([18](18-Email-Management.md)) | Phase 3 | [48](48-Business-Discovery.md) |
| Q-38 | Which geography does the first profile cover? | Owner (`OD-05`) | Phase 3 | [48](48-Business-Discovery.md) |
| Q-39 | Which licensed source of private transaction multiples, if any, is worth its price? | A value-of-information trial ([22](22-Value-of-Information.md)) | Phase 5 | [49](49-Business-Valuation.md) |
| Q-40 | What discount should apply for owner dependence, and can it be estimated from outcomes rather than asserted? | Research, once outcomes exist | Phase 6 | [49](49-Business-Valuation.md) |
| Q-41 | Which accounts are inside the perimeter the engine may see? | Owner (`OD-04`) | Phase 2 | [72](72-Enterprise-Capital-Allocation.md) |
| Q-42 | How many months of fixed outgoings is the floor of Protected reserves? | Owner | Phase 2 | [72](72-Enterprise-Capital-Allocation.md) |
| Q-43 | What sizing fraction does the owner accept, and should it differ by pool? | Owner | Phase 6 | [72](72-Enterprise-Capital-Allocation.md) |
| Q-44 | What is an hour of the owner's time worth, for the purpose of comparing uses of it? | Owner | Phase 2 | [73](73-Opportunity-Cost.md) |
| Q-45 | What tax rate applies to bill income and to business income, so that comparisons are after tax? | The owner's accountant (`OD-13`) | Phase 2 | [73](73-Opportunity-Cost.md) |
| Q-46 | By what date, and at what income, does the owner want the platform's own test applied? | Owner | Phase 1 | [73](73-Opportunity-Cost.md) |
| Q-47 | On what date, and after what spend, does the owner want the search stopped if nothing has been bought? | Owner | Phase 3 | [47](47-Deal-Origination.md) |
| Q-48 | Whom does the owner already know: brokers, accountants, lawyers, bankers, operators in the target sectors? | Owner | Phase 3 | [47](47-Deal-Origination.md) |
| Q-49 | Who is the deputy if the owner is unavailable, and what may they do? | Owner | Before a business is owned | [97](97-Failure-Scenarios.md) |
| Q-50 | At which checkpoint in section 3.3 does the owner want the decision forced, not merely reported? | Owner | Phase 1 | [97](97-Failure-Scenarios.md) |
| Q-51 | Which nine measures does the owner want on the first screen, if not the headline of each area? | Owner | Phase 2 | [98](98-Performance-Metrics.md) |
| Q-52 | Is the owner willing to record time, even roughly, so owner-hours can be measured at all? | Owner | Phase 1 | [98](98-Performance-Metrics.md) |
| Q-53 | Which existing binary runs the nightly paper cycle in Version A, and what does it link once trimmed? | Engineering, Phase 0 | Phase 1 | [106](106-Repository-Structure.md) |
| Q-54 | In what order are the five crates that are still unlinked connected to a program? The owner has decided that they are. The gateway has a use on the first day; the rest need a consumer named first | Engineering | Phase 1 | [106](106-Repository-Structure.md) |
| Q-55 | Does the new root use `qip-transport` or an audited HTTP crate? The answer sets fitness function 9's direction | An ADR under ADR 0109 | Phase 1 | [80](80-Architecture-Optimization.md) |
| Q-56 | Which of the 332 acceptance suites are boundary suites that must run on every change? | Engineering, Phase 0; the owner approves the list | Phase 0 | [80](80-Architecture-Optimization.md) |
| Q-57 | Is the hash-chained log written by the relay, or is the outbox itself chained inside PostgreSQL and exported? One chain, not two | An ADR | Phase 1 | [104](104-Event-Schemas.md) |
| Q-58 | How long are delivered events kept in the database before only the sealed log holds them? | Engineering, with a measured size | Phase 2 | [104](104-Event-Schemas.md) |
| Q-59 | Does the new root serve these paths with the in-tree server or an audited one? Tied to `Q-55` | An ADR | Phase 1 | [103](103-API-Contracts.md) |
| Q-60 | How does the owner's phone authenticate: a passkey bound to the device, and what is the recovery path if it is lost? | Owner, with [19](19-Identity-Architecture.md) | Phase 1 | [103](103-API-Contracts.md) |
| Q-61 | If `OD-19` is accepted: which PostgreSQL client crate, with which features, and does it bring an async runtime onto a path ADR 0109 keeps blocking? If it is declined: which of these tables become journal projections first? | An ADR | Phase 1 | [105](105-Database-Design.md) |
| Q-62 | Do simulated-trading facts from the existing cycle land in `fin` and `acct` by event, or stay only in the embedded store with a nightly summary? | Engineering, Phase 2 | The ledger | [105](105-Database-Design.md) |
| Q-64 | v14.0 is updated in place. Is each accepted finding written there with its own decision record, or are several carried by one? | Owner | Phase 0 | [101](101-Architecture-Decisions.md) |
| Q-65 | How many hours a week will the owner give to the build, as distinct from operating the result? Every estimate here scales with the answer | Owner | Phase 0 | [107](107-Implementation-Roadmap.md) |
| Q-66 | Does Phase 8 run beside Phases 3 to 7 at about one day a week, or wait until Phase 7 exits? | Owner | Phase 2 | [107](107-Implementation-Roadmap.md) |
| Q-67 | What baseline, horizon and cost assumptions does the owner pre-register for the paper cycle's test, before the window of Phase 12 opens? | Owner, on a proposal from research | Phase 9 | [107](107-Implementation-Roadmap.md) |
| Q-68 | Once Phase 1 exists, does the backlog stay a file in the repository or move into records behind the portal? | Owner, on a recommendation in [96](96-Improvement-Scheduler.md) | Phase 1 | [108](108-Prioritized-Backlog.md) |
| Q-69 | Which acceptance criteria does the owner want to verify personally, and which may the judging role accept alone? | Owner | Phase 2 | [108](108-Prioritized-Backlog.md) |
| Q-70 | Who judges the gates that need a person outside the platform: which accountant for the books, which reviewer for the authority kernel? | Owner (`OD-13`) | Phase 16 | [110](110-Production-Readiness.md) |
| Q-71 | Does a passed gate expire after a quarter, as proposed, or on another interval the owner prefers? | Owner | Phase 2 | [110](110-Production-Readiness.md) |
| Q-72 | If no family reaches shadow in twelve months, does the factory continue, shrink to the preservation family, or stop? | Owner | Phase 12 | [37](37-Strategy-Factory.md) |
| Q-73 | Which licensed source of daily prices is used for the first three families, and at what cost? | Owner, with [16](16-Data-Procurement.md) | Phase 12 | [37](37-Strategy-Factory.md) |
| Q-74 | Are the pilot and scaled gates removed from the code, or kept unreached and marked? | Engineering, by ADR | Phase 12 | [37](37-Strategy-Factory.md) |
| Q-75 | What delay should the advisory route assume between a signal and the owner's trade: next open, or a day? | Owner | Phase 12 | [38](38-Backtesting.md) |
| Q-76 | Is research cost netted per family, as proposed, or shown beside the result? | Owner | Phase 12 | [38](38-Backtesting.md) |
| Q-77 | Is the socket adapter moved behind a build feature, moved to a crate no deployable program links, or removed? Each needs an ADR | Owner, on an engineering recommendation | Phase 1 | [39](39-Paper-Trading.md) |
| Q-78 | Should the rules file name the venue choice and the node's network rules beside its three layers until Q-77 is done? | Owner | Phase 0 | [39](39-Paper-Trading.md) |
| Q-79 | Is the venue credential on that path changed to a file read now, or left because the path is to be removed? | Engineering | Phase 2 | [39](39-Paper-Trading.md) |
| Q-80 | What share of the risk budget may one family hold while nothing is proven? The proposal is an equal share among active families | Owner | Phase 12 | [40](40-Portfolio-Management.md) |
| Q-81 | Does the owner want outside holdings, as totals by asset class, to count in the advisory book's limits? | Owner | Phase 17 | [40](40-Portfolio-Management.md) |
| Q-82 | Does the owner want household obligations inside the perimeter, or only the platform's? Outside means the reserve floor cannot be checked honestly | Owner (`OD-04`) | Phase 10 | [41](41-Capital-Management.md) |
| Q-83 | How will statements arrive in Version A: uploaded files, or a read-only aggregator with its own terms and cost? | Owner | Phase 10 | [41](41-Capital-Management.md) |
| Q-84 | What total loss across every pool, in one year, would end the owner's willingness to continue? It is the threshold of `EL-16` | Owner (`OD-04`) | Phase 10 | [42](42-Financial-Risk.md) |
| Q-85 | What share of net worth may one business represent after a purchase? | Owner (`OD-04`) | Phase 6 | [42](42-Financial-Risk.md) |
| Q-86 | Does the owner accept a one-day delay before a loosened limit takes effect? | Owner | Phase 10 | [42](42-Financial-Risk.md) |
| Q-87 | Is a ticket useful to the owner at all, or would a monthly allocation note do the same with less temptation? | Owner (`OD-08`) | Phase 17 | [43](43-Financial-Execution.md) |
| Q-88 | How long may an attested act wait for a statement before its pool freezes? | Owner | Phase 17 | [43](43-Financial-Execution.md) |
| Q-89 | Does a legal entity exist for the platform's income and costs, or is everything the owner's own for now? | Owner, with the accountant (`OD-13`) | Phase 8 | [44](44-Financial-Accounting.md) |
| Q-90 | Which accounting software does the accountant want exports for? | Owner's accountant (`OD-13`) | Phase 10 | [44](44-Financial-Accounting.md) |
| Q-91 | Who outside this vendor scores rows 17 to 23 once: an accountant, a broker or an owner who has sold a company? The proposal is the accountant of `OD-13`, in the first engagement | Owner | Nothing before Phase 4 | [99](99-Architecture-Scorecard.md) |
| Q-92 | Which delivery phase takes "a first outside payment, or a written no" as its deliverable, and by what date? | Owner | Recommendation 4; the ninety-day checkpoint | [115](115-Executive-Recommendations.md) |
| Q-93 | Who else at home must agree before a guarantee is capped, and where is that agreement kept, outside this repository? | Owner; a lawyer for what the law requires | `OD-02` | [115](115-Executive-Recommendations.md) |
| Q-94 | Which recommendations does the owner accept, and who writes them into v14.0? The proposal is one change for each accepted point, with its decision record, and no new edition | Owner | Recommendation 12 of [115](115-Executive-Recommendations.md) | [116](116-Master-Blueprint.md) |
| Q-100 | Does the owner accept that six capabilities are reframed as measurable functions and that swarm intelligence is not built as named? | Owner | The intelligence epics in [108](108-Prioritized-Backlog.md) | [07](07-Intelligence-Architecture.md) |
| Q-101 | Which forecast categories get a ledger first: event contracts, deal screens, the platform's own cost and time estimates, or valuation ranges? | Owner, on the recommendation in [11](11-World-Models.md) | Phase 1 | [07](07-Intelligence-Architecture.md) |
| Q-102 | For categories that will never reach a few hundred outcomes, which interval and band does the owner accept, and is the base rate alone enough? | Owner | Phase 1 thresholds | [08](08-Metacognition.md) |
| Q-103 | Who resolves an outcome no feed resolves, and within how many days: the owner alone, or an adviser for valuation outcomes (`OD-13`)? | Owner | Acquisition categories in the ledger | [08](08-Metacognition.md) |
| Q-104 | Is the market graph persisted as a projection rebuilt from the log, with PostgreSQL the system of record only for the new kinds, as [23](23-Data-Architecture.md) has it? The proposal is yes | Owner, with `Q-134` | Persistence of the world model | [11](11-World-Models.md) |
| Q-105 | Which licensed feed, if any, supplies event contracts for the simulated category, and does its cost pass the value-of-information test (`BP4-D12`)? | Owner | The second ledger category | [11](11-World-Models.md) |
| Q-106 | Which classes of decision are material in Version A? The proposal: every L4 and L5 request, any spend above a threshold the owner sets, and any deal that passes screening | Owner | The class table of the authority kernel | [29](29-Decision-Intelligence.md) |
| Q-107 | Is the projection of the decision record owned by the evaluation service, as proposed, or by the audit service that owns the chain? | Owner, on the recommendation in [105](105-Database-Design.md) | The schema of the record | [29](29-Decision-Intelligence.md) |
| Q-108 | For how long must an old build stay runnable so that its decisions can be replayed: a quarter, a year, or the life of any loan or holding it led to? | Owner, with [92](92-Disaster-Recovery.md) | Replay across builds | [10](10-Counterfactual-Intelligence.md) |
| Q-109 | Is a deal counterfactual shown to the owner during a negotiation, or only afterwards? Shown live, a model's implication becomes an anchor | Owner | The preparation brief in [12](12-Strategic-Intelligence.md) | [10](10-Counterfactual-Intelligence.md) |
| Q-110 | Is a strategy whose claimed mechanism is refuted demoted even while its simulated returns persist? The proposal is yes | Owner | The promotion rule in [37](37-Strategy-Factory.md) | [09](09-Causal-Intelligence.md) |
| Q-111 | In an owned company, may any class of change be tested on customers without approving each test? The proposal is none at first | Owner, with counsel (`OD-13`) | Experiments in Version B | [09](09-Causal-Intelligence.md) |
| Q-112 | What is the roster cap, and are the present 31 manifests reduced to it, or held and retired one by one by measured contribution? The proposal is to hold and retire | Owner, on the recommendation in [27](27-Agent-Organization.md) | The roster rule | [13](13-Collective-Intelligence.md) |
| Q-113 | Past the disagreement bar on an L4 or L5 question, does the owner see the split itself or only the challenge record that contains it? | Owner | The approvals inbox in [95](95-Mobile-Command-Center.md) | [13](13-Collective-Intelligence.md) |
| Q-114 | Does the owner want the game form at all, or only ranges, walk-away and the checks until a first deal reaches a letter of intent? The proposal is the latter | Owner | The scope of Version A here | [12](12-Strategic-Intelligence.md) |
| Q-115 | May the owner's notes of conversations with a seller or broker be stored and read by a model? They are the main evidence about the counterpart | Owner, with counsel (`OD-12`) | The "their side" part of a brief | [12](12-Strategic-Intelligence.md) |
| Q-120 | Does the securities regulator's access policy admit this platform once a declared user agent is sent, and who reads it into a licence record? The repository's attempts on 2026-09-20 were all refused before any term was read | The owner, reading the policy; then an ADR for the transport | Every item that cites `R-23` | [14](14-Global-Data-Intelligence.md) |
| Q-121 | Which jurisdiction and language does Version A cover, and which comes second? The review assumes one country and one language | Owner | Registries, lending rules and privacy handling for any second jurisdiction | [14](14-Global-Data-Intelligence.md) |
| Q-122 | Which ten official series get licence records first? | Owner, from the Version A rows above | The first economic inputs to the deal model | [14](14-Global-Data-Intelligence.md) |
| Q-123 | ADR 0157 decision 5 says candidates are written by an operator and there is no search stage. Blueprint v14.0 section 51.10 expects at least ten sources "found, tested and connected by the system itself". Which governs? The review recommends proposals only | Owner, by ADR | Whether Version B may propose candidates without a person asking | [15](15-Data-Discovery.md) |
| Q-124 | What monthly budget may discovery spend at `L2` on model tokens and sample tests? | Owner | The size of the discovery envelope in [93](93-FinOps.md) | [15](15-Data-Discovery.md) |
| Q-125 | What is the data ceiling per source and per month, and is a free trial that needs an account always `L5`? The code offers no automated registration; v14.0 section 70.2 lets the system sign up where a provider's terms allow an automated agent | Owner | The first paid trial; the grant for `L2` trials | [16](16-Data-Procurement.md) |
| Q-126 | Who is the second reader of a licence record when the owner is the first? | Owner; counsel for negotiated terms | Recording any verdict as "permitted" at `L3` | [16](16-Data-Procurement.md) |
| Q-127 | What form does the approval record of ADR 0157 decision 3 take: the signed request of [86](86-Autonomy-Authorization.md), or a committed file as that ADR describes? | Owner, by ADR | The first source with a cost above zero | [16](16-Data-Procurement.md) |
| Q-128 | May the transport carry a declared user agent per source, with contact details the owner chooses? Today it sends one fixed value, which is why the filing system could not be admitted | Owner, by ADR; it changes every connector | Any publisher whose access rule asks for a declared client | [21](21-Custom-Data-Feeds.md) |
| Q-129 | Are the five repairs of section 3.3 the approved class, and which principal validates each? | Owner | Any repair at `L3` | [21](21-Custom-Data-Feeds.md) |
| Q-130 | Is there a Version A or B source whose terms permit rendering and that offers no interface? None was identified, so the browser trial has no subject | Owner and the first procurement cases | Any use of browser extraction | [21](21-Custom-Data-Feeds.md) |
| Q-131 | What is an avoided bad purchase worth, and what is an hour of the owner's time worth, in dollars? Without them every estimate is unpriced | Owner | Any priced estimate; the first paid trial | [22](22-Value-of-Information.md) |
| Q-132 | The code's net score uses one global price and a delay discount; ADR 0157 decision 10 specifies a value declared per source and says delay is not a parameter. Which stands? | Owner, by ADR or a code change | Reusing the existing net score for the new domains | [22](22-Value-of-Information.md) |
| Q-133 | How many decisions must a source touch before a review means anything, given that acquisition decisions are rare? The review proposes one extension when fewer than three occurred [A] | Owner | The review rule for low-frequency decisions | [22](22-Value-of-Information.md) |
| Q-134 | Which PostgreSQL does Version A run: the gated cluster already declared, a smaller managed instance, or a container on the one host? And will the owner accept an ADR superseding the refusal in ADR 0113 and ADR 0707, with a ceiling? Price is [U] | Owner, by ADR | `BP4-D08`; every table in [105](105-Database-Design.md) | [23](23-Data-Architecture.md) |
| Q-135 | Do Parquet and DuckDB enter the Rust workspace by ADR 0109, or stay in the research sandbox toolchain (`OD-17`), with the always-on process reading only manifests? The review recommends the sandbox first | Owner, by ADR | Who writes the layers after RAW | [23](23-Data-Architecture.md) |
| Q-136 | Is public content that supported a decision ever held, as v14.0 section 51.3 says, or always re-fetched, as ADR 0180 and ADR 0416 decided? And which retention class does a held mail or owner-supplied object take, given "Data with no class does not get written"? | Owner, by ADR | The retention of RAW; whether a decision can be replayed after a publisher removes a page | [23](23-Data-Architecture.md) |
| Q-137 | How long is a document received under a confidentiality agreement kept after a deal dies, and what proof of destruction do counterparties expect? | Counsel; the owner | The retention rule for confidential documents | [24](24-Data-Governance.md) |
| Q-138 | Which personal data is unavoidable in acquisition research (sellers, brokers, employees in a data room), and on what lawful basis is each kind held? | Counsel | Holding any personal field; the relationship records of [47](47-Deal-Origination.md) | [24](24-Data-Governance.md) |
| Q-139 | Who is the second principal for a downgrade of class, and is any downgrade allowed in Version A? The review recommends none | Owner | Any reuse of a confidential figure outside its case | [24](24-Data-Governance.md) |
| Q-140 | Which accounts does the owner already hold that the platform would use, and in whose legal name is each: the owner's or a company's? The registry starts as this list | Owner | Phase 2 | [17](17-Account-Management.md) |
| Q-141 | ADR 0041 admits one automation: a job the operator runs on the operator's own machine that types a sign-up form under a named approval. Does it stand once "Financial account creation" is protected, and is anything pre-approved at L3, such as a scoped key or an alias inside an existing account? The proposal: the job stays and is not extended; those two are pre-approved | Owner (`OD-16`) | Phase 2 | [17](17-Account-Management.md) |
| Q-142 | Where does the owner keep recovery procedures and codes, and how often is recovery of each critical account drilled? The registry holds a pointer only | Owner | Phase 2 | [17](17-Account-Management.md) |
| Q-143 | Is v14.0's rule the retirement rule: closed after 90 days without paying its way? And who judges that when decisions are rare (`Q-133`)? | Owner | Phase 2 | [17](17-Account-Management.md) |
| Q-144 | Which domain do the aliases live under, and is it held in the owner's name or a company's? `Q-37` asks which mailbox receives alerts; this asks who owns the names | Owner | Phase 2 for aliases; Phase 3 for alerts | [18](18-Email-Management.md) |
| Q-145 | Does the mail provider offer a read-only delegated scope that can be limited to one label or folder? If not, is forwarding by the owner's own mail rule the method for everything? | Owner, reading the provider's documentation | Phase 2 | [18](18-Email-Management.md) |
| Q-146 | Is the script that texts the owner through a carrier's mail gateway kept as the owner's own tool, retired, or replaced by notices in the command center ([95](95-Mobile-Command-Center.md))? It is the only code found that speaks a mail protocol [V] | Owner | Phase 15 | [18](18-Email-Management.md) |
| Q-147 | Does the new root accept any standing bearer token, or only a signed-in owner session and in-process principals? The four role tokens cannot show that a person is present (ADR 0065). The proposal is none | Owner, in the ADR for `qip-authority` | Phase 2 | [19](19-Identity-Architecture.md) |
| Q-148 | Is the approval key the same passkey that signs in, or a separate key used for nothing else? The proposal is separate, so that a phished session cannot approve | Owner, with `Q-15` | Phase 2 | [19](19-Identity-Architecture.md) |
| Q-149 | When an accountant or counsel needs access, are they a read-only principal, or do they receive exports only? The proposal is exports only in Version A | Owner | Phase 2 for the principal kinds; Phase 25 for a second person | [19](19-Identity-Architecture.md) |
| Q-150 | Does key enrolment stay a reviewed file in the image, as ADR 0120 has it, or become a row written by the kernel on the owner's signature? A file cannot be altered by a running agent; a row can be rotated without a release | The ADR for `qip-authority` | Phase 2 | [19](19-Identity-Architecture.md) |
| Q-151 | Is the broker a module inside the one process in Version A, accepting that other code in that process could read its memory, or a separate small process from the start? The proposal is a module with a private type | The ADR for `qip-authority` | Phase 2 | [20](20-Secrets-Management.md) |
| Q-152 | Which rotations are pre-approved at L3? The proposal is only those a provider's own interface performs within the same account and scope | Owner, as `Q-129` asks for feed repairs | Phase 2 | [20](20-Secrets-Management.md) |
| Q-153 | Do the existing binaries move behind the broker, or keep the resolver? Sixteen files name it today. The proposal is to leave them | Engineering | Phase 2 | [20](20-Secrets-Management.md) |
| Q-154 | Counterparties arrive in Phase 7 and the graph in Phase 11. Are lenders, brokers and investors held as rows of their own service until then and linked afterwards, as proposed, or does the graph move earlier? | Owner, on engineering's recommendation | Phases 7 and 11 | [25](25-Knowledge-Graph.md) |
| Q-155 | What makes a fact verified, and who may mark one by hand? The proposal is one primary source, or two independent sources that agree, and by hand only at L3 with the source named | Owner | Phase 11 | [25](25-Knowledge-Graph.md) |
| Q-156 | Two types are named `KnowledgeGraph`. Which is the persisted one, and does a takedown recorded in the second retract the relations of the first? The proposal is one type, with the takedown calling the retraction by source | Engineering, in the ADR that persists the graph | Phase 11 | [25](25-Knowledge-Graph.md) |
| Q-157 | May a natural person (an owner, a broker) be a node before `Q-138` is answered? The proposal is no: a role on the company until then | Owner, with counsel | Phases 7 and 11 | [25](25-Knowledge-Graph.md) |
| Q-158 | Episodes are modelled in `qip-agents` and again in `qip-ai`, and a six-kind vocabulary sits in `qip-contracts`. Which becomes the persisted one? The proposal is the first, whose rules are the tested ones, with the second kept as its reader | Engineering, in the ADR that persists memory | Phase 11 | [26](26-Institutional-Memory.md) |
| Q-159 | Is a learned embedding bought in Version A? The proposal is no: full text and the in-tree embedder first, and a learned one only if a fixed question set shows a gain, on a tier approved for the class | Owner, on engineering's measurement | Phase 11; Phase 14 for the route | [26](26-Institutional-Memory.md) |
| Q-160 | How long does a lesson live before it must be re-confirmed, and by whom where no outcome can score it? The proposal is 90 days [A], by `svc.ai.evals` where an outcome exists and by the owner otherwise | Owner | Phase 11 | [26](26-Institutional-Memory.md) |
| Q-161 | Are the 21 manifests that hold no language-model capability kept as manifests, for their audit trail and capability checks, or re-registered as plain services so that the roster counts only roles that use a model? The proposal is to keep them and count them apart | Owner, with `Q-112` | Phase 2 for the cap; Phase 14 for retirement | [27](27-Agent-Organization.md) |
| Q-162 | Which manifest type survives: the one in `qip-agents`, or the one in `qip-frontier-ai`? The proposal is the first, extended with the six missing attributes, with the second folded into the gateway's tool policy | The ADR that wires the gateway (`Q-54`) | Phase 14 | [27](27-Agent-Organization.md) |
| Q-163 | Is the development fleet of ADR 0102 accepted, declined or left proposed? It is development tooling with its own ceiling, and is not on this roster either way | Owner | Phase 13 | [27](27-Agent-Organization.md) |
| Q-164 | What are the Version A limits: three handoffs per run, four concurrent runs and the existing presets as they stand? All three are assumptions until a task set is measured | Owner, on engineering's measurement | Phase 2 for the class; Phase 14 for the values | [28](28-Agent-Orchestration.md) |
| Q-165 | The run budget has a cost dimension, and [31](31-Model-Routing.md) reports that the runtime charges a model call in tokens. Which governs when they disagree? The proposal is both: the run stops at whichever is reached first | Engineering, in the ADR that wires the gateway | Phase 14 | [28](28-Agent-Orchestration.md) |
| Q-166 | When a run escalates to a person, where does it land and how many may wait? The proposal is the approvals inbox with a daily cap, so that escalation cannot exhaust the owner | Owner, with [95](95-Mobile-Command-Center.md) | Phase 15 | [28](28-Agent-Orchestration.md) |
| Q-170 | Which open-weight families does the hosted provider offer under terms the owner has read? | The owner, on the engineer's list | The open-source trial; Phase 14 | [30](30-Advanced-AI.md) |
| Q-171 | Does a domain-tuned financial model beat the general balanced tier on the platform's own extraction set? | An experiment in [33](33-Scientific-Discovery.md) | Two ASSESS verdicts; Phase 24 | [30](30-Advanced-AI.md) |
| Q-172 | Is a formal specification of the authority state machine worth its cost against property tests? | The engineer, with [86](86-Autonomy-Authorization.md)'s owner | The verification verdict; Phase 2 | [30](30-Advanced-AI.md) |
| Q-173 | How many trials may be open at once? The recommendation is two | The owner | The pace of every TRIAL row; Phase 14 | [30](30-Advanced-AI.md) |
| Q-174 | What are the hosted provider's measured availability and time to an accepted answer per task class, from the Version A machine? | A measurement in Phase 1 | The second-provider trigger; Phase 1 | [31](31-Model-Routing.md) |
| Q-175 | Does the hosted route pass through cached prefixes and batch submission, and at which discount? | The engineer, by a committed test call | Prompt layout and the batch queue; Phase 1 | [31](31-Model-Routing.md) |
| Q-176 | Which rung constants are replaced by measured values first, and what sample size permits changing one? | `svc.ai.evals`, then the owner | Trust in the benefit report; Phase 14 | [31](31-Model-Routing.md) |
| Q-177 | Is `qip-frontier-ai` linked by the deep-brain root, or are its admission and cap rules merged into the path that runs? | An ADR, on an engineering recommendation | The consolidation; Phase 1 | [31](31-Model-Routing.md) |
| Q-178 | Which loop is closed first: forecast calibration, route selection or lesson memory? The recommendation is calibration | The owner, on the engineer's recommendation | The first learning change; Phase 14 | [32](32-Continuous-Learning.md) |
| Q-179 | How is a change in the link between inputs and outcomes measured on samples this small? | An experiment in [33](33-Scientific-Discovery.md) | The third drift signal; Phase 14 | [32](32-Continuous-Learning.md) |
| Q-180 | What is the replay set: how many old cases, chosen how, and versioned by whom? | The owner | Forgetting prevention; Phase 14 | [32](32-Continuous-Learning.md) |
| Q-181 | If `OD-17` is accepted, where does the sandbox run in Version A, and who patches its interpreter and lockfile? | The owner | The sandbox; Phase 9 | [33](33-Scientific-Discovery.md) |
| Q-182 | What is a family for forecasts, deal screens and route variants, so that a lifetime trial count means something outside strategies? | The engineer, by an ADR | Experiments beyond strategies; Phase 9 | [33](33-Scientific-Discovery.md) |
| Q-183 | What counts as independent replication with one developer: another runner, a later slice, or both? | The owner, on [85](85-Independent-Challenge.md)'s rules | The supported verdict; Phase 9 | [33](33-Scientific-Discovery.md) |
| Q-184 | Which rule admits a Python package, and who reviews it? | The ADR that follows `OD-17` | Every library in [35](35-Mathematical-Intelligence.md); Phase 9 | [33](33-Scientific-Discovery.md) |
| Q-185 | What reconciliation tolerance makes a deal twin calibrated, and who checks it? | The owner, with the accountant of `OD-13` | The calibrated state; Phase 23 | [34](34-Digital-Twins.md) |
| Q-186 | Which published downturn and rate scenarios may be used as shocks under their licences? | The owner, on [16](16-Data-Procurement.md)'s process | The scenario set; Phase 23 | [34](34-Digital-Twins.md) |
| Q-187 | Does the financing model of Phase 5 use this assumption register from the start? | The engineer, with the owner | The financing twin; Phase 5 | [34](34-Digital-Twins.md) |
| Q-188 | Is the counterparty flow ever calibrated, given that no real fill exists? | The owner, under `OD-08` | Use of the market twin beyond stress; Phase 12 | [34](34-Digital-Twins.md) |
| Q-189 | Which forecast targets get a structural or autoregressive model beyond the seasonal naive baseline first? | The engineer, by an experiment | Two method rows; Phase 24 | [35](35-Mathematical-Intelligence.md) |
| Q-190 | Where are the closed-form Bayesian updates written, and against which published examples are they tested? | The engineer | Small-sample estimates for deals; Phase 4 | [35](35-Mathematical-Intelligence.md) |
| Q-191 | If `OD-17` is refused, which functions of the five TRIAL libraries are written in-tree and which are dropped? | The owner, on the engineer's list | The library trials; Phase 9 | [35](35-Mathematical-Intelligence.md) |
| Q-192 | Does a posed problem exist whose size lies above the exact-enumeration limit and inside a provider's qubit ceiling, as the note of ADR 0706 requires? | The engineer, by a committed note | Any hardware run; Phase 24 | [36](36-Quantum-Architecture.md) |
| Q-193 | How is `qip-quantum-profit` connected: folded into the linked path, or kept as a research library? The owner ruled out freezing or removing it | An ADR, with [106](106-Repository-Structure.md)'s owner | The crate count; Phase 24 | [36](36-Quantum-Architecture.md) |
| Q-194 | What does a hardware minute cost today and what free allowance exists? The figures in v14.0 section 56.4 have no reference row | The owner, from the provider's published terms | The monthly ceiling; Phase 24 | [36](36-Quantum-Architecture.md) |
| Q-195 | Is the simulated arm removed from the cycle in Version A, as recommended here? | The owner, on the engineer's recommendation | The Version A composition; Phase 1 | [36](36-Quantum-Architecture.md) |
| Q-196 | Is admission for hosted models folded into the `qip-ai` card registry, or kept as a second record keyed by provider version? | An ADR, on an engineering recommendation | The one registry; Phase 14 | [82](82-Model-Evolution.md) |
| Q-197 | Who labels evaluation items, and how many owner minutes a quarter may the sets consume? | The owner | Every evaluation set; Phase 14 | [82](82-Model-Evolution.md) |
| Q-198 | Is the noise bound two standard errors of the difference, or a fixed margin per task class? | The owner, as an L5 rule | Promotion; Phase 14 | [82](82-Model-Evolution.md) |
| Q-199 | What measured gap and what monthly ceiling would reopen training of own weights under ADR 0706? | The owner | Own weights; Phase 24 | [82](82-Model-Evolution.md) |
| Q-230 | What amount, or share of the price, makes a finding material, and how small a difference may a check call a tie? | Owner, with the accountant (`OD-13`) | Phase 6 | [50](50-Financial-Due-Diligence.md) |
| Q-231 | Up to what price is an accountant's reading of the reconciliation enough in place of a full quality-of-earnings report? | Owner, accountant and lender | Phase 6 | [50](50-Financial-Due-Diligence.md) |
| Q-232 | Which route independent of the seller confirms tax filings and bank balances at this size, at what cost, and with whose consent? | Accountant; lender | Phase 6 | [50](50-Financial-Due-Diligence.md) |
| Q-234 | What share of revenue in one customer ends a case for this owner, and above what share must part of the price depend on that customer staying? | Owner, with counsel | Phase 6 | [51](51-Commercial-Due-Diligence.md) |
| Q-235 | How many customers may be called before signing, at what point, and in whose presence? | Owner; the seller, in each case | Phase 6 | [51](51-Commercial-Due-Diligence.md) |
| Q-236 | What does a person who can replace the seller cost in the target's trade and area, and which source is trusted for it? | Research, from official wage statistics; a recruiter's quote | Phase 6 | [52](52-Operational-Due-Diligence.md) |
| Q-237 | Which staff may be spoken to before signing, by whom, and what may they be told? | Owner, with counsel; the seller | Phase 6 | [52](52-Operational-Due-Diligence.md) |
| Q-238 | Which insurance do the lender and the trade require, and who reviews it for a deal of this size? | An insurance broker; the lender | Phase 6 | [52](52-Operational-Due-Diligence.md) |
| Q-239 | Who reviews the code of a software business, at what price, and how independent of the seller? | Owner (`OD-13`) | Phase 6 | [53](53-Technology-Due-Diligence.md) |
| Q-240 | Does a usual confidentiality agreement let a model read source code, and at which tier? | Counsel (`OD-12`) | Phase 6 | [53](53-Technology-Due-Diligence.md) |
| Q-241 | Which counsel handles small-business purchases as ordinary work in the target's state, and will they quote a fixed fee per stage? | Owner (`OD-13`) | Phase 6 | [54](54-Legal-Due-Diligence.md) |
| Q-242 | Which registers of the first state may software read, under what terms and at what fee? | Research, as licence records | Phase 6 | [54](54-Legal-Due-Diligence.md) |
| Q-243 | Does the chosen trade require the buyer to hold a personal licence, and how long does it take to obtain? | The licensing body; counsel | Phase 3 | [54](54-Legal-Due-Diligence.md) |
| Q-244 | How many of the owner's hours a week may improvement work take in the first year? | Owner | Phase 19 | [60](60-Business-Transformation.md) |
| Q-245 | Who measures a result when the owner is both the proposer and the operator? | Owner, with the company's accountant | Phase 19 | [60](60-Business-Transformation.md) |
| Q-246 | Which results from comparable small businesses, if any, may set a range before anything is tried here? | Research, with a source per range | Phase 19 | [60](60-Business-Transformation.md) |
| Q-247 | How many hours a week will the owner give the company in the first hundred days, and which work stops to make room? | Owner | Phase 17 | [61](61-Post-Acquisition-Planning.md) |
| Q-248 | How long do payroll registration, licences, card processing, insurance and supplier credit take for a new owner where the business is? | Accountant, counsel, providers | Phase 17 | [61](61-Post-Acquisition-Planning.md) |
| Q-249 | How far below last year is still ordinary variation for a small firm over three months? | Research, from the target's own monthly history | Phase 18 | [61](61-Post-Acquisition-Planning.md) |
| Q-250 | Which systems does the company use, and does each offer a permission that only reads? | Owner, with the company's bookkeeper | Phase 18 | [62](62-Portfolio-Company-Operations.md) |
| Q-251 | Which covenants, reports and test dates does the signed loan agreement hold? | Lender and counsel, asked by the owner | Phase 18 | [62](62-Portfolio-Company-Operations.md) |
| Q-252 | What must staff be told, and what may not be read, where the company works? | Counsel | Phase 18 | [62](62-Portfolio-Company-Operations.md) |
| Q-260 | Which banks does the owner already use, and does an accountant or broker the owner knows work with a lender that funds purchases? | Owner | Phase 7 | [56](56-Lender-Discovery.md) |
| Q-261 | What rate, fees and equity would a local programme lender quote today for a purchase near the median size? A general enquiry, with no application, would close `R-40` | Owner, by conversation | Phase 5 | [56](56-Lender-Discovery.md) |
| Q-262 | May software open the pages on which the chosen lenders publish their criteria? Terms differ by site | Owner, per site, with the source record | Phase 7 | [56](56-Lender-Discovery.md) |
| Q-263 | Who reviews a lender package before the owner uses it, and at what price? | Owner | Phase 7 | [56](56-Lender-Discovery.md) |
| Q-264 | Which lawyer with securities experience would the owner consult, and what would a first opinion cost? | Owner | Phase 7 | [57](57-Investor-Discovery.md) |
| Q-265 | What is the smallest share of ownership, and which decisions must stay with the owner, in a business bought with other people's money? | Owner | Phase 5 | [57](57-Investor-Discovery.md) |
| Q-266 | Which investors would a programme lender treat as passive, and which would have to guarantee? | Lender and counsel, asked by the owner | Phase 7 | [57](57-Investor-Discovery.md) |
| Q-267 | If a deal dies before closing, who bears the costs already spent: the owner alone, or the investors too? | Owner, with counsel | Phase 7 | [57](57-Investor-Discovery.md) |
| Q-268 | The agency allows a rebate from the seller tied to results (`R-61`). Does the chosen lender, and does it lower the payments or only shorten the loan? | Lender, asked by the owner | Phase 7 | [58](58-Transaction-Structuring.md) |
| Q-269 | Which liabilities would follow the assets in the owner's state and the target's sector? | Counsel | Phase 6 | [58](58-Transaction-Structuring.md) |
| Q-270 | What does an asset purchase change in tax for this buyer and for a typical seller? | Accountant | Phase 6 | [58](58-Transaction-Structuring.md) |
| Q-271 | How much is commonly held back, and for how long, at this size? The reviewed sources do not say (`R-15`) | Counsel or a broker, asked by the owner | Phase 5 | [58](58-Transaction-Structuring.md) |
| Q-272 | Does the owner accept that the ceiling cannot rise while an offer is open, even if a deal is lost by a small amount? | Owner | Phase 7 | [59](59-Negotiation-Intelligence.md) |
| Q-273 | Which parts of a letter of intent would bind where the owner is, and what length of exclusivity is usual at this size? | Counsel | Phase 7 | [59](59-Negotiation-Intelligence.md) |
| Q-274 | Will the owner record each offer and answer on the day? Neither the ceiling rule nor the scoring works without it | Owner | Phase 7 | [59](59-Negotiation-Intelligence.md) |
| Q-275 | How much of a good year's surplus will the owner leave in the company to grow it, rather than take it out or repay debt early? | Owner | Phase 20 | [63](63-Business-Scaling.md) |
| Q-276 | How long an absence, and which commitments kept meanwhile, would convince the owner that the business runs without the owner? | Owner | Phase 18 | [63](63-Business-Scaling.md) |
| Q-277 | Does the first loan agreement permit a second purchase or a second loan, and on what terms? | The lender's agreement, read by counsel | Phase 20 | [64](64-Mergers-and-Acquisitions.md) |
| Q-278 | Who measures a synergy when one person owns both companies? | Owner, with the accountant | Phase 20 | [64](64-Mergers-and-Acquisitions.md) |
| Q-279 | What did joining two companies of this size cost, and how much business was lost? No source in this review says | Owners who have done it, asked by the owner; an accountant | Phase 20 | [64](64-Mergers-and-Acquisitions.md) |
| Q-280 | Does the owner want to run several companies at all, or is one good one enough? | Owner | Phase 20 | [65](65-Roll-Up-Strategies.md) |
| Q-281 | Whom do the owned company's customers and suppliers name as good, tired or retiring? | The company's manager, asked by the owner | Phase 20 | [65](65-Roll-Up-Strategies.md) |
| Q-282 | At what size, in the target sector, would competition or licensing law need a review before an add-on? | Counsel | Phase 20 | [65](65-Roll-Up-Strategies.md) |
| Q-283 | How much money could be out of reach for ten years without changing the owner's life? | Owner | Phase 22 | [66](66-Private-Equity-Fund-Investing.md) |
| Q-284 | Who confirms the owner's eligibility, and how often must it be confirmed again? | Counsel, or the fund's administrator | Phase 22 | [66](66-Private-Equity-Fund-Investing.md) |
| Q-285 | Which public index is the fair comparison for each kind of fund, chosen before any record is read? | Owner, with the challenger | Phase 22 | [66](66-Private-Equity-Fund-Investing.md) |
| Q-286 | Would licensed fund benchmarks pay for themselves over one or two evaluations? The price is unknown | Owner, on the estimate of [22](22-Value-of-Information.md) | Phase 22 | [66](66-Private-Equity-Fund-Investing.md) |
| Q-287 | How is a fund interest reported for tax, and when do the forms arrive? | Accountant | Phase 22 | [66](66-Private-Equity-Fund-Investing.md) |
| Q-290 | Which licence does the owner want the code to carry, if the repository stays public? | Owner (`OD-10`) | Phase 0 | [70](70-Business-Creation.md) |
| Q-291 | Is the owner willing to sell a few hours a week as a fixed-price service, or must every route run without them? | Owner | Phase 8 | [70](70-Business-Creation.md) |
| Q-292 | Does the owner accept that the contest needs the bot's method to be shared, and that a commercial bot cannot win unless its code is open? | Owner | Phase 8 | [71](71-Revenue-Generation.md) |
| Q-293 | Which ten business owners could the owner talk to without a cold approach? | Owner | Phase 8 | [71](71-Revenue-Generation.md) |
| Q-294 | What would one additional entity cost a year in filings, returns, insurance and bookkeeping where the owner lives? | Accountant (`OD-13`) | Phase 21 | [67](67-Holding-Company-Management.md) |
| Q-295 | How long does the owner want to hold a first purchase, and is running it part of the appeal or a price to pay? | Owner (`OD-05`) | Phase 5 | [68](68-Exit-Strategies.md) |
| Q-296 | Above what single receipt should the ninety-day rule start? | Owner | Phase 18 | [69](69-Capital-Recycling.md) |
| Q-297 | When a capability this process added has gone unused for sixty days, is it switched off, or proposed for removal? The owner declined removals from the present repository on 2026-12-30, so the default is off | Owner | Phase 13 | [74](74-Capability-Expansion.md) |
| Q-298 | Will the owner strike "Silence means go" from v14.0 section 54.3, since section 73.5 now says the opposite? | Owner | Phase 13 | [75](75-Autonomous-Evolution.md) |
| Q-299 | Will the owner make a person's approval a required check for the protected core, given that one person is both author and owner? | Owner (`OD-05`) | Phase 13 | [75](75-Autonomous-Evolution.md) |
| Q-300 | Will the owner switch on the code host's alerts for this repository? It is one free setting | Owner | Nothing. It narrows today's gap at once | [79](79-Technology-Intelligence.md) |
| Q-301 | Can the Rust and web package tools in use enforce a waiting period themselves, or does the check have to? | The build agent, from the tools' own documentation | Phase 13 | [79](79-Technology-Intelligence.md) |
| Q-320 | Does the owner suspend decision 2 of ADR 0124 until the six conditions hold, and accept a record that replaces it? | Owner | Phase 13 | [84](84-Autonomous-SDLC.md) |
| Q-321 | In what order are the 191 waiting protected decisions read? The proposal is a few at a time, those the next release needs first | Owner | The first release | [84](84-Autonomous-SDLC.md) |
| Q-324 | Will the owner open the judge's private repository, under rights no session holds? | Owner | Phase 13 | [81](81-Autonomous-Testing.md) |
| Q-325 | Is the second reader from another vendor worth a second prepaid account, or does another family of the same vendor do? Decide after the first 59 planted changes | Owner | Nothing in Version A | [81](81-Autonomous-Testing.md) |
| Q-326 | Does a mutation tool beat the hand procedure on one money crate, in minutes and in survivors found? If not, the sampled operators are a small script | The build agent, by trial | Check 5 | [81](81-Autonomous-Testing.md) |
| Q-328 | Who works ten deals by hand: the owner, or an accountant at a fee? The proposal is the accountant, once, with the engagement of `OD-13` | Owner | Phase 5 | [109](109-Testing-Strategy.md) |
| Q-329 | Are the two register rows that lean on hollow suites regraded now, or when the suite is replaced? | Owner | Nothing here | [109](109-Testing-Strategy.md) |
| Q-332 | Is the owner told of each escaped defect at once? The proposal: only when it reached money, a record or a control. The rest is monthly | Owner | Phase 13 | [77](77-Autonomous-Bug-Repair.md) |
| Q-336 | What counts as use when the owner is the only user? The proposal: three different days in thirty | Owner | The first day-30 review | [78](78-Autonomous-Feature-Development.md) |
| Q-337 | May the record of opened views ([95](95-Mobile-Command-Center.md)) start now, on the 75 pages of today's portal, for 60 days, so that the next work goes where the owner is? Only page names, kept inside the platform | Owner | Nothing | [78](78-Autonomous-Feature-Development.md) |
| Q-339 | Can a running session's spend be read by something other than the session, so that the cap is dollars and not minutes? | The build agent, from the tool's documentation | Phase 13 | [76](76-Autonomous-Engineering.md) |
| Q-343 | Which of the nine act alone from the first day? The proposal: 1, 2, 5, 7 and 9. The rest wait for their first passed drill | Owner | Phase 13 | [83](83-Self-Healing.md) |
| Q-346 | In which time zone does the night end at 07:00, and on which day is the week signed? A period is a date, so a change of the clocks cannot run a night twice | Owner | Phase 1 | [96](96-Improvement-Scheduler.md) |
| Q-347 | Is a fifth of the build line the right reserve for risk and cost work? The proposal is to start with it and look again after a quarter | Owner | Phase 1 | [96](96-Improvement-Scheduler.md) |
| Q-350 | What does the smallest x86-64 machine with 4 GB, its disk and its outbound address cost a month in this cloud, on the day of adoption? | The owner, from the provider's price page | `OD-18`, Phase 1 | [87](87-Cloud-Infrastructure.md) |
| Q-351 | Why is there no billing account: closed by the owner, suspended by the provider, or expired? Can a new project be billed at all? | Owner | `OD-18`, `OD-11` | [87](87-Cloud-Infrastructure.md) |
| Q-352 | Does the portal stay on the managed runtime, or move onto the host behind a tunnel, once its free allowance is known (`R-44`)? | The Phase 1 session, on a month of invoices | Phase 15 | [87](87-Cloud-Infrastructure.md) |
| Q-354 | Can the provider's firewall match host names at this price, or only address ranges? With ranges, "port 443 anywhere" is all it can say, and the proxy is the only control by name | The Phase 1 session, from the provider's documentation | Barrier 5 | [88](88-Network-Architecture.md) |
| Q-355 | When does the loopback gate on the order-entry adapter reach `main`? **Answered on 2026-12-30**: it came with pull request 370 | Nobody; closed | Nothing | [88](88-Network-Architecture.md) |
| Q-356 | On the low-cost host there is no private network between portal and machine. Does the machine dial out to a tunnel, and whose? | The owner, only if option 2 is chosen | `OD-18` | [88](88-Network-Architecture.md) |
| Q-357 | Which outside accounts are connected to the assistant account that runs development sessions, and which of them does development need? The proposal is none | Owner | Phase 0 | [89](89-Security-Architecture.md) |
| Q-358 | Do sessions open pull requests under a machine identity of their own, and is the agent-boundary check made required? | Owner, in the code host's settings | Phase 0 | [89](89-Security-Architecture.md) |
| Q-359 | Are mail, code host and cloud on passkeys, with recovery by text message removed and a second key stored elsewhere? | Owner | Phase 0 | [89](89-Security-Architecture.md) |
| Q-361 | Which three questions go to counsel first? The proposal: selling a research letter; what may be stored about sellers and staff; what the Apache-2.0 line in a public manifest has granted | Owner, then counsel | `EL-14`, Phase 8 | [90](90-Compliance-Governance.md) |
| Q-362 | In whose name were the three template packages bought, and which published files still come from them? | Owner, from the purchase record | `OD-10` | [90](90-Compliance-Governance.md) |
| Q-363 | How long must books, tax support and deal files be kept in the owner's place? | Accountant (`OD-13`) | Phase 2 | [90](90-Compliance-Governance.md) |
| Q-365 | Which outside service receives the heartbeat and reaches the phone, at what price, and what does it learn about the platform? | Owner | Phase 1 | [91](91-Observability-SRE.md) |
| Q-366 | Which hours are quiet, and may anything other than alert 2 break them? | Owner | Phase 2 | [91](91-Observability-SRE.md) |
| Q-367 | Do the drift and branch-rule workflows stop now, or does the owner make them pass within a week? | Owner (`OD-11`, `Q-358`) | Phase 0 | [91](91-Observability-SRE.md) |
| Q-368 | Where is copy 3: an encrypted drive at another address, or storage at a second provider? | Owner | Phase 1 | [92](92-Disaster-Recovery.md) |
| Q-369 | How long does the provider keep the data of a project with no billing, and has any deadline passed for what is still there? | Owner, from the console and the provider's terms | `OD-11` | [92](92-Disaster-Recovery.md) |
| Q-370 | On `Q-108`: is it enough to keep each released image for a year, and for the life of any loan or holding it helped to decide? | Owner | Phase 13 | [92](92-Disaster-Recovery.md) |
| Q-372 | How long is the first build in a fresh session, and does a cached target directory repay its size? | The Phase 0 session, by measurement | Phase 0 | [94](94-Development-Efficiency.md) |
| Q-373 | Does code scanning move before the merge, become a nightly report, or end with the move to private? | Owner, with `OD-10` | Phase 0 | [94](94-Development-Efficiency.md) |
| Q-376 | Today's five tabs come from section 40.8 of an earlier blueprint, and a test holds their names. Do they give way to these five? | Owner | Phase 15 | [95](95-Mobile-Command-Center.md) |
| Q-377 | Do a wider grant, limit or ceiling wait until the next morning before they take effect? The proposal is yes | Owner | Phase 2 | [95](95-Mobile-Command-Center.md) |
| Q-378 | May a question that names a deal go to a model vendor? | Owner, with `OD-12` | Phase 15 | [95](95-Mobile-Command-Center.md) |
| Q-379 | Does the first revenue experiment need a public page, and is it the existing site or one page of its own? Until then the eleven public pages stay off | Owner | Phase 8 | [95](95-Mobile-Command-Center.md) |
| Q-380 | Is 1.50 the owner's own margin above the lender's 1.25, and is twelve months the right reserve for a bad year? | Owner | Phase 5 | [55](55-Acquisition-Financing.md) |

287 rows, harvested from 112 documents. 1 answered, 286 open.
<!-- questions:end -->

## 5. Brief coverage

| The brief asks for | Where |
|---|---|
| "Clearly distinguish verified information, assumptions, estimates and unresolved questions" | Section 3.1; the marks are used in every document |
| Outstanding decisions | The [decision register](decision-register.md); item 25 of the summary in [00](00-Executive-Summary.md) |
| "Do not claim completion while material requirements remain unaddressed" | This document and [111](111-Requirements-Traceability.md) are the list of what remains |

## 6. Controls and authorization

| Act | Level |
|---|---|
| Raise a question | L1 |
| Answer an engineering question | The named answerer; recorded as a decision record if it changes a contract |
| Answer an owner decision | The owner only; an agent may prepare the options and may not choose |
| Close a question | By a change that cites it; never by deleting the row |
| Replace an assumption with a measurement | L3, with the measurement quoted |

A question that sits unanswered past the phase it blocks stops that
phase. It is not answered by default.

## 7. Cost and value

Keeping the list costs nothing. Not keeping it is how a design comes to
depend on a guess that nobody remembers making.

## 8. Validation

- `bp4.py check --only contracts refs`: each question identifier is
  declared once and every citation of one resolves.
- At each phase gate: every owner decision and question that blocks the
  phase is answered, with the answer's record cited.
- Quarterly: every `[A]` older than two quarters is measured or
  re-argued.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| The list is read as a to-do list for agents | An agent answers an owner decision | Section 6; owner decisions live in a register agents cannot close |
| Questions accumulate and none closes | The list stops being read | Phase gates refuse to open with a blocker unanswered |
| An unresolved fact is used as if verified | A wrong price or rule in a decision | The provenance rule: the weakest input governs ([49](49-Business-Valuation.md)) |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-63 | Which other accepted records does this set contradict? Section 3.3 came from a title search, not a full read | A session that reads the register of records against the twenty-five review decisions | Acceptance of this set (`OD-07`) |
