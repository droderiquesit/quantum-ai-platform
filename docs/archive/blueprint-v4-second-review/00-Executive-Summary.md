# 00 — Executive Summary

For the owner, to read on a phone. Section 2 asks for four decisions. Section 3
answers the brief's twenty-six closing points under its own headings. Each
point links to the document that argues it.

This is advice. Blueprint v14.0 governs, and nothing here switches anything on
(ADR 0769).

## 1. Verdict

- **What exists is a large, careful paper-trading laboratory that has never
  worked in the world.** 1,413,248 lines of Rust and 13,291 tests
  ([02](02-Existing-Architecture-Audit.md)). Nothing is running. Nobody has
  paid for anything. No forecast was ever compared with what happened.
- **The most valuable thing it can do is say no.** The average small business
  for sale does not quite carry its own loan. The owner would sign a personal
  guarantee of 378,888 dollars to find that out
  ([55](55-Acquisition-Financing.md)).
- **The design is ahead of the evidence.** It scores 72.6 of 100. Readiness
  scores 22.1 ([99](99-Architecture-Scorecard.md)). More documents will not
  close that distance. Use will.
- **Start small.** One machine, one database, 250 dollars a month. A first
  useful product takes 21 to 34 weeks
  ([107](107-Implementation-Roadmap.md)).
- **The plan of record has a hole.** None of its nineteen delivery phases has
  income as its result ([115](115-Executive-Recommendations.md), `Q-92`).

## 2. Four decisions come first

Everything else waits for these. Each has a default, so the answer can be one
word.

| Decision | Default | What waiting costs |
|---|---|---|
| `OD-06` The monthly budget | 250 dollars, until the first income | Phase 1 cannot start |
| `OD-09` Which checks a small change runs | Only the ones it can break. All of them every night | 16 to 17 minutes for every change, a one-word change too |
| `OD-10` The public repository | Make it private today. Its checks then cost about 46 dollars a month, or 11 once `OD-09` is done. Double both to be safe | Anyone can read identifiers and purchased source files |
| `OD-11` The abandoned cloud projects | Look at what they hold, save it, close them | The provider may delete the contents. Two checks fail every day |

The reasons are in the [decision register](decision-register.md), and the
measured minutes in [94](94-Development-Efficiency.md).

```mermaid
flowchart TB
    D["Four decisions"] --> F["One small machine, a cost ledger, a signed approval"]
    F --> S["Find businesses in a narrow target"]
    F --> R["Offer one service to one customer"]
    S --> V["Value one from its own papers"]
    V --> P["First product: a memo a stranger can reproduce"]
    R --> P
    P --> M["Model the loan and the guarantee"]
    M --> C["Check the seller's claims"]
    C --> J["Independent readiness review"]
    J --> A["Real acts: the owner's, one at a time"]
```

## 3. The twenty-six points

### 1. Original architecture score

**42.0 of 100.** On the 26 subjects v14.0 covered it scores 51.4. It said
nothing about buying, valuing, financing or running a company. Method and
evidence: [99](99-Architecture-Scorecard.md).

### 2. Revised architecture score

**72.6 of 100.** 80 is the ceiling for a design nobody has built. A separate
review of the same brief gave its own design 76 and the original 45
([99](99-Architecture-Scorecard.md)).

### 3. Actual implementation readiness

**22.1 of 100.** It was 20.3 before pull request 370. These documents add
nothing to it ([99](99-Architecture-Scorecard.md)). Of 35 gates before
production, three have their evidence today
([110](110-Production-Readiness.md)).

### 4. Top 25 deficiencies

By consequence. The evidence for each is in [03](03-Gap-Analysis.md) section 6.

1. Nothing has run, earned or lost, so no ability is proven.
2. The rules, v14.0 and the brief point in three directions.
3. Buying a business has one screen for a price. It has no source, no reader and no case record.
4. The small program that should hold all authority is not built.
5. v14.0 forbids the personal guarantee that the usual loan demands, and lets a business be bought only from 250,000 dollars of capital.
6. Breadth taxes every change, however small.
7. Forecasts are never scored, so nothing true is learned.
8. There is no relational database, and two decisions refuse one.
9. It cannot read a tax return, a bank statement or a lease.
10. Risk limits watch simulated positions. Nothing watches what the owner owes.
11. There is no register of accounts and subscriptions.
12. The repository is public, with identifiers and purchased source files in it.
13. The cloud design costs more than the platform can carry.
14. Regional cells solve a speed problem that simulated orders do not have.
15. Home-made protocol, storage and numerics code rests on one person.
16. One part holds 16% of the code.
17. There are no real books.
18. Agents are scored on simulated results only, and their number has no cap.
19. There is one model supplier and no test set for any task.
20. There are two web interfaces, and no place to approve anything.
21. There are more governance pages than one person can keep true.
22. The building depends on one vendor's agent sessions.
23. Quantum work shows no benefit at this size.
24. No trading strategy has passed its own proof.
25. There is no plan for a bad purchase, a called loan or a seller's fraud.

### 5. Top 25 improvements

By value to the owner.

1. Show the guarantee beside the cash, for every deal ([55](55-Acquisition-Financing.md)).
2. Cap the price at what verified earnings can repay ([49](49-Business-Valuation.md)).
3. Check a seller's papers against each other, in code first ([50](50-Financial-Due-Diligence.md)).
4. Require the owner's signature for nineteen protected acts. Silence means no ([86](86-Autonomy-Authorization.md)).
5. Make a stop last until a person lifts it. Today a restart lifts it ([95](95-Mobile-Command-Center.md)).
6. Run one process on one small machine ([87](87-Cloud-Infrastructure.md)).
7. Count every cost, and stop work at a cap ([93](93-FinOps.md)).
8. Score every forecast against what happened ([08](08-Metacognition.md)).
9. Give changes a judge that their author cannot edit ([81](81-Autonomous-Testing.md)).
10. Separate who writes a change from who merges it ([84](84-Autonomous-SDLC.md)).
11. Run what a small change can break, and everything each night ([80](80-Architecture-Optimization.md)).
12. Prove a restore every month, from a copy no unpaid bill can reach ([92](92-Disaster-Recovery.md)).
13. Put everything the owner owes on one page, with limits ([42](42-Financial-Risk.md)).
14. Try to earn in Phase 8, not Phase 23 ([71](71-Revenue-Generation.md)).
15. Price every source of data, and collect for a decision ([22](22-Value-of-Information.md)).
16. Keep a register of accounts that never holds a secret ([17](17-Account-Management.md)).
17. Make real and simulated money different types ([44](44-Financial-Accounting.md)).
18. Cap the new agent roles at three ([27](27-Agent-Organization.md)).
19. Pick models by a test on the owner's own work ([31](31-Model-Routing.md)).
20. Register an experiment before it runs, and count every try ([33](33-Scientific-Discovery.md)).
21. Compare every use of money with doing nothing ([73](73-Opportunity-Cost.md)).
22. Keep rejected deals, and reopen one when its reason changes ([46](46-Business-Acquisition-Engine.md)).
23. Price a replacement manager into every purchase ([52](52-Operational-Due-Diligence.md)).
24. Plan for 88 ways to fail, each with a sign and a response ([97](97-Failure-Scenarios.md)).
25. Turn on package alerts, and look weekly ([79](79-Technology-Intelligence.md)).

### 6. Missing intelligence capabilities

Facts are missing, not kinds of intelligence ([07](07-Intelligence-Architecture.md)).

- What happened after each forecast.
- What a seller's papers say when they are read against each other.
- Whether anybody would pay.
- What the owner owes, and how many hours are left.
- What a piece of information is worth before it is bought.

Of the thirty kinds the brief names, twelve are plain code. Twelve pair code
with a rented model. Three are a model alone, and three wait.

### 7. Missing technologies

- PostgreSQL. It needs the owner's decision `OD-19`.
- A document reader whose totals must add up.
- Approval with a key on the owner's device.
- A Python sandbox for research, with no credentials.
- A second private repository for the judge's tests.
- Package alerts that also report moderate flaws.

Of 163 verdicts, 46 are adopt, keep or improve. 64 are hold: no Kubernetes, no
second cloud, no vector database, no quantum hardware
([100](100-Technology-Selection.md)).

### 8. Data acquisition design

- Licence first, price second, collection last.
- Of 93 kinds of data, 36 belong to Version A
  ([14](14-Global-Data-Intelligence.md)).
- Version A pays for none. It uses official sources, alert mail and papers the
  owner supplies ([16](16-Data-Procurement.md)).
- There is no crawler, and no source adds itself
  ([15](15-Data-Discovery.md)).

### 9. Account management design

- A register of about a dozen accounts, each in one of thirteen states
  ([17](17-Account-Management.md)).
- The owner opens, verifies and pays. The platform prepares and reminds.
- Records name a credential and never hold one
  ([20](20-Secrets-Management.md)).

### 10. AI architecture

- Code decides. Models read, extract, draft and criticize
  ([26](26-Institutional-Memory.md) to [31](31-Model-Routing.md)).
- One gateway, one price list, one cap that stops the next call.
- Three new roles in Version A: reader, author and challenger. None approves
  its own work ([27](27-Agent-Organization.md)).
- A model's own confidence is not evidence.

### 11. Quantum architecture

- Keep the rule in force: solve it the ordinary way first, and a tie goes to
  the ordinary answer.
- No quantum computer has ever run a job here. The simulator stops at 24 qubits,
  and ordinary search is exact up to 22 variables
  ([36](36-Quantum-Architecture.md)).
- No money for hardware. A yearly cap on hours. If nothing beats the ordinary
  method, the track pauses for a year
  ([107](107-Implementation-Roadmap.md) phase 24).

### 12. Autonomous evolution architecture

- A gap, a predicted effect, a change, a separate judge, a small release, a
  measured result ([75](75-Autonomous-Evolution.md)).
- Expect about one idea in three to help. Remove the others.
- Every quarter the live version meets a frozen copy of itself. If it fails to
  win two quarters in a row, the factory stops.
- Build the judge before the factory. Silence is a refusal.

### 13. Business acquisition architecture

- A funnel of ten stages. Software moves a case through the first four. After
  that the owner does ([46](46-Business-Acquisition-Engine.md)).
- Its product is a reasoned no.
- The first piece exists since 2026-12-30: `qip deal screen`, on figures typed
  in ([45](45-Private-Equity-Architecture.md)).
- 58% of funded searchers ever buy a company, 48% in a recent group.

### 14. Financing architecture

The median deal, computed in [55](55-Acquisition-Financing.md) [E]:

- Price 420,987 dollars. Loan 378,888. Buyer's cash 42,099.
- The business covers the loan 1.26 times before fees. Lenders want 1.25.
- With the programme's own fee and today's highest allowed rate it is 1.23. It
  fails.
- It passes at 412,606 dollars, or if the owner lives on 78,458 a year.
- That is the bank's margin. With one for the owner, 1.50, the most to pay is
  323,284 dollars.
- The least cash found is 21,049 dollars, under the same guarantee.
- Behind the guarantee stands the buyer's home, wherever the business's own
  assets do not cover the loan.
- After two full fiscal years, a second purchase in the same trade is easier:
  cover of 1.15, and perhaps no cash.

These rules were read in the agency's own text, in force since 2026-10-01
([112](112-Research-References.md), `R-58` to `R-65`).

Nothing here applies for a loan. `OD-02` decides whether a guarantee is allowed
at all, and whether a purchase may come before the 250,000 dollars of capital
that v14.0 asks for.

### 15. Investor sourcing architecture

- Closed until the owner and a lawyer say otherwise (`OD-14`). "Never" is a
  complete answer.
- Drafts only. No list of people, and no way to send anything.
- At the median, outside money cuts the guarantee by 22% and the owner's yearly
  cash by 69% ([57](57-Investor-Discovery.md)).

### 16. Business transformation architecture

- The improvement plan is written before a purchase and is worth nothing in the
  price ([60](60-Business-Transformation.md)).
- First collect money already earned: unbilled work, late invoices, old prices.
- Automate only what already works by hand.
- In the first hundred days, lose nothing
  ([61](61-Post-Acquisition-Planning.md)).

### 17. Portfolio company operating architecture

- Nothing is built until a business is owned.
- Then one page a week: cash, room under the loan's terms, sales against plan,
  what is late ([62](62-Portfolio-Company-Operations.md)).
- People run the company. It keeps its own books, bank and sign-ins.

### 18. Private equity investment architecture

- A design only, until the owner has money that can be out of reach for ten
  years.
- A commitment counts as a debt from the day it is signed.
- A fund that earns 12.5% gives the owner 7.6%, because the money waits
  ([66](66-Private-Equity-Fund-Investing.md)).

### 19. Financial risk architecture

- Keep the market limits: 24 kinds, each seen to fire
  ([42](42-Financial-Risk.md)).
- Add a second set for real life: months of cash, loan payments, guarantees, one
  bank, one customer.
- The platform may tighten a limit alone. Only the owner may loosen one.

### 20. Revenue generation opportunities

In the order to test them ([71](71-Revenue-Generation.md)):

1. One fixed-price service for a small business in the target industry.
2. A strategy honesty check: did the result survive the number of tries?
3. A forecasting contest for bots, as an examination and not as income.
4. A narrow research letter.
5. The deal model, sold to other first-time buyers.

No income is planned from trading. At the recommended budget the platform needs
357 dollars a month of sales to carry itself [E]
([93](93-FinOps.md)).

### 21. Recommended technology stack

- Rust for the core, and the web portal that already exists
  ([100](100-Technology-Selection.md)).
- PostgreSQL and one object store ([05](05-Target-Architecture.md)).
- One virtual machine with 4 GB of memory, in a new and empty project of the
  same cloud ([87](87-Cloud-Infrastructure.md)).
- Terraform and GitHub Actions, as now.
- Rented models behind one gateway. Python only in the sandbox.

### 22. Monthly operating expense scenarios

The build column pays for agent sessions and checks. Sales needed assume a 70%
margin [E]. Prices and arithmetic: [93](93-FinOps.md).

<!-- scenarios:begin -->
| Budget | Build | Models | Cloud | Data | Reserve | Sales needed |
|---|---|---|---|---|---|---|
| $100 | $20 | $40 | $25 | $0 | $15 | $143 |
| $250 | $100 | $75 | $35 | $0 | $40 | $357 |
| $500 | $200 | $150 | $60 | $40 | $50 | $714 |
| $1,000 | $300 | $350 | $120 | $130 | $100 | $1,429 |
| $2,500 | $500 | $900 | $350 | $500 | $250 | $3,571 |
| $5,000 | $800 | $1,800 | $800 | $1,100 | $500 | $7,143 |
| $10,000 | $1,200 | $3,500 | $2,000 | $2,300 | $1,000 | $14,286 |
<!-- scenarios:end -->

The recommendation is 250 dollars until the first income (`OD-06`).

### 23. Recommended initial MVP

**A weekly digest and a valuation memo that a stranger can reproduce.** This is
the end of Phase 4 in [107](107-Implementation-Roadmap.md).

- It is done when three cases are reproduced from the records alone.
- Planted errors in the test papers must all be caught.
- It takes 21 to 34 weeks and 1,213 to 1,961 dollars [E], with the first income
  test included.
- **You can begin this week by hand.** Ten listings, one command that already
  works, one written reason each. It needs no budget and no decision
  ([107](107-Implementation-Roadmap.md) section 3.6).

### 24. Implementation roadmap

All 27 phases of the brief are kept, in a new order
([107](107-Implementation-Roadmap.md)) [E].

| Milestone | After phase | Weeks from the start | Platform cost |
|---|---|---|---|
| Metered machine, signed approval | 2 | 9 to 14 | $520 to $807 |
| First product | 4 | 21 to 34 | $1,213 to $1,961 |
| Independent readiness review | 16 | 58 to 93 | $3,348 to $5,363 |

Nine phases start on an event, such as a purchase that closes, and not on a
date. The owner's phases D0 to D18 stay the plan of record.

### 25. Outstanding decisions

- Twenty-one in all, in the [decision register](decision-register.md). Two were
  answered on 2026-12-30.
- **Now**: `OD-06`, `OD-09`, `OD-10`, `OD-11`.
- **Before Phases 1 and 2**: who may approve what (`OD-16`), where it runs
  (`OD-18`), a database or not (`OD-19`), and whether v14.0's small start is in
  force (`OD-20`). Today it waits for ADR 0768, so three regions are still the
  written start.
- **Before the first sale**: opening one route to income, with real books for
  it (`OD-21`). The older blueprint in force blocks outside customers until then.
- **Before a listing is read**: capital set aside (`OD-04`), who would run the
  business (`OD-05`), which marketplaces (`OD-15`).
- **Before a loan is modelled**: the guarantee (`OD-02`), eligibility
  (`OD-03`).
- **Later**: confidential papers (`OD-12`), advisers (`OD-13`), outside money
  (`OD-14`), a Python sandbox (`OD-17`), real trading (`OD-08`).
- ADR 0768 and ADR 0770 also wait for the owner.
- 286 smaller questions are open, each with a name beside it
  ([113](113-Open-Questions.md)).

### 26. Exact next recommended development prompt

Change any answer, then paste this into a new session. It is the first work of
Phase 0 ([108](108-Prioritized-Backlog.md)), and the answers are the defaults of
the [decision register](decision-register.md).

```text
Start Phase 0 of docs/blueprint-v4-second-review/107-Implementation-Roadmap.md.
If that folder is not on main, read it from the branch
claude/friendly-einstein-cuz49c. It is advice; blueprint v14.0 governs.

My answers:
- OD-06 budget: 250 dollars a month until the first income.
- OD-09 checks: a small change runs only the checks it can break. Everything
  runs every night. No test is deleted, skipped or weakened.
- OD-10 repository: private. I change that setting myself.
- OD-11 old cloud projects: I look at them and close them myself. Write me the
  list of what to look for in each.
- OD-20 small start: yes. One machine and a daily report, not three regions and
  a daily profit quota. Write that as a short record of its own.

Do this on one new branch from main, one commit for each item:
1. FE-0.1.1: record my five answers as decision records. Claim each number in
   the index first. Link my answers of 2026-12-30 and do not ask them again.
2. FE-0.1.2: replace the identifiers in tracked files with placeholders. Add
   their patterns to scripts/check-secrets.sh and show the scan failing on a
   planted example. List every purchased template file. Never print an
   identifier in chat, in a commit or in a log.
3. FE-0.3.2: measure every row of document 98 that can be measured today.
   Write each value with its date and its command.

Rules: CLAUDE.md governs. Paper trading only. No account, no spending, no cloud
change, no contact with anyone, no deployment. Do not push to main and do not
merge. Quote the evidence line of every check, and name every check that did not
run. If something needs me, say it in one line and go on with the rest.
```

## 4. How this review followed the brief

| The brief said | What was done |
|---|---|
| "Treat every existing architectural decision as an unverified proposal" | Each existing decision was judged as an unverified architectural proposal: 163 technologies ([100](100-Technology-Selection.md)), every crate ([106](106-Repository-Structure.md)) and every service ([102](102-Service-Catalog.md)). To treat is not to discard: most were kept |
| "Do not defend previous architectural decisions simply because you created them" | Nothing is defended because of who created it. A decision that stays has its reason beside it ([101](101-Architecture-Decisions.md)). This review also corrected its own: the scores of its first draft, a test count and a freeze the owner declined |
| "Think beyond the capabilities explicitly described in this prompt" | Nine capabilities that the prompt never described explicitly, such as what happens when the owner is ill ([115](115-Executive-Recommendations.md) section 3.4) |
| "Research additional technologies, intelligence, mathematical methods, architectural patterns, investment opportunities and business models" | 65 entries of research, nine of which say what could not be found. Additional methods, patterns and business models that could materially improve the platform are weighed with them ([112](112-Research-References.md)) |
| "Create a comprehensive, technically detailed, implementation-ready and economically realistic master architecture" | The whole is in [116](116-Master-Blueprint.md). It is detailed enough to build Phases 0 to 4. Later phases are drawn on purpose with less detail, because the evidence will change them. That is the honest limit of "implementation-ready" |
| "Preserve all previous blueprint versions" | v14.0, v13.0, v12.0, the cloud blueprint and the first review of this brief stand unchanged where they were |

The board's twenty-nine roles, and the document where each one spoke, are
listed in [03](03-Gap-Analysis.md).

## 5. What this review did not do

- It created no account, contacted nobody, spent nothing, traded nothing and
  deployed nothing.
- It did not run the platform against live data, open the cloud console or read
  the owner's bills.
- No person has checked it. One vendor's models wrote it, and a second session
  of the same vendor is the only other opinion
  ([85](85-Independent-Challenge.md)).
- What was read, measured and not reached is in
  [audit-progress.md](audit-progress.md). `bp4.py check` proves that every
  figure on this page stands in a document it links to. It does not prove that
  the advice is right.
