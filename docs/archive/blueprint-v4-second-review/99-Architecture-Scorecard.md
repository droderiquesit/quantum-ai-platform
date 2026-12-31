# 99 — Architecture Scorecard

How good the design is, and how much of it exists: two different numbers, kept
apart. The gates that turn a design into something to rely on are in
[110](110-Production-Readiness.md). Every score here is a judgement with its
reason beside it, not a measurement [E].

## 1. Verdict

- **The original architecture scores 42.0 of 100, the revised one 72.6.** The
  original loses most where the brief is new: buying, valuing, financing and
  running a company were absent from v14.0 until 2026-12-30. On the 26
  dimensions it did address it scores 51.4, and the revision 73.7.
- **Actual implementation readiness is 22.1 of 100.** It was 20.3 before pull
  request 370, whose code is counted in the higher figure. **This set of
  documents adds nothing to it.** A design earns no readiness.
- **The distance between 72.6 and 22.1 is the honest size of the work.** More
  documents do not close it.
- **Do not trust the revised column fully.** Its author wrote the design. An
  independent session that worked from the same brief, and had not seen these
  scores, gave 45 for the original, 76 for its own revision and 19 for
  readiness (section 3.4). The two agree on the order of things.
- **Do not aim at 100.** A rise in the architecture column that is not followed
  by one in readiness within a quarter is a reason to stop writing.
<!-- scorecard:means 42.0 20.3 72.6 22.1 -->

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| A score of each requirement | The register: 1,584 rows with a state each | IMPLEMENTED | Counts rows. It does not say whether the design is any good |
| A scoreboard in v14.0 | Section 61 of `docs/blueprint/source/algorik-master-blueprint-v14.0.md` | DOCUMENTED | Outcomes to reach, none reached yet |
| Component states | `docs/blueprint/components/`, from pull request 370 | IMPLEMENTED | Planned to tested, computed from the tree. Its two highest states are never granted by a script |
| An independent score of the two blueprints | — | One, by another session of the same vendor | Section 3.4 |

## 3. Design

### 3.1 The two scales

| Score | Architecture: could a stranger build it? | Readiness: does it work? |
|---|---|---|
| 0 | Absent | Nothing |
| 10 | Named | A type, a label or a page |
| 25 to 30 | Drawn, with a gap that would stop a builder | Code with its own tests, never used on real input |
| 40 to 50 | Enough for part of what the brief asks | Runs end to end in the paper loop, in tests |
| 55 | — | **Ceiling for anything that is not deployed** |
| 70 | Enough for all of it: contracts, limits, failures, cost, a stop condition | Used for a month |
| 80 | **Ceiling for a design nobody has built** | Used for a quarter, with the evidence of [110](110-Production-Readiness.md) |
| 90 and more | Proven by use | The same, judged by someone who did not build it |

The original is v14.0 with the code on `main` at `edadd58c`. Readiness now adds
the code of pull request 370, merged on 2026-12-30 as `b7a4db5c`. The mean is unweighted, because any weighting
would be a second opinion hidden inside the first.

```mermaid
flowchart LR
    DOC["A better document"] -->|"moves"| A["Architecture score, at most 80"]
    CODE["Code with tests"] -->|"moves"| R["Readiness, at most 55"]
    RUN["A month of use"] -->|"moves"| R2["Readiness above 55"]
    OUT["A judge who did not build it"] -->|"moves"| R3["Readiness above 80"]
    A -.->|"never"| R
```

### 3.2 The scores

<!-- scorecard:dimensions -->
| # | Dimension | Original architecture | Original readiness | Revised architecture | Readiness now |
|---|---|---|---|---|---|
| 1 | Technical feasibility | 50 | 35 | 78 | 35 |
| 2 | Economic feasibility | 40 | 5 | 68 | 8 |
| 3 | Architecture quality | 62 | 45 | 78 | 45 |
| 4 | Artificial intelligence | 50 | 25 | 75 | 25 |
| 5 | Metacognition | 48 | 25 | 72 | 25 |
| 6 | Scientific discovery | 55 | 30 | 72 | 30 |
| 7 | Causal intelligence | 35 | 20 | 68 | 20 |
| 8 | Continuous learning | 55 | 30 | 72 | 30 |
| 9 | Autonomous evolution | 50 | 25 | 72 | 25 |
| 10 | Data acquisition | 55 | 30 | 76 | 33 |
| 11 | Custom data feeds | 45 | 30 | 72 | 30 |
| 12 | Account management | 50 | 5 | 74 | 5 |
| 13 | Agent orchestration | 58 | 35 | 76 | 35 |
| 14 | Quantum practicality | 65 | 30 | 74 | 30 |
| 15 | Financial strategies | 65 | 40 | 72 | 40 |
| 16 | Capital preservation | 65 | 45 | 80 | 45 |
| 17 | Business acquisition capabilities | 0 | 0 | 78 | 6 |
| 18 | Business valuation | 0 | 0 | 78 | 22 |
| 19 | Acquisition financing | 0 | 0 | 76 | 12 |
| 20 | Investor discovery | 0 | 0 | 62 | 0 |
| 21 | Private equity research | 10 | 5 | 66 | 5 |
| 22 | Operational management | 25 | 0 | 64 | 0 |
| 23 | Business scaling | 15 | 0 | 58 | 0 |
| 24 | Revenue diversification | 50 | 0 | 66 | 0 |
| 25 | Financial governance | 58 | 38 | 78 | 41 |
| 26 | Security | 64 | 40 | 78 | 45 |
| 27 | Compliance | 52 | 28 | 74 | 30 |
| 28 | Resilience | 50 | 20 | 76 | 20 |
| 29 | Scalability | 70 | 20 | 72 | 20 |
| 30 | Maintainability | 32 | 25 | 70 | 27 |
| 31 | Cost efficiency | 38 | 12 | 78 | 15 |
| 32 | Mobile management | 35 | 18 | 72 | 18 |
| 33 | Production readiness | 40 | 8 | 72 | 8 |

### 3.3 Evidence and justification

| # | Dimension | The original design | What exists | What the revision adds |
|---|---|---|---|---|
| 1 | Technical feasibility | Seven regions, a mesh and thirty-five infrastructure modules for one developer; development came up on 13 of 66 attempts | The paper loop runs in tests and on one machine | One machine first; each step up waits for a measured limit ([87](87-Cloud-Infrastructure.md)) |
| 2 | Economic feasibility | v14.0 has honest odds and stop conditions; the deployment planned beside it costs 940 to 1,290 dollars a month (`R-31`) | No income. The daily result now subtracts compute, at a planning price | Seven cost scenarios and a break-even with its assumptions named ([93](93-FinOps.md)). No route to income is proven, so not higher |
| 3 | Architecture quality | Clear layers held by tests; one crate that links 50 others | Built and tested | A second root that cannot reach the kernel; every contract declared once ([05](05-Target-Architecture.md), [102](102-Service-Catalog.md)) |
| 4 | Artificial intelligence | Panel, router, gateway and calibration are designed; no evaluation set for any task, no reading of documents | One path to a hosted model, switched off. The agents that run are rules | A tier for each class of task, evaluation before routing, a budget that stops work ([30](30-Advanced-AI.md), [31](31-Model-Routing.md)) |
| 5 | Metacognition | Forecast scoring is designed, and v14.0 says the loop is not closed | Scores exist for simulated outcomes | Every forecast becomes a scored record, and declining to answer has a price ([08](08-Metacognition.md)) |
| 6 | Scientific discovery | Trial counting for strategies is good; there is no general method | It works for strategies | Registration before the test, and a sandbox without credentials ([33](33-Scientific-Discovery.md)) |
| 7 | Causal intelligence | Two engines, and precedence sometimes read as cause | Tested parts; one is used by nothing | Four standings for a causal claim and a refutation step ([09](09-Causal-Intelligence.md)) |
| 8 | Continuous learning | Learning loops for trading | Weights move on simulated results | Three speeds, and a frozen copy to beat ([32](32-Continuous-Learning.md)) |
| 9 | Autonomous evolution | v14.0 names private tests and planted faults, then lets silence loosen a protection | Agents write and merge the code; no independent judge | The judge stands apart from the factory, and silence is a refusal ([75](75-Autonomous-Evolution.md), [81](81-Autonomous-Testing.md)) |
| 10 | Data acquisition | Licence before use, lineage, two clocks on every record; no mail and no documents | Connectors with tests. Permission is now asked before a page is read | The three lanes a purchase needs, and a price on each source ([14](14-Global-Data-Intelligence.md), [16](16-Data-Procurement.md)) |
| 11 | Custom data feeds | Connectors written by hand, one at a time | Seven, for one shape of feed | A kit, and five repairs it may make alone ([21](21-Custom-Data-Feeds.md)) |
| 12 | Account management | v14.0 section 70 is sound: three kinds of account and one register | No register exists | A lifecycle, alias mail, and a broker that never shows a secret ([17](17-Account-Management.md), [20](20-Secrets-Management.md)) |
| 13 | Agent orchestration | A panel with roles and limits; the roster has no cap | 31 manifests in one process; one has no code behind it | Sixteen attributes for each role, a cap, and delegation one level deep ([27](27-Agent-Organization.md), [28](28-Agent-Orchestration.md)) |
| 14 | Quantum practicality | A classical baseline every time and an entry test. Right | A simulator, and no measured benefit at this scale (`R-28`) | An entry test, a yearly cap on hours, and a year's pause when nothing beats the ordinary method ([36](36-Quantum-Architecture.md), [107](107-Implementation-Roadmap.md)) |
| 15 | Financial strategies | A proof ladder, and evidence that the odds are poor (`R-32`) | Many families coded; none past the ladder | Three families at a time against named baselines ([37](37-Strategy-Factory.md)) |
| 16 | Capital preservation | Limits proven able to fire, on the simulated book | Enforced in the paper loop | Eight pools; runway, debt service, guarantees and concentration in one view ([42](42-Financial-Risk.md), [72](72-Enterprise-Capital-Allocation.md)) |
| 17 | Business acquisition capabilities | Absent from v14.0 until 2026-12-30 | A first screen of one deal, from figures typed into a file | Nine lanes from finding to closing, with each outside act the owner's ([46](46-Business-Acquisition-Engine.md)) |
| 18 | Business valuation | Absent | A tested engine in exact decimals, reached by a command; never used on a real company | Verified earnings, several methods, stress cases and a maximum price ([49](49-Business-Valuation.md)) |
| 19 | Acquisition financing | Absent, and Lock 2 forbids the usual guarantee | Loan payment and coverage are coded. The fee rates in the code came from a secondary source; this review found the agency's own notice and they agree (`R-56`) | Structures compared by cash, coverage and personal exposure ([55](55-Acquisition-Financing.md)) |
| 20 | Investor discovery | Absent | Nothing | Design only, and shut until counsel answers ([57](57-Investor-Discovery.md), [90](90-Compliance-Governance.md)) |
| 21 | Private equity research | A kind of instrument with a place on the liquidity ladder | The same | Fund cash flows, fees and a comparison with public markets ([66](66-Private-Equity-Fund-Investing.md)) |
| 22 | Operational management | v14.0 section 69 describes the platform's own lines of business in eleven layers | Nothing | An operating rhythm, thirteen-week cash and a deputy ([62](62-Portfolio-Company-Operations.md)). No company has tested it, so not higher |
| 23 | Business scaling | Lines of business that double or close | Nothing | Tests before headcount, and a rule for when not to grow ([63](63-Business-Scaling.md)) |
| 24 | Revenue diversification | v14.0 section 47 lists every lawful way to earn | No income of any kind | Routes ranked by evidence and tried one at a time ([71](71-Revenue-Generation.md)) |
| 25 | Financial governance | One ledger with exact attribution, for simulated money | The daily result is now served and reconciled to the book | Real and simulated money are different types; every entry names its entity ([44](44-Financial-Accounting.md)) |
| 26 | Security | Strong boundaries inside the program; nothing on the owner's own accounts | An open venue address and 28 of 29 known web-package flaws were fixed by pull request 370 | Ten threats ranked by loss ([89](89-Security-Architecture.md)) |
| 27 | Compliance | Permission for data, venues and products; none for an activity | Permission records that fail closed | No finding, no activity ([90](90-Compliance-Governance.md)) |
| 28 | Resilience | Failover between regions, and no copy outside the account | Nobody has restored anything | Three copies, two keys and a monthly restore ([92](92-Disaster-Recovery.md), [97](97-Failure-Scenarios.md)) |
| 29 | Scalability | The strongest part of the original design | Nothing runs, so nothing has scaled | Kept as built and switched on later; each step up has a condition ([05](05-Target-Architecture.md)) |
| 30 | Maintainability | 337 decision records, 1,584 register rows and 79 crates for one person | About 104 job-minutes for each change | Checks sorted by what they guard; nine fitness functions ([80](80-Architecture-Optimization.md), [109](109-Testing-Strategy.md)) |
| 31 | Cost efficiency | A cost router for models; no ledger of money spent | Compute is priced at a tariff and not from an invoice | A cost for each result, a cap for each line, and work that stops at it ([93](93-FinOps.md)) |
| 32 | Mobile management | The portal installs on a phone; it holds 75 pages and no approvals inbox | Pages exist; approval from a phone does not | One first screen, and approvals signed with a passkey ([95](95-Mobile-Command-Center.md)) |
| 33 | Production readiness | Gates for a deployment that has not lasted | Nothing is deployed; three of thirty-five gates have their evidence | Thirty-five gates, each judged by someone who did not build the thing ([110](110-Production-Readiness.md)) |

### 3.4 A second opinion

Pull request 370 carries another review of the same brief, made by a different
session. This review's first draft gave means of 42.7, 21.7, 72.5 and 23.5
before the other list was read. Reading it led to the written scales of 3.1 and
to forty changed scores. Of the 31 that can be compared, 30 moved towards the
other list. **So the agreement worth anything is the one before that**:

| | First draft | The other | Mean difference, either way | Within ten points |
|---|---|---|---|---|
| Original architecture | 42.7 | 45.3 | 9.3 | 22 of 33 |
| Revised architecture, each its own | 72.5 | 75.7 | 4.2 | 32 of 33 |
| Readiness now | 23.5 | 18.7 | 7.9 | 25 of 33 |

| Where the final scores still differ most | This | Other | Why |
|---|---|---|---|
| Original: Scientific discovery | 55 | 70 | It credits the counting of trials. This review marks down the missing general method |
| Original: Account management | 50 | 35 | It scored what is built. Section 70 of v14.0 is a sound design with nothing behind it |
| Readiness: Business valuation | 22 | 5 | Its score came before the valuation code in the same pull request |
| Readiness: Artificial intelligence | 25 | 10 | It counts models that have run. This one also counts tested parts |
| Revised: Quantum practicality | 74 | 85 | Its design spends nothing on quantum work. This one keeps a small, capped budget |

Both reviewers come from one vendor and may share a blind spot (`F52` in
[97](97-Failure-Scenarios.md)). A person who has bought a small company would
score rows 17 to 23 better than either.

### 3.5 What would move readiness most

| Step | Rows it moves | Phase of [107](107-Implementation-Roadmap.md) |
|---|---|---|
| The lean process runs every night on its machine for a month | 1, 3, 26, 28, 29, 33 | 1 |
| Every cost arrives from an invoice, not a tariff | 2, 31 | 1 |
| An approval signed on a phone is used for a real decision | 12, 26, 32 | 2 |
| Ten real listings are valued, and a stranger finds the errors | 10, 17, 18, 19 | 3 and 4 |
| One outside customer pays | 2, 24 | 8 |
| A restore on a fresh machine | 28, 33 | 1 |

## 4. Contracts

This document owns no event, path or table. The scores are computed from the
table in 3.2 by `python3 docs/blueprint-v4-second-review/tools/bp4.py check --only scorecard`,
which fails if there are not 33 rows or if a mean in the text is not the mean of
the table. A quarterly score is a fitness value and is stored as one
([80](80-Architecture-Optimization.md)).

## 5. Brief coverage

| The brief's words | Where |
|---|---|
| Independently score the original and revised blueprint from 0 to 100 across | Section 3.2, 33 dimensions. The independence is partial: section 3.4 |
| Provide evidence and justification. | Section 3.3, one row for each |
| Separate architecture completeness from actual implementation readiness. | Two scales with different ceilings, and four columns |

## 6. Controls and authorization

Scoring is `L2`. Accepting a score as a reason to pass a phase is refused: only
the gates of [110](110-Production-Readiness.md) do that. A role does not score
what it built, and where no other role exists the score says so, as this one
does.

## 7. Cost and value

A re-score takes one session and is done once a quarter, after the owner's
quarterly page ([90](90-Compliance-Governance.md)). Value: it shows whether the
work moved the column that matters. Stop condition: two quarters in which
nobody used the score to choose anything.

## 8. Validation

- The command in section 4 recomputes the four means.
- Each readiness score above 40 names something that runs in the paper loop.
- No readiness score passes 55, and no revised score passes 80.
- What would prove a score wrong is in 3.3: the thing named does not exist, or
  something exists that the row says is missing.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| The design's author scores the design | Too high | The second opinion; a ceiling of 80; the owner's discount |
| A single number hides a zero | Four rows have no readiness at all: Investor discovery, Operational management, Business scaling, Revenue diversification | Read the rows, not the mean |
| The score becomes the goal | Documents grow | It cannot pass a gate |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-91 | Who outside this vendor scores rows 17 to 23 once: an accountant, a broker or an owner who has sold a company? The proposal is the accountant of `OD-13`, in the first engagement | Owner | Nothing before Phase 4 |
