# 115 — Executive Recommendations

What to do, in what order, and the forty questions the brief asks before the
blueprint may be called finished, each with a correction for its weakness. The
ranked faults are in [03](03-Gap-Analysis.md) section 6, the scores in
[99](99-Architecture-Scorecard.md), the plan in
[107](107-Implementation-Roadmap.md).

## 1. Verdict

- **Answer four open decisions first.** The monthly budget (`OD-06`), whether a
  small change may run only the checks it can break (`OD-09`), whether the
  repository stays public (`OD-10`), and the abandoned cloud project
  (`OD-11`). Everything below waits for them.
- **The largest danger here is not technical.** It is the owner's signature
  under a guarantee of 378,888 dollars for a business whose earnings nobody
  checked. The most valuable thing the platform can do is say no to it with
  reasons.
- **Of the forty answers, 2 rest on something built and tested, 15 on something
  partly built, 18 on a design alone, and 5 on a fact nobody has yet.** An
  answer in the third group is a plan, not a capability.
<!-- answers: TESTED 2 PARTLY 15 DESIGN 18 UNKNOWN 5 -->
- **No delivery phase of record names income as its deliverable.** The owner
  can finish all nineteen and have earned nothing. One line in the plan would
  change that (`Q-92`).
- **Stop writing blueprints after Phase 0.** Three were written in one week.
  Take what is accepted into v14.0, which governs, and archive the rest, this
  set included.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| Stop rules for a platform that earns nothing | v14.0 section 63 | DOCUMENTED | Without dates |
| The owner's direction | `docs/blueprint/owner-decisions-2026-12-30.md` | DOCUMENTED | It governs. This page advises |
| A plan of nineteen delivery phases | `docs/blueprint/components/delivery-plan.md` | DOCUMENTED | [107](107-Implementation-Roadmap.md) section 3.5 maps it to this review's order |
| A first screen for a purchase: claimed earnings cut to what is evidenced, six bad cases, a ceiling price | `backend/crates/services/qip-private-markets` | TESTED | It believes the figures it is given |

## 3. Design

### 3.1 Twelve recommendations, in order

| # | Do this | Because | Who | Done when |
|---|---|---|---|---|
| 1 | Answer `OD-06`, `OD-09`, `OD-10` and `OD-11` | Phase 0 cannot end without them, and each week of waiting costs a week | Owner | Four dated lines in the register |
| 2 | Make the repository private, or remove what must not be public | It carries identifiers and purchased template files whose licence forbids passing them on (`R-39`) | Owner | `OD-10` closed; the search of [89](89-Security-Architecture.md) finds nothing |
| 3 | Look at the abandoned cloud project, then close it or pay for it | The provider may delete what is in it on a date nobody has checked (`Q-369`) | Owner | `OD-11` closed, with a list of what it held |
| 4 | Give income a line in the delivery plan | A plan that never mentions a customer will not produce one | Owner | `Q-92` answered |
| 5 | Set the cap on a personal guarantee and the end date of the search before reading listings | After a business has been liked, both numbers move | Owner | `OD-02` and `Q-47` answered in writing |
| 6 | Start the record of forecasts with the nightly paper cycle | A record can only be earned with time. Each month without one is lost | Phase 1 | Every forecast past its horizon has a score |
| 7 | Prove a restore every month, from a copy no single unpaid bill can reach | It has happened once, in November | Phase 1 | A green restore, dated |
| 8 | Give the merger an identity the author does not have, and require the check on protected paths | One identity can change everything it is judged by | Phase 2 | A planted change to a limit is refused |
| 9 | Build the reading and reconciling of a seller's papers next | It is where one mistake costs more than the platform ever will | Phases 4 and 6 | Every planted fault is caught, no clean set rejected |
| 10 | Let a small change run the checks it can break, and all of them every night | 104 job-minutes for one corrected sentence | Phase 0 | Median time to merge halved |
| 11 | Turn on the code host's alerts for packages, and look weekly | 29 known flaws stood in the web packages while the pipeline reported none ([79](79-Technology-Intelligence.md)) | Owner, one switch | No known flaw older than its deadline in [79](79-Technology-Intelligence.md) |
| 12 | Take accepted points into v14.0 and stop | A rising design score with a flat readiness score is a warning ([99](99-Architecture-Scorecard.md)) | Owner | One governing document |

```mermaid
flowchart TB
    subgraph WEEK["This week: the owner"]
        D["Four decisions"] --> R["Repository, cloud project"]
        D --> G["Guarantee cap, end date of the search"]
    end
    subgraph MONTHS["First months: Phases 1 and 2"]
        L["One small host, metered"] --> F["Forecasts recorded nightly"]
        L --> B["Restore proven"]
        L --> I["Merger apart from author"]
    end
    subgraph PROOF["Then, side by side"]
        INC["One income route tried on real people"]
        SRC["A weekly list of businesses, then verified earnings"]
    end
    R --> L
    G --> SRC
    I --> INC
    I --> SRC
    INC --> Q{"Ninety days: has anybody paid?"}
    Q -->|"yes"| ON["Continue that route"]
    Q -->|"no"| CUT["Stop building products, keep the search"]
    SRC --> M["A memo that says no, with reasons, or a case for the owner"]
```

### 3.2 Not now

No second purchase, no fund, no roll-up, no approach to an investor, no
quantum hardware, no second region, no fleet of agents, no app in a store, and
no income planned from trading. Each has its page here and the event that
would open it. Switched off costs little. Built early costs attention, which is
the one thing that cannot be bought back.

### 3.3 One disagreement, recorded once

On 2026-12-30 the owner decided that breadth is intended, that acquisition is
one engine of eight, and that proposals to reduce the platform are declined
(ADR 0769). This set was corrected to follow that. The reviewer keeps one
doubt, about order and not about scope: nineteen phases that never name a payer
can all be finished by a platform nobody pays for. What would settle it is a
number: at the first ninety-day checkpoint, the share of hours spent on
something a person outside would pay for. The decision stands either way.

### 3.4 What nobody had asked about

The answer to `Q40`. None of these is in the brief, and only the marked ones
were in v14.0.

| Missing capability | Why it matters | Where it now lives |
|---|---|---|
| The owner is ill, away or dies | Someone must know what to stop and whom to call | One sealed page, no password in it ([92](92-Disaster-Recovery.md)) |
| Consent at home | The lender must take a home the buyer owns alone and consider one held with a spouse, and a spouse's shares count with the buyer's (`R-62`) | New: part of `OD-02` (`Q-93`) |
| The owner's hours as a budget, with a cap (v14.0 has a target of thirty minutes a week) | They run out before the money does (`F85`) | [73](73-Opportunity-Cost.md), [96](96-Improvement-Scheduler.md) |
| The owner's own trade: what they know, enjoy and will not do | A business that needs a skill the buyer lacks is a worse business for that buyer | The thesis ([47](47-Deal-Origination.md)); `OD-05` |
| Insurance, as a register with renewals and exclusions | An uninsured fire ends a leveraged company (`F81`) | [41](41-Capital-Management.md), Phase 10 |
| Safe when ignored | Nobody will look at it for two weeks at some point | [91](91-Observability-SRE.md) |
| A planned end | Closing well keeps the record. Closing badly loses it, as November did | [97](97-Failure-Scenarios.md) section 3.3 |
| "Nothing bought" as a good result (v14.0 says it of trades) | A search that must end in a purchase will end in a bad one | An end date and a budget (`Q-47`) |
| A reader from outside, once a quarter | Every reviewer so far is a model from one vendor | [85](85-Independent-Challenge.md); `Q-91` |

## 4. Contracts

This document owns no events, paths or tables.

## 5. Brief coverage

The brief adds: "Provide corrective recommendations for every material
weakness." The last column provides them: one corrective recommendation, with a
measure, for the material weakness behind every answer.

The forty questions are the brief's own words. **Today** starts with one of
four words: `TESTED`, something here does it and a test proves it; `PARTLY`,
some of it exists; `DESIGN`, only these pages; `UNKNOWN`, it waits for a fact
nobody has written down. Figures come from the linked documents.

### 5.1 The platform

| # | Question | Answer | Today | Correct it by |
|---|---|---|---|---|
| Q1 | What could cause this platform to fail? | Three things first. Money and hours go on being spent while nothing is sold (`F75`, `F88`). The owner signs a guarantee on a bad purchase: 378,888 dollars against 42,099 of cash at the median (`F17`, `F20`; [55](55-Acquisition-Financing.md)). The code outgrows the one person who must check it (`F69`). After those: an unpaid bill, and work that stops when one vendor's sessions do ([97](97-Failure-Scenarios.md), [92](92-Disaster-Recovery.md)) | PARTLY: the stop rules are written and have no dates | Trying one income route before Phase 4 (`Q-14`), capping the guarantee before the search (`OD-02`), dating the stop rules in Phase 0. `P0`. Measure: a payment, or a written no, at the ninety-day checkpoint |
| Q2 | Which assumptions are incorrect? | Nine. Breadth is value ([80](80-Architecture-Optimization.md)). More agents are more intelligence ([27](27-Agent-Organization.md)). Little cash in is little risk ([55](55-Acquisition-Financing.md)). Quantum computing helps at this size ([36](36-Quantum-Architecture.md)). A green check means safe ([109](109-Testing-Strategy.md)). A merged change is progress ([75](75-Autonomous-Evolution.md)). A paper profit is money ([39](39-Paper-Trading.md)). Silence is consent ([86](86-Autonomy-Authorization.md)). A listing's earnings are the business's ([48](48-Business-Discovery.md)) | PARTLY: some still stand in the governing text, such as silence in v14.0 section 54.3 (`Q-298`) | Carrying each accepted correction into v14.0 and into no second document. `P0`, Phase 0. Measure: no corrected assumption is still asserted there |
| Q3 | What intelligence is still missing? | Facts, not models. What happened after each forecast: none has been scored against a real outcome ([07](07-Intelligence-Architecture.md)). What a seller's papers say when read against each other ([50](50-Financial-Due-Diligence.md)). Whether anyone would pay ([71](71-Revenue-Generation.md)). What the owner owes, and how many hours are left ([42](42-Financial-Risk.md), [73](73-Opportunity-Cost.md)) | DESIGN: a scorer exists and nothing calls it | A ledger of forecasts from the first nightly cycle, so that the record ages while the rest is built. `ADD`, `P0`, Phase 1. Measure: every forecast past its horizon has a score |
| Q4 | What technologies have been overlooked? | Plain ones. A relational database ([23](23-Data-Architecture.md)). Reading documents and checking them against their own totals ([50](50-Financial-Due-Diligence.md)). Approval with a device key ([19](19-Identity-Architecture.md)). A judge with private tests ([81](81-Autonomous-Testing.md)). A restore that is proven ([92](92-Disaster-Recovery.md)). A package scan that also reports moderate flaws ([79](79-Technology-Intelligence.md)) | DESIGN | Database, restore and device key in Phases 1 and 2, documents in Phase 4, the judge in Phase 13. `ADD`, `P0` to `P1`. Measure: one restore a month; no `L5` act without the key |
| Q5 | Which components are unnecessarily expensive? | The road to a merge: 16 to 17 minutes and about 104 job-minutes for any change, however small ([94](94-Development-Efficiency.md)). The cloud plan of November: 940 to 1,290 dollars a month for simulated orders (`R-31`). Regional cells for a speed problem that simulated orders do not have: 115,188 lines ([02](02-Existing-Architecture-Audit.md), [106](106-Repository-Structure.md)). Tests that cannot fail: 155 of 2,407 in the acceptance suites ([109](109-Testing-Strategy.md)) | PARTLY: cells and cloud are switched off, so they cost checking and not rent | Checks chosen by what a change can break (`OD-09`) and one small host (`OD-18`). `IMPROVE`, `P0`, Phases 0 and 1. Measure: job-minutes for each merged change |
| Q6 | Which capabilities have the greatest economic value? | In order: refusing a bad purchase, proving a seller's earnings, knowing the highest price that still works, one service that one customer pays for, knowing what each thing costs ([49](49-Business-Valuation.md), [50](50-Financial-Due-Diligence.md), [55](55-Acquisition-Financing.md), [71](71-Revenue-Generation.md), [93](93-FinOps.md)). One median guarantee equals 126 years of the platform at 250 dollars a month [E]. None of the five needs a new model | PARTLY: the first screen of a purchase exists; nothing checks what it is fed | Phases 3 to 6 and 8 before other new capability. `P1`. Measure: each case has verified earnings and a ceiling before the owner talks about price |
| Q7 | How can the platform operate at one-tenth the cost? | By design and not by a cheaper supplier: one small host, nothing standing in the cloud, a stable prompt read from cache, work that can wait sent in batches, and a cap on each line ([93](93-FinOps.md)). 100 dollars a month is about a tenth of the November plan; 250 is recommended. At eight tokens in for one out, caching and batches buy four times the work for the same money [E] | UNKNOWN: the price of the sessions that build it (`R-43`) | Deciding the budget (`OD-06`), metering every call, stopping at the cap. `ADD`, `P0`, Phase 1. Measure: the month's bill against the cap |
| Q8 | How can it survive twelve months without revenue? | By costing little and owing nothing. A year at 250 dollars a month is 3,000. At months three, six, nine and twelve something chosen beforehand is cut ([97](97-Failure-Scenarios.md) section 3.3). Never borrow for running costs, draw on Protected reserves, lower the hurdle, or trade real money to earn the cost back | PARTLY: v14.0 section 63 has two of the four checkpoints | Four dates counted from the first day of Phase 1. `P0`, Phase 0. Measure: each checkpoint is held within a week of its date |

### 5.2 Learning, and proof that it learned

| # | Question | Answer | Today | Correct it by |
|---|---|---|---|---|
| Q9 | How can it discover information it does not know exists? | By asking why it was surprised. Three things open a question nobody asked: a forecast that missed, a decision refused for want of a fact, papers that disagree. Each becomes a gap with a price on it, and a source is sought only if the answer could change a decision ([08](08-Metacognition.md), [15](15-Data-Discovery.md), [22](22-Value-of-Information.md), [74](74-Capability-Expansion.md)) | DESIGN | The missing fact recorded with every refusal and every miss. `ADD`, `P1`, Phase 9. Measure: share of closed gaps that changed a decision |
| Q10 | How can it continuously improve its own capabilities? | One loop with a different owner for each step: a gap, a predicted effect, a change on a branch, a judge the author cannot edit, a small release, a measured result ([75](75-Autonomous-Evolution.md), [84](84-Autonomous-SDLC.md)). Two changes in work at most. Each quarter the live version meets a frozen copy of itself | PARTLY: 293 merged changes, and no effect of one was ever measured | The judge before the factory. `ADD`, `P1`, Phase 13. Measure: share of changes whose predicted effect was checked afterwards |
| Q11 | How can it prevent ineffective self-improvement? | By expecting it. About one idea in three helps (`R-47`). Each change states its effect first, is compared with doing nothing, and is taken out if the effect does not appear. If the live version fails to beat the frozen one for two quarters, the factory stops and gives its budget back ([75](75-Autonomous-Evolution.md) section 3.6) | DESIGN | Taking the five numbers of that section before the first improvement. `ADD`, `P1`, Phase 13. Measure: changes removed are more than none and fewer than half |
| Q29 | How can it prevent uncontrolled resource consumption? | With caps that stop work and sit outside what they stop. The gateway refuses the next call, the scheduler does not start the next run, a session ends at its limit ([93](93-FinOps.md), [28](28-Agent-Orchestration.md), [76](76-Autonomous-Engineering.md)). No line borrows from another | PARTLY: the repository's gateway meters its own calls; agent sessions are outside it | One meter for all spending. `ADD`, `P0`, Phase 1. Measure: a planted runaway job is stopped, and what it had cost by then |
| Q30 | How can it prevent agents from modifying safeguards? | By separate identities and not by instructions. The author cannot merge. The judge's tests are where the author cannot read them. A change to a control needs the owner's device key ([81](81-Autonomous-Testing.md), [84](84-Autonomous-SDLC.md), [86](86-Autonomy-Authorization.md)) | PARTLY, and weaker than it looks: 293 merges without a recorded review, and the check that asks for a person on protected paths is not one of the 24 required ones | Applying the separation decided on 2026-12-10 and never applied, and making that check required (`Q-320`). `ADD`, `P0`, Phase 2. Measure: planted changes to a limit, a guard and a test are each refused |
| Q31 | How can it prove new AI models improve performance? | On the owner's own finished tasks, set aside before the new model is seen, scored by code or by blind reading, beside the current model ([82](82-Model-Evolution.md), [31](31-Model-Routing.md)). Telling 60% from 75% success takes about 152 items a side ([75](75-Autonomous-Evolution.md)). With fewer, only large differences can be claimed | DESIGN: no set of judged tasks exists | Keeping accepted and rejected work from Phase 4 on. `ADD`, `P2`, Phase 14. Measure: no promotion without its record; a tie keeps the current model |
| Q32 | How can it prove quantum capabilities create value? | Only by beating the best classical method on a problem the owner has, in total time and money. Today that cannot be shown. Classical search is exact up to 22 variables, the simulator stops at 24, and no quantum computer has ever run a job here ([36](36-Quantum-Architecture.md), `R-28`) | TESTED: the classical baseline is solved first and wins a tie (ADR 0006) | No money for hardware; one research job with a record. `RESEARCH`, `P3`, Phase 24. Measure: advantage after all costs, on a problem classical search cannot finish |

### 5.3 Finding and judging a business

| # | Question | Answer | Today | Correct it by |
|---|---|---|---|---|
| Q12 | How can it identify acquisition opportunities before they become widely known through authorized information? | With information anyone may use and few watch: the owner's own relationships, saved-search mail where the marketplace lets software read it, business registries, court and auction notices ([47](47-Deal-Origination.md), [48](48-Business-Discovery.md)). A narrow written thesis shows a fit on the first day. No inside information, no scraping, no promise of hidden deals: this review found no evidence either way that a first-time buyer sees them | UNKNOWN: most marketplaces' terms are unread (`R-22`) | The owner confirming terms for each marketplace (`OD-15`), then measuring each channel. `ADD`, `P1`, Phase 3. Measure: qualified candidates for each owner-hour |
| Q13 | How can it distinguish profitable businesses from misleading acquisition listings? | By treating a listing as a claim. A listing and a guess are different kinds of record ([48](48-Business-Discovery.md)). The cheapest question that can end the case comes first: will the seller hand over filed returns and bank statements? A refusal is an answer ([50](50-Financial-Due-Diligence.md)) | DESIGN: nothing here can read a statement | Disqualifiers in order of cost, before any model reads anything. `ADD`, `P1`, Phases 4 and 6. Measure: every planted fault caught, no clean set rejected |
| Q14 | How can it independently validate seller financials? | With papers the seller did not write: bank statements, a tax transcript released with the seller's signed consent, payroll reports. Revenue is rebuilt from deposits, month by month ([50](50-Financial-Due-Diligence.md)). A professional's report costs 19% to 71% of the buyer's cash at the median, so it is bought last, when the free checks have passed (`OD-13`) | DESIGN | Reconciling in code first and reading by model second. `ADD`, `P1`, Phase 6. Measure: critical findings made before the adviser's, and those missed |
| Q15 | How can it determine the maximum sustainable purchase price? | It is the lower of two numbers: what the verified earnings are worth, and what the business can repay while the owner is paid ([49](49-Business-Valuation.md), [59](59-Negotiation-Intelligence.md)). At the median and 10% that is 420,987 dollars; with the programme's own fee and the highest rate allowed today it is 412,606. If a tenth of the earnings cannot be verified it is 338,160 even before the fee | PARTLY: the new screen gives the highest price at which its cover rules hold, on figures nobody has verified | Fixing the ceiling before the first talk of price and never raising it during one. `ADD`, `P1`, Phase 4. Measure: the same inputs give the same ceiling, to the dollar |
| Q16 | How can it evaluate acquisition financing with minimal personal capital contribution? | By showing what a small deposit hides. The least cash found at the median is 21,049 dollars, under the same 378,888-dollar guarantee with the same home behind it (`R-62`), and under the programme a first purchase with no cash is not available (`R-59`). Structures are ranked by exposure first and return second. One that passes only while the owner is unpaid is refused ([55](55-Acquisition-Financing.md), [58](58-Transaction-Structuring.md)) | DESIGN: one structure can be screened, none are compared | A written cap on the guarantee before the search (`OD-02`). `ADD`, `P1`, Phase 5. Measure: no structure above the cap is shown as viable, by test |
| Q17 | How can it identify suitable investors and lenders? | Lenders: twenty profiles, read again every ninety days, matched on what they publish as fits, does not fit or unknown ([56](56-Lender-Discovery.md)). Investors: nobody is listed or approached until counsel has been asked and the owner has decided, and "never" is a complete answer (`OD-14`, [57](57-Investor-Discovery.md)) | DESIGN | Waiting for a case that has passed Phase 6. `ADD`, `P2`, Phase 7. Measure: criteria still unknown when the owner calls |
| Q18 | How can it determine whether a business can service its acquisition debt? | From verified past earnings, after the owner is paid, and again in seven bad years ([55](55-Acquisition-Financing.md)). At the median, with 80,000 dollars of pay, coverage is 1.26 at 10% against a floor of 1.25, and 1.23 once the programme's fee and today's highest rate are counted. The average deal fails. Before the fee, a tenth less in earnings leaves 245 dollars a year. Growth to come never counts | PARTLY: the new screen runs six bad cases and refuses by its own rule | Making `EL-04` and `EL-05` refusals and not warnings ([42](42-Financial-Risk.md)). `ADD`, `P1`, Phase 5. Measure: a structure below the floor cannot be saved as viable, by test |
| Q34 | What would an experienced investment banker challenge? | "Price is the last thing that closes a small deal." Terms do: the seller's note, the handover, the working capital, and whether the buyer's money is real ([58](58-Transaction-Structuring.md), [59](59-Negotiation-Intelligence.md)). At the median a good year can carry about 6,661 dollars of contingent payment and no more | DESIGN | One page of true facts about the buyer and one sheet of terms with the ceiling beside it, before the first call. `ADD`, `P1`, Phase 5. Measure: offers compared on cash to the owner, not on headline price |
| Q35 | What would a commercial lender challenge? | "Where are your experience, your cash after closing, and three years of returns?" A model's forecast is worth nothing there (`R-58`), and the lender must write down who runs the business and what they have done in the trade (`R-64`). Coverage that holds at 80,000 dollars of pay fails at 100,000 at every rate tested ([55](55-Acquisition-Financing.md)) | UNKNOWN: whether the owner is eligible has not been stated (`OD-03`) | The owner gathering those facts outside the repository, and programme rules read again within ninety days of use. `P1`, Phase 5. Measure: no published criterion unknown on the day of the call |

### 5.4 Owning, comparing and selling

| # | Question | Answer | Today | Correct it by |
|---|---|---|---|---|
| Q19 | How can it improve a business after acquisition? | First by not breaking it: pay, licences, customers and suppliers before any change ([61](61-Post-Acquisition-Planning.md)). Then with money already earned: work never billed, invoices never chased, prices never raised. Automation waits until a process works by hand ([60](60-Business-Transformation.md)) | DESIGN | A plan written before the purchase and worth nothing in the price. `ADD`, `P1` to write in Phase 6, `PX` to run in Phase 19. Measure: a named cost line that stopped, in the company's own books |
| Q20 | How can it operate multiple acquired businesses? | It does not. People do. The platform counts, compares, reminds and drafts ([62](62-Portfolio-Company-Operations.md)). Each company keeps its own books, bank, sign-ins and staff ([67](67-Holding-Company-Management.md)). Two median purchases leave 31,674 dollars a year against 757,776 of guarantees ([64](64-Mergers-and-Acquisitions.md)) | DESIGN | No second purchase until the first has stood at plan for twelve months. `DEFER`, `PX`, Phase 20. Measure: one page a week for each company, each figure traced |
| Q21 | How can it identify complementary acquisition targets? | By asking the people who know. The owned company's customers, suppliers and staff can say who is good and who is retiring ([65](65-Roll-Up-Strategies.md)). Then the same screens as the first purchase, with every synergy counted at zero ([64](64-Mergers-and-Acquisitions.md)) | DESIGN | `DEFER`, `PX`, Phase 20. Measure: a synergy counts once, after it shows in one line of one company's accounts |
| Q22 | How can it scale businesses without excessive hiring or unnecessary infrastructure? | One lever at a time, after twelve months at plan, paid from cash the company has. Growth takes cash first: sales up by a fifth with customers paying in 45 days tie up 14,829 dollars, 94% of a normal year's spare cash ([63](63-Business-Scaling.md)) | DESIGN | Using that document's five yes-or-no tests now, to distrust a seller's growth story. `DEFER`, `PX`, Phase 20. Measure: cash tied up before and after each lever |
| Q23 | How can it assess private equity fund investments? | By cash to the owner and not by the manager's marks. A commitment is a debt from the day it is signed. In the worked example a fund that earns 12.5% a year gives the owner 7.6%, because the money waits until it is called ([66](66-Private-Equity-Fund-Investing.md)) | PARTLY: the code already takes the whole unfunded balance out of free capital | Nothing more until there is money that can be out of reach for ten years (`OD-04`). `DEFER`, `PX`, Phase 22. Measure: the owner's return with the waiting money counted |
| Q24 | How can it determine whether to build, buy or invest? | One table, the same rows for every use: cash in, odds, time to cash, worst loss, owner-hours, and doing nothing first ([72](72-Enterprise-Capital-Allocation.md), [73](73-Opportunity-Cost.md)). Building is the row a purchase must beat, and buying is the row a build must beat ([70](70-Business-Creation.md)) | DESIGN: capital is allocated among trading strategies and nothing else | One engine in place of three crates. `CONSOLIDATE`, `P1`, Phase 6. Measure: no approval without its row for doing nothing |
| Q25 | How can it determine when to sell an owned business? | Once a year, and when a named event happens: would the owner buy it today at this price? A quick sale loses. After one unchanged year 23,242 of 42,099 dollars comes back ([68](68-Exit-Strategies.md)). What pays the owner is the loan repaid, not a better market | DESIGN | `ADD`, `PX`, Phase 21. Measure: the yearly page exists for each asset, holding included |
| Q26 | How can it prevent excessive financial concentration? | With limits on everything the owner holds and owes: one business as a share of net worth, one customer as a share of a target's sales, one bank, the guaranteed total (`EL-06`, `EL-08`, `EL-09` and `EL-12` in [42](42-Financial-Risk.md)). A first purchase breaks the share of net worth by its nature, so the owner sets that number knowing it (`OD-04`) | PARTLY: concentration is limited for the paper book only | `ADD`, `P1`, Phase 10. Measure: each limit has been seen to fire on a planted breach |
| Q27 | How can it recognize when no action is optimal? | Doing nothing is the first row of every comparison, priced at the bill yield, 4.46% (`R-33`). A use with a one-in-five chance must return 5.7 times the money in three years to match it ([73](73-Opportunity-Cost.md)). Too little evidence ends in an abstention that names what would end it ([08](08-Metacognition.md)) | PARTLY: the hurdle exists for trading strategies only | Every use through the hurdle, this platform included. `IMPROVE`, `P1`, Phase 6. Measure: how often the answer was nothing, and what that cost later |
| Q28 | How can it independently verify profitability? | Profit is what a statement the platform did not write says, matched line by line, after models, data, hours and tax ([44](44-Financial-Accounting.md), [98](98-Performance-Metrics.md)). Paper results have a column of their own and are never added in | PARTLY: pull request 370 shows a paper result that refuses to appear when it disagrees with the book | Real and simulated money as different types, and a monthly close. `CONSOLIDATE`, `P1`, Phase 10. Measure: unexplained difference at month end, zero |

### 5.5 What outsiders would say

| # | Question | Answer | Today | Correct it by |
|---|---|---|---|---|
| Q33 | What would an experienced private equity firm challenge? | "Who runs it on Monday, and what do you know that the other buyers do not?" The platform brings preparation. It brings no operator and no relationship. 58% of funded searchers ever buy, 48% in a recent cohort (`R-16`, `R-17`; [45](45-Private-Equity-Architecture.md), [47](47-Deal-Origination.md)) | UNKNOWN: who would run it (`OD-05`) | An operator named before the thesis is written, and a search with an end date (`Q-47`). `P1`, Phase 3. Measure: the thesis names the operator |
| Q36 | What would a quantitative investment firm challenge? | "How many things did you try before this one worked?" Here that is counted for life, on a ladder of seven rungs, and no strategy has climbed it ([37](37-Strategy-Factory.md)). Free daily data carries no edge of its own [A], and costs take what is left ([38](38-Backtesting.md), [39](39-Paper-Trading.md)) | TESTED: the count and the ladder are code | Three families at a time and no income planned from trading. `KEEP`, `P1`, Phase 12. Measure: result after costs against a baseline chosen beforehand, on data used once |
| Q37 | What would an enterprise architect challenge? | "Why 79 crates and seven regional cells for one user?" One program links 64 of the 78 others ([80](80-Architecture-Optimization.md), [106](106-Repository-Structure.md)). The owner has decided that breadth stays. The answer is then a wall: what is switched off must not slow what is on ([05](05-Target-Architecture.md)) | PARTLY: parts can be switched off, and every change still checks them all | Nine fitness functions on each change. `ADD`, `P0`, Phase 0. Measure: packages rebuilt by the median change |
| Q38 | What would a financial risk officer challenge? | "Show me one page with everything you owe." There is none. 24 kinds of limit watch simulated positions, and none reads a guarantee, a tax bill, the months of runway or the money at one bank ([42](42-Financial-Risk.md), [41](41-Capital-Management.md)) | DESIGN | Obligations first, forecasts later. `ADD`, `P1`, Phase 10. Measure: sixteen limits, each seen to fire |
| Q39 | What would an experienced operating CEO challenge? | "Who answers the phone?" A small company runs on the seller's relationships and on a few people who can leave ([52](52-Operational-Due-Diligence.md)). Paying a replacement 100,000 dollars a year and not 80,000 takes coverage from 1.26 to 0.93. Software does not keep a key employee | UNKNOWN: who would run it (`OD-05`) | A replacement manager priced into every case, and the handover agreed before the price ([61](61-Post-Acquisition-Planning.md)). `ADD`, `P1`, Phase 6. Measure: no memo without that line |
| Q40 | What additional capabilities have not been considered anywhere in this prompt or existing blueprint? | Nine, in section 3.4. The first three matter now: what happens when the owner is absent, who at home must agree to a guarantee, and a cap on the owner's hours | DESIGN | Writing the sealed page and answering `Q-93` before the first listing is read. `ADD`, `P0`, Phase 1. Measure: the page is opened in a drill once a year |

## 6. Controls and authorization

| Act | Level | Note |
|---|---|---|
| Accept, change or refuse a recommendation | `L5` | Each is advice. Acceptance is a dated line in the decision register |
| Answer the forty questions again | `L2` | Each quarter, by a reviewer who did not build what is judged ([85](85-Independent-Challenge.md)) |
| Anything outside the platform that follows from an answer | `L5` | The owner, each time |

What this review did not do, as the brief required: it did not create external
accounts, contact business owners, contact investors, submit loan
applications, execute trades, purchase services, provision paid infrastructure
or enter financial commitments.

## 7. Cost and value

- **Cost**: the first five recommendations cost the owner an afternoon and no
  money [A]. Numbers 6 to 11 are inside the budgets of
  [107](107-Implementation-Roadmap.md).
- **Value**: each names a loss that has happened here once or is ordinary in
  small-business purchases. None rests on a forecast of income.
- **Stop condition**: an answer whose `Today` has not moved in two quarters
  gets an owner and a date, or its capability is dropped.

## 8. Validation

- `python3 docs/blueprint-v4-second-review/tools/bp4.py check --only answers` proves that
  each question stands here once in the brief's words, that `Today` starts
  with one of the four words, that every correction has a measure, and that
  the counts in the verdict are the counts in the tables.
- The check cannot tell a good answer from a bad one. That is `Q-91`.
- Mutation to try: change one `DESIGN` to `TESTED`. The check must turn red.

## 9. Risks and open questions

| Risk | Sign | Response |
|---|---|---|
| Forty answers read as forty capabilities | A `DESIGN` answer is quoted as something the platform does | The first word of `Today` travels with the answer |
| The advice is right and nobody has time for it | The four decisions are open after a month | The digest repeats them, first line, with what the wait has cost |
| The reviewer grades its own design kindly | [99](99-Architecture-Scorecard.md) section 3.4 | A reader from outside |

| Question | Text | Who | Blocks |
|---|---|---|---|
| Q-92 | Which delivery phase takes "a first outside payment, or a written no" as its deliverable, and by what date? | Owner | Recommendation 4; the ninety-day checkpoint |
| Q-93 | Who else at home must agree before a guarantee is capped, and where is that agreement kept, outside this repository? | Owner; a lawyer for what the law requires | `OD-02` |
