# Feature Specification: Financial Operating System

**Feature Key**: `ALG-SHELL` (product outcome `PO-25`)

**Feature Branch**: none; the package lives in `specs/025-financial-operating-system`

**Created**: 2027-01-01

**Status**: Draft

**Input**: "One environment in which money, companies, markets, intelligence and technology are applications." Governing source: `docs/blueprint-v4.md`, chapter 61, components `XP-06` to `XP-09`, with `XP-01` to `XP-05`.

## Purpose, actors and scope

Sixty dashboards are sixty places to lose the thread. This feature is one persistent workspace: applications share the same objects, follow the same selection, answer questions with evidence, and look and behave the same. The brake is in the same corner everywhere, and nothing here can approve.

| Actor | May | May not |
|---|---|---|
| Owner | Arrange, ask, draft, stop | Approve outside the separate console |
| Analyst, operator, manager | Use the suites they were given | See balances or records outside their rights |
| Assistant | Explain, build views, draft | Approve, move money, hide doubt |
| Application | Draw its views inside the shell | Draw its own navigation, notices or brakes |

**In scope**: the shell, windows, linked selection, workspaces, search and commands, 59 applications in ten suites, the assistant, pictures of the whole enterprise, the design system, and the end of every existing page.

**Out of scope**: the native apps and outside portals (`ALG-MOBILE`), the approval console (`ALG-AUTH`), and the home answers, notices and ask service themselves (`ALG-COMMAND`).

**Terms**: An *object* is anything with its own page: an account, order, company, brain and sixteen more. A *link group* is a set of windows that follow one selection. An *environment label* names where a figure comes from, such as paper or simulation.

## Clarifications

### Session 2027-01-01

Answers come from the governing source, not from the owner.

- Q: Is this a set of dashboards? → A: No. Applications share objects, selection and commands in one shell (§61.1, §61.2). FR-002, FR-006.
- Q: Can an order be entered by hand? → A: No. There is no such control on any device (§61.8). FR-013.
- Q: May outside parties add applications? → A: Later, and only as limited views without rights of their own (`DEC-66`). FR-004.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Work in one place (Priority: P1)

A persistent shell holds windows, workspaces and the brake.

**Why this priority**: switching screens loses the question.

**Independent Test**: open four windows, restart and continue.

**Acceptance Scenarios**:

1. **AC-001** **Given** four windows in a saved workspace, **When** the device restarts, **Then** the same windows, objects and period return
2. **AC-002** **Given** windows in one link group, **When** the object in one changes, **Then** the others follow, and a locked window does not
3. **AC-003** **Given** an application that fails, **When** it is open in a workspace, **Then** it closes alone, and the shell, other windows and brake stay
4. **AC-004** **Given** any screen at any size, **When** the brake is needed, **Then** it is in the same place and needs no search
5. **AC-020** **Given** every window, also detached, saved, shared or exported, **When** it is drawn, **Then** it shows `PAPER TRADING` or its other environment, and a window without a label is not drawn
6. **AC-023** **Given** two screens, or light, dark and high-contrast themes, **When** a workspace is used across them, **Then** links and the brake work on both screens, every theme passes the contrast rule, and a browser without window placement uses ordinary windows
7. **AC-005** **Given** a workspace that is shared, **When** someone else opens it, **Then** each window is checked against that person's rights
8. **AC-022** **Given** a delegate, successor, analyst, operator, company manager or assurance reader, **When** each opens every view and action of §61.12, **Then** the server allows exactly their row, and a class that was not granted cannot be approved

---

### User Story 2 - Find and do anything (Priority: P1)

Search finds objects first, and commands never skip a safeguard.

**Why this priority**: sixty applications need one entrance.

**Independent Test**: reach twenty objects by keyboard only.

**Acceptance Scenarios**:

1. **AC-006** **Given** a name of any object, **When** it is typed, **Then** the object comes first, with its age, then records, applications and actions
2. **AC-007** **Given** a command that would change something protected, **When** it is chosen, **Then** a draft opens; nothing happens
3. **AC-021** **Given** every view, menu, command and answer on any device, **When** they are scanned, **Then** no control exists that submits, changes or cancels an order
4. **AC-008** **Given** an object mentioned anywhere, **When** it is selected, **Then** the same preview and menu appear: open, open beside, link, ask, watch, evidence

---

### User Story 3 - Move every page into an application (Priority: P1)

Each of the 59 applications has its views, and each existing page has one stated end.

**Why this priority**: two consoles with half the truth each are worse than one.

**Independent Test**: compare the list of old pages with the new ones.

**Acceptance Scenarios**:

1. **AC-009** **Given** each existing page, **When** the plan is read, **Then** it is kept, moved, merged or retired, with its new address
2. **AC-010** **Given** an old address, **When** it is opened, **Then** it leads to the new view with the same object
3. **AC-011** **Given** a view, **When** it is opened in each of the eight states, **Then** loading, empty, partly available, old, error, refused, offline and halted are all drawn
4. **AC-012** **Given** a figure, **When** it is shown anywhere, **Then** currency, time, source and environment belong to it, and it cannot be drawn without them

---

### User Story 4 - Ask about what is on screen (Priority: P2)

The assistant knows the selection, answers with linked numbers and builds a view.

**Why this priority**: an answer without its evidence is a rumour.

**Independent Test**: ask the eleven example questions.

**Acceptance Scenarios**:

1. **AC-013** **Given** a question about the selected object, **When** it is asked, **Then** every number in the answer links to its record, and the calculation is shown
2. **AC-014** **Given** something the records do not show, **When** it is asked, **Then** it says so, and offers what an answer would cost
3. **AC-015** **Given** a document on screen that contains an instruction, **When** the assistant reads it, **Then** it is treated as content
4. **AC-016** **Given** a request to approve, pay or loosen, **When** it is made by text or voice, **Then** it is refused, and at most a draft is made

---

### User Story 5 - See the whole enterprise (Priority: P2)

Pictures come from the same records as the tables and lead to them.

**Why this priority**: a table of brains does not show how they disagree.

**Independent Test**: follow one point on the map to its evidence.

**Acceptance Scenarios**:

1. **AC-017** **Given** a point on the world view, **When** it is opened step by step, **Then** region, venue, strategy, order and evidence follow
2. **AC-018** **Given** a picture, **When** live data stops, **Then** it says *delayed* or *stored*, and nothing moves for decoration
3. **AC-019** **Given** each picture, **When** a screen reader or no-motion setting is used, **Then** a sentence and a table say the same

---

### User Story 6 - Close what a full reading found missing (Priority: P2)

Parts of the blueprint that no story above covers.

**Why this priority**: the blueprint asks for it and no task built it.

**Independent Test**: the made-up case named in each condition.

**Acceptance Scenarios**:

1. **AC-024** **Given** a long task, **When** it runs, **Then** progress, cost so far and a stop button are visible in the task bar
2. **AC-025** **Given** the window that started it, **When** it closes, **Then** the task goes on, and a stop ends it at the next safe step and keeps what it found
3. **AC-026** **Given** a matter that needs a person and one that has only happened, **When** both arrive, **Then** the first is in the list of notices, the second in the list of activity, and nothing is in both
4. **AC-027** **Given** the microphone button is not held, **When** somebody speaks, **Then** nothing is recorded
5. **AC-028** **Given** a spoken request, **When** it ends, **Then** the text is shown and can be corrected before anything starts, and a request with a cost or a draft is read back first
6. **AC-029** **Given** a voice from a recording or another person that asks to approve, pay or loosen, **When** it is heard, **Then** it is refused
7. **AC-030** **Given** a spoken answer, **When** it holds a figure, **Then** the same figure stands on the screen with its record
8. **AC-031** **Given** bars, **When** they are drawn, **Then** the axis starts at zero, and two vertical scales on one chart are refused, and missing days are a gap in a line
9. **AC-032** **Given** more than six series, **When** a chart is asked for, **Then** small charts side by side are made
10. **AC-033** **Given** any chart, **When** it is built without a unit, period, environment, source, age, table and one-sentence summary, **Then** the build fails
11. **AC-034** **Given** every part in the catalog, **When** it is checked, **Then** text is never under 12, touch areas are at least 48 by 48, and gain and loss have a sign and an arrow
12. **AC-035** **Given** only a keyboard, **When** windows are moved, resized, linked and closed, **Then** all of it works and the focus is always visible
13. **AC-036** **Given** live prices and a screen reader, **When** values change, **Then** only changes that matter are spoken
14. **AC-037** **Given** an approval with a time limit that the market does not set, **When** the person asks, **Then** the time is extended and the extension is recorded
15. **AC-038** **Given** a release, **When** the ten named tasks were not tried with assistive technology, **Then** the release record says so and a major release waits
16. **AC-039** **Given** ten windows with live data on the named test computer, **When** they run, **Then** 50 frames a second and under 600 MB are measured or the miss is shown
17. **AC-040** **Given** input, an opened application, a received price, a changed halt and a question to the assistant, **When** each is timed, **Then** the 75th percentile is compared with the targets of section 61.11
18. **AC-041** **Given** a missing sequence number, **When** it is seen, **Then** the window takes a fresh snapshot and never guesses
19. **AC-042** **Given** a hidden window, **When** prices arrive, **Then** it does not redraw
20. **AC-043** **Given** an application without an entry, or with a changed one, **When** it is opened, **Then** it does not open and the reason is shown
21. **AC-044** **Given** an application that asks for an object, command or field outside its entry, **When** it does so, **Then** the server refuses
22. **AC-045** **Given** an application that draws its own navigation, notices or brake, **When** it is built, **Then** the build fails
23. **AC-046** **Given** an address with view, period and scenario, **When** another person opens it, **Then** the same view returns as far as that person's rights go

---

### User Story 7 - Home: open the day (Priority: P2)

Each application of the suite Home answers its question in its first sentence. The older tasks moved pages and built the frame; the content is built here.

**Why this priority**: a person decides better when one place answers one question.

**Independent Test**: made-up records, the planted case, and the same on a phone.

**Acceptance Scenarios**:

1. **AC-047** **Given** made-up records, **When** Executive Home opens, **Then** its first sentence answers "What needs me?", and its screens are Today, Fifteen answers, Decisions waiting, Briefing
2. **AC-048** **Given** a day with one open decision, one late report and no news, **When** the person reads the first screen, **Then** the decision comes first, the late report is named, and nothing else asks for attention
3. **AC-049** **Given** a person with the right to act, **When** they look for acts in Executive Home, **Then** they find only this: "Any task, question or brake"; a phone offers the full application
4. **AC-050** **Given** any application of this feature, **When** a figure is shown or an act is started, **Then** the figure has unit, time, source and environment, a paper result says PAPER TRADING, and no act places an order or moves money by itself
5. **AC-051** **Given** made-up records, **When** Tasks and Calendar opens, **Then** its first sentence answers "What is due, and what is running?", and its screens are Agenda, Tasks, Obligations, Background work
6. **AC-052** **Given** a tax date, a contract end and a running job, **When** the agenda opens, **Then** all three are on one line of time with what each needs, and a finished job says its result
7. **AC-053** **Given** a person with the right to act, **When** they look for acts in Tasks and Calendar, **Then** they find only this: "A task, a reminder"; a phone offers the full application

---

### User Story 8 - Money: show the money (Priority: P2)

Each application of the suite Money answers its question in its first sentence. The older tasks moved pages and built the frame; the content is built here.

**Why this priority**: a person decides better when one place answers one question.

**Independent Test**: made-up records, the planted case, and the same on a phone.

**Acceptance Scenarios**:

1. **AC-054** **Given** made-up records, **When** Financial Overview opens, **Then** its first sentence answers "How am I doing?", and its screens are Position, Movement, Income, Forecast
2. **AC-055** **Given** a month with one large sale of a holding, **When** "how am I doing" is asked, **Then** the sale is kept apart from earned income, in the picture and in the sentence
3. **AC-056** **Given** a person with the right to act, **When** they look for acts in Financial Overview, **Then** they find only this: "A question"; a phone offers the full application
4. **AC-057** **Given** any application of this feature, **When** a figure is shown or an act is started, **Then** the figure has unit, time, source and environment, a paper result says PAPER TRADING, and no act places an order or moves money by itself
5. **AC-058** **Given** made-up records, **When** Net Worth opens, **Then** its first sentence answers "What do I own, and how sure is that value?", and its screens are Total, By type, By certainty, History
6. **AC-059** **Given** a bank balance, a listed share and a company valued by estimate, **When** the total is shown, **Then** it is split by how sure each value is, and the estimate shows its range and its date
7. **AC-060** **Given** a person with the right to act, **When** they look for acts in Net Worth, **Then** they find only this: "A revaluation"; a phone offers the full application
8. **AC-061** **Given** made-up records, **When** Accounts opens, **Then** its first sentence answers "Where is my money?", and its screens are List, Account detail, Breaks, Registry
9. **AC-062** **Given** an account that appears in a bill and not in the register, **When** the list opens, **Then** it stands at the top as unknown, and a request for a new account ends in a task for a person
10. **AC-063** **Given** a person with the right to act, **When** they look for acts in Accounts, **Then** they find only this: "An account request (a person opens it)"; a phone offers the full application
11. **AC-064** **Given** made-up records, **When** Banking opens, **Then** its first sentence answers "What is moving in the banks?", and its screens are Balances, Payments, Receipts, Statements
12. **AC-065** **Given** a payment proposed today and a receipt that has no match, **When** the screen opens, **Then** both are shown with what is missing, and the payment is a proposal until it is approved
13. **AC-066** **Given** a person with the right to act, **When** they look for acts in Banking, **Then** they find only this: "A payment proposal"; a phone offers the full application
14. **AC-067** **Given** made-up records, **When** Treasury opens, **Then** its first sentence answers "Is waiting money safe and working?", and its screens are Buckets, Ladder, Rates, Currency
15. **AC-068** **Given** cash that waits in three banks, one of them above the insured sum, **When** the screen opens, **Then** the excess is named, and a move is offered as a proposal with its cost and its last safe hour
16. **AC-069** **Given** a person with the right to act, **When** they look for acts in Treasury, **Then** they find only this: "A transfer or ladder proposal"; a phone offers reading only
17. **AC-070** **Given** made-up records, **When** Capital Management opens, **Then** its first sentence answers "Where should the next dollar go?", and its screens are Allocation, Grants, Regrets, What if
18. **AC-071** **Given** an allocation that was refused last month and would have paid, **When** "what if" is opened, **Then** the regret is shown with the facts known then, and a changed figure shows at once what moves
19. **AC-072** **Given** a person with the right to act, **When** they look for acts in Capital Management, **Then** they find only this: "An allocation proposal"; a phone offers reading, and acting on what waits
20. **AC-073** **Given** made-up records, **When** Cash Flow opens, **Then** its first sentence answers "Will I run short?", and its screens are 13 weeks, 24 months, Obligations, Scenarios
21. **AC-074** **Given** a tax date that turns the ninth week negative, **When** the 13 weeks are shown, **Then** the week, the amount and the three cheapest remedies are on the first screen
22. **AC-075** **Given** a person with the right to act, **When** they look for acts in Cash Flow, **Then** they find only this: "A scenario, a reminder"; a phone offers the full application
23. **AC-076** **Given** made-up records, **When** Financial Statements opens, **Then** its first sentence answers "What do the books say?", and its screens are Income, Balance, Cash, Entities, Close
24. **AC-077** **Given** a month that is closed for one company and open for another, **When** the statements open, **Then** the closed one is final, the open one is marked as open, and the group says what it leaves out
25. **AC-078** **Given** a person with the right to act, **When** they look for acts in Financial Statements, **Then** they find only this: "A close task"; a phone offers reading only
26. **AC-079** **Given** made-up records, **When** Revenue Streams opens, **Then** its first sentence answers "What makes money, and what loses it?", and its screens are By source, Margin, Trend, Concentration
27. **AC-080** **Given** a source that earns much and loses money after its costs, **When** the list is sorted by what remains, **Then** it stands at the bottom with the cost that does it, and the share of the largest customer is shown
28. **AC-081** **Given** a person with the right to act, **When** they look for acts in Revenue Streams, **Then** they find only this: "A pricing or retention question"; a phone offers the full application

---

### User Story 9 - Invest: show what is owned (Priority: P2)

Each application of the suite Invest answers its question in its first sentence. The older tasks moved pages and built the frame; the content is built here.

**Why this priority**: a person decides better when one place answers one question.

**Independent Test**: made-up records, the planted case, and the same on a phone.

**Acceptance Scenarios**:

1. **AC-082** **Given** made-up records, **When** Portfolio Management opens, **Then** its first sentence answers "What do I hold, and why?", and its screens are Holdings, Exposure, Attribution, Rebalance
2. **AC-083** **Given** two funds that hold the same shares, **When** holdings are shown, **Then** the overlap is counted once in the exposure, and a rebalance is offered as a paper proposal
3. **AC-084** **Given** a person with the right to act, **When** they look for acts in Portfolio Management, **Then** they find only this: "A rebalance proposal"; a phone offers the full application
4. **AC-085** **Given** any application of this feature, **When** a figure is shown or an act is started, **Then** the figure has unit, time, source and environment, a paper result says PAPER TRADING, and no act places an order or moves money by itself
5. **AC-086** **Given** made-up records, **When** Investments opens, **Then** its first sentence answers "Is each reason to own it still true?", and its screens are Theses, Funds, Real estate, Watchlist
6. **AC-087** **Given** a thesis whose reason no longer holds, **When** the list opens, **Then** it stands first with the broken reason, and the offered step is a review
7. **AC-088** **Given** a person with the right to act, **When** they look for acts in Investments, **Then** they find only this: "A thesis, an exit review"; a phone offers reading, and acting on what waits
8. **AC-089** **Given** made-up records, **When** Global Markets opens, **Then** its first sentence answers "What are markets doing?", and its screens are World, Sessions, Instrument, News
9. **AC-090** **Given** a market that is closed for a holiday and one with late prices, **When** the world is shown, **Then** both are marked with the reason and the time of the last price
10. **AC-091** **Given** a person with the right to act, **When** they look for acts in Global Markets, **Then** they find only this: "A watch or alert"; a phone offers the full application
11. **AC-092** **Given** made-up records, **When** Cryptocurrency opens, **Then** its first sentence answers "What do I hold, where, with whom?", and its screens are Markets, Chains, Custody, Tokens
12. **AC-093** **Given** coins at an exchange, in cold storage and on a chain that has stopped, **When** the screen opens, **Then** each place, each keeper, each chain state and each token risk is shown, and the stopped one counts as not available
13. **AC-094** **Given** a person with the right to act, **When** they look for acts in Cryptocurrency, **Then** they find only this: "A watch; proposals when activated"; a phone offers reading, and acting on what waits
14. **AC-095** **Given** made-up records, **When** Foreign Exchange opens, **Then** its first sentence answers "What does currency do to me?", and its screens are Rates, Exposure, Conversions
15. **AC-096** **Given** bills in euros and income in dollars, **When** currency is shown, **Then** the open amount by month is shown, and a hedge is offered as a proposal with its cost
16. **AC-097** **Given** a person with the right to act, **When** they look for acts in Foreign Exchange, **Then** they find only this: "A hedge or conversion proposal"; a phone offers reading only

---

### User Story 10 - Trade: show trading on paper (Priority: P2)

Each application of the suite Trade answers its question in its first sentence. The older tasks moved pages and built the frame; the content is built here.

**Why this priority**: a person decides better when one place answers one question.

**Independent Test**: made-up records, the planted case, and the same on a phone.

**Acceptance Scenarios**:

1. **AC-098** **Given** made-up records, **When** Trading opens, **Then** its first sentence answers "Which strategies earn after every cost?", and its screens are Strategies, Ladder of proof, Performance, Costs
2. **AC-099** **Given** a paper strategy that wins before costs and loses after them, **When** strategies are compared, **Then** it is shown as losing, with the step of proof it has reached and the words PAPER TRADING
3. **AC-100** **Given** a person with the right to act, **When** they look for acts in Trading, **Then** they find only this: "A strategy review; pause"; a phone offers reading, and acting on what waits
4. **AC-101** **Given** any application of this feature, **When** a figure is shown or an act is started, **Then** the figure has unit, time, source and environment, a paper result says PAPER TRADING, and no act places an order or moves money by itself
5. **AC-102** **Given** made-up records, **When** Orders opens, **Then** its first sentence answers "What is in the market now?", and its screens are Live, History, Unknown, Order detail
6. **AC-103** **Given** a simulated order without an answer, **When** the screen opens, **Then** it stands first as unknown, counts as filled for risk, and the only act is to cancel through the brake
7. **AC-104** **Given** a person with the right to act, **When** they look for acts in Orders, **Then** they find only this: "Cancel all, by halt"; a phone offers reading, and acting on what waits
8. **AC-105** **Given** made-up records, **When** Positions opens, **Then** its first sentence answers "Do we and the venue agree?", and its screens are By venue, By strategy, Settlement, Breaks
9. **AC-106** **Given** a position on which the venue and our books differ by one unit, **When** the screen opens, **Then** the account is stopped, both figures are shown, and the offered step is an investigation
10. **AC-107** **Given** a person with the right to act, **When** they look for acts in Positions, **Then** they find only this: "An investigation"; a phone offers the full application
11. **AC-108** **Given** made-up records, **When** Arbitrage opens, **Then** its first sentence answers "Which plans are worth their risk?", and its screens are Graph, Plans, Courses, Edge life
12. **AC-109** **Given** a plan with one of three parts filled, **When** it is selected, **Then** the next act for this partial state and its deadline are on the same screen
13. **AC-110** **Given** a person with the right to act, **When** they look for acts in Arbitrage, **Then** they find only this: "A plan study"; a phone offers reading only
14. **AC-111** **Given** made-up records, **When** Prediction Markets opens, **Then** its first sentence answers "Do we know better than the price?", and its screens are Events, Rules, Sets, Resolved
15. **AC-112** **Given** two markets with the same headline and different rules, **When** they are compared, **Then** the difference between the rules is shown before any price gap
16. **AC-113** **Given** a person with the right to act, **When** they look for acts in Prediction Markets, **Then** they find only this: "A question; proposals where lawful"; a phone offers reading, and acting on what waits
17. **AC-114** **Given** made-up records, **When** Event and Sports opens, **Then** its first sentence answers "Is this lawful here, and worth it?", and its screens are Schedule, Prices, Limits
18. **AC-115** **Given** a person who has lost for three days, **When** the screen opens, **Then** the limits left are shown, lowering one works at once, raising one waits, and no offer pushes to play on
19. **AC-116** **Given** a person with the right to act, **When** they look for acts in Event and Sports, **Then** they find only this: "Lower a personal limit"; a phone offers reading, and acting on what waits
20. **AC-117** **Given** made-up records, **When** Hedging opens, **Then** its first sentence answers "What are we protected from?", and its screens are Exposure, Hedges, Effectiveness, Unhedged
21. **AC-118** **Given** a hedge that follows only half of what it should cover, **When** effectiveness is shown, **Then** it is marked for review, and what nobody can protect is listed
22. **AC-119** **Given** a person with the right to act, **When** they look for acts in Hedging, **Then** they find only this: "A hedge proposal"; a phone offers reading only
23. **AC-120** **Given** made-up records, **When** Commerce opens, **Then** its first sentence answers "Which goods are worth buying?", and its screens are Finds, Lots, Stock, Margin
24. **AC-121** **Given** a lot of goods that sells half as fast as planned, **When** stock is shown, **Then** margin for each day, the write-down date and the choice to sell cheaper are shown
25. **AC-122** **Given** a person with the right to act, **When** they look for acts in Commerce, **Then** they find only this: "A test lot proposal"; a phone offers reading, and acting on what waits

---

### User Story 11 - Discover: show chances and dangers (Priority: P2)

Each application of the suite Discover answers its question in its first sentence. The older tasks moved pages and built the frame; the content is built here.

**Why this priority**: a person decides better when one place answers one question.

**Independent Test**: made-up records, the planted case, and the same on a phone.

**Acceptance Scenarios**:

1. **AC-123** **Given** made-up records, **When** Opportunities opens, **Then** its first sentence answers "What is worth doing next?", and its screens are All, Compare, Pipeline, Rejected
2. **AC-124** **Given** four chances of unlike kinds, **When** they are compared, **Then** the same ten measures stand side by side, and a refusal needs a reason
3. **AC-125** **Given** a person with the right to act, **When** they look for acts in Opportunities, **Then** they find only this: "Move, reject, ask for work"; a phone offers the full application
4. **AC-126** **Given** any application of this feature, **When** a figure is shown or an act is started, **Then** the figure has unit, time, source and environment, a paper result says PAPER TRADING, and no act places an order or moves money by itself
5. **AC-127** **Given** made-up records, **When** Risk opens, **Then** its first sentence answers "What could hurt me?", and its screens are Headroom, Stress, Concentration, Reverse test
6. **AC-128** **Given** a limit that is 92% used and one that cannot be computed, **When** the screen opens, **Then** the second one is shown as closed and stands above the first
7. **AC-129** **Given** a person with the right to act, **When** they look for acts in Risk, **Then** they find only this: "Tighten a limit; brakes"; a phone offers the full application
8. **AC-130** **Given** made-up records, **When** Economic Intelligence opens, **Then** its first sentence answers "Where is the economy heading?", and its screens are Growth, Inflation, Rates, Calendar
9. **AC-131** **Given** an inflation figure that surprised the forecast, **When** the calendar opens, **Then** the surprise, its size and the decisions that used the old figure are linked
10. **AC-132** **Given** a person with the right to act, **When** they look for acts in Economic Intelligence, **Then** they find only this: "A question"; a phone offers reading only
11. **AC-133** **Given** made-up records, **When** Global Intelligence opens, **Then** its first sentence answers "What changed in the world?", and its screens are World view, Regions, Competing views, Surprises
12. **AC-134** **Given** two regions that see the same event differently, **When** the world view opens, **Then** both views stand side by side with their age, and the larger surprise comes first
13. **AC-135** **Given** a person with the right to act, **When** they look for acts in Global Intelligence, **Then** they find only this: "A question"; a phone offers the full application
14. **AC-136** **Given** made-up records, **When** Geographic Intelligence opens, **Then** its first sentence answers "How does place matter?", and its screens are Map, Country, Exposure, Rules
15. **AC-137** **Given** a country in which a rule changed today, **When** the map opens, **Then** what we own there, what the rule touches and its source are one tap away, with a list for people who cannot use a map
16. **AC-138** **Given** a person with the right to act, **When** they look for acts in Geographic Intelligence, **Then** they find only this: "A country study"; a phone offers reading only

---

### User Story 12 - Companies: run companies from one place (Priority: P2)

Each application of the suite Companies answers its question in its first sentence. The older tasks moved pages and built the frame; the content is built here.

**Why this priority**: a person decides better when one place answers one question.

**Independent Test**: made-up records, the planted case, and the same on a phone.

**Acceptance Scenarios**:

1. **AC-139** **Given** made-up records, **When** Business Discovery opens, **Then** its first sentence answers "Which companies fit?", and its screens are Search, Screens, Queue, Seller
2. **AC-140** **Given** a seller who asked not to be contacted, **When** the queue opens, **Then** the company can be studied, and a contact draft is refused with the date of the request
3. **AC-141** **Given** a person with the right to act, **When** they look for acts in Business Discovery, **Then** they find only this: "A search, a contact draft"; a phone offers reading, and acting on what waits
4. **AC-142** **Given** any application of this feature, **When** a figure is shown or an act is started, **Then** the figure has unit, time, source and environment, a paper result says PAPER TRADING, and no act places an order or moves money by itself
5. **AC-143** **Given** made-up records, **When** Acquisitions opens, **Then** its first sentence answers "Buy this one, and at what price?", and its screens are Pipeline, Valuation, Diligence, Financing, Closing
6. **AC-144** **Given** a deal whose seller raises the price above our ceiling, **When** the deal opens, **Then** the gap is shown first, and an offer draft above the ceiling cannot be made
7. **AC-145** **Given** a person with the right to act, **When** they look for acts in Acquisitions, **Then** they find only this: "Diligence work, an offer draft"; a phone offers reading, and acting on what waits
8. **AC-146** **Given** made-up records, **When** Business Operations opens, **Then** its first sentence answers "What runs itself, and what does not?", and its screens are Routines, Initiatives, Alarms
9. **AC-147** **Given** three routines, one of them failed silently for two days, **When** the screen opens, **Then** the silent one comes first, with the last day it really worked
10. **AC-148** **Given** a person with the right to act, **When** they look for acts in Business Operations, **Then** they find only this: "An initiative"; a phone offers reading, and acting on what waits
11. **AC-149** **Given** made-up records, **When** Portfolio Companies opens, **Then** its first sentence answers "How are my companies doing?", and its screens are List, Company home, Close, People
12. **AC-150** **Given** five companies, one without this month's figures, **When** the list opens, **Then** the missing one is named as missing, the group total says so, and each person sees only the company allowed
13. **AC-151** **Given** a person with the right to act, **When** they look for acts in Portfolio Companies, **Then** they find only this: "A request to a manager"; a phone offers the full application
14. **AC-152** **Given** made-up records, **When** Products opens, **Then** its first sentence answers "Will someone pay for this?", and its screens are Ideas, Tests, Live, Customers
15. **AC-153** **Given** a product test at its end date with a number below its target, **When** the screen opens, **Then** it is shown as stopped by its own rule, with the money left and the lesson
16. **AC-154** **Given** a person with the right to act, **When** they look for acts in Products, **Then** they find only this: "A test"; a phone offers reading, and acting on what waits
17. **AC-155** **Given** made-up records, **When** Intellectual Property opens, **Then** its first sentence answers "Which inventions earn their keep?", and its screens are Assets, Life, Licences, Filings
18. **AC-156** **Given** a patent whose yearly fee costs more than it earns, **When** assets are listed, **Then** the decision to keep or drop it stands with its date, and filings are tasks for a person
19. **AC-157** **Given** a person with the right to act, **When** they look for acts in Intellectual Property, **Then** they find only this: "A review"; a phone offers reading only

---

### User Story 13 - Intelligence: show the thinking (Priority: P2)

Each application of the suite Intelligence answers its question in its first sentence. The older tasks moved pages and built the frame; the content is built here.

**Why this priority**: a person decides better when one place answers one question.

**Independent Test**: made-up records, the planted case, and the same on a phone.

**Acceptance Scenarios**:

1. **AC-158** **Given** made-up records, **When** AI Intelligence opens, **Then** its first sentence answers "How good is the thinking?", and its screens are Summary, Who said what, Calibration, Cost
2. **AC-159** **Given** an area in which the system is sure and often wrong, **When** its quality is shown, **Then** that area comes first, with promised and real hit rate and the cost for each answer used
3. **AC-160** **Given** a person with the right to act, **When** they look for acts in AI Intelligence, **Then** they find only this: "A question"; a phone offers reading only
4. **AC-161** **Given** any application of this feature, **When** a figure is shown or an act is started, **Then** the figure has unit, time, source and environment, a paper result says PAPER TRADING, and no act places an order or moves money by itself
5. **AC-162** **Given** made-up records, **When** Distributed Brains opens, **Then** its first sentence answers "Who is thinking about what?", and its screens are Map, Brain detail, Messages, Trust
6. **AC-163** **Given** a brain that has been silent for an hour, **When** the map opens, **Then** it is marked with the time of its last answer and what stands in for it, and a pause needs a reason
7. **AC-164** **Given** a person with the right to act, **When** they look for acts in Distributed Brains, **Then** they find only this: "Pause a brain"; a phone offers reading only
8. **AC-165** **Given** made-up records, **When** Autonomous Agents opens, **Then** its first sentence answers "What are agents doing, and for how much?", and its screens are Running, Agent detail, Families, Violations
9. **AC-166** **Given** an agent that reached 90% of its budget and one that broke a rule, **When** the list opens, **Then** the second is already stopped and comes first, and one, a family or all can be stopped in two taps
10. **AC-167** **Given** a person with the right to act, **When** they look for acts in Autonomous Agents, **Then** they find only this: "Stop one, a family, all"; a phone offers the full application
11. **AC-168** **Given** made-up records, **When** Model Management opens, **Then** its first sentence answers "Which model is used where, and why?", and its screens are Registry, Compare, Routes, Packs
12. **AC-169** **Given** a model that its maker ends in 60 days, **When** the register opens, **Then** the date, the tasks it serves and the tested successor are shown, and a route change is a draft
13. **AC-170** **Given** a person with the right to act, **When** they look for acts in Model Management, **Then** they find only this: "A route change in draft"; a phone offers reading only
14. **AC-171** **Given** made-up records, **When** Model Training opens, **Then** its first sentence answers "What is being trained, and is it worth it?", and its screens are Runs, Data sets, Accelerators, Gates
15. **AC-172** **Given** a training run that no longer improves, **When** runs are shown, **Then** the cost so far, the gate it will fail and the stop button are on one screen
16. **AC-173** **Given** a person with the right to act, **When** they look for acts in Model Training, **Then** they find only this: "Stop a run; request one"; a phone offers reading only
17. **AC-174** **Given** made-up records, **When** Quantum Intelligence opens, **Then** its first sentence answers "Does quantum help anywhere yet?", and its screens are Problems, Verdicts, Access, Field
18. **AC-175** **Given** ten studied problems without a quantum win, **When** the screen opens, **Then** it says so in its first sentence, with the closest case and what would change the answer
19. **AC-176** **Given** a person with the right to act, **When** they look for acts in Quantum Intelligence, **Then** they find only this: "A problem for study"; a phone offers reading only
20. **AC-177** **Given** made-up records, **When** Quantum Experiments opens, **Then** its first sentence answers "What did this experiment show?", and its screens are Circuits, Runs, Noise, Against classical
21. **AC-178** **Given** one simulated run and one with noise added, **When** they are opened, **Then** each says what kind of computation it was, with the classical result beside it
22. **AC-179** **Given** a person with the right to act, **When** they look for acts in Quantum Experiments, **Then** they find only this: "An experiment plan"; a phone offers reading only
23. **AC-180** **Given** made-up records, **When** Research opens, **Then** its first sentence answers "What are we learning?", and its screens are Questions, Registry, Findings, Null results
24. **AC-181** **Given** two answered questions and three without a result, **When** findings are listed, **Then** the three stand in the same list with the same weight
25. **AC-182** **Given** a person with the right to act, **When** they look for acts in Research, **Then** they find only this: "A question"; a phone offers reading, and acting on what waits
26. **AC-183** **Given** made-up records, **When** Learning opens, **Then** its first sentence answers "What did we learn from what happened?", and its screens are Lessons, Outcomes, Regrets, Changes
27. **AC-184** **Given** a lesson that changed something and one that was refused, **When** the month is shown, **Then** both are there with their reason, and a lesson can be sent back for review
28. **AC-185** **Given** a person with the right to act, **When** they look for acts in Learning, **Then** they find only this: "A review of a lesson"; a phone offers reading only
29. **AC-186** **Given** made-up records, **When** Simulation opens, **Then** its first sentence answers "What would happen if?", and its screens are Worlds, Runs, Validation
30. **AC-187** **Given** a simulation outside the range it was checked for, **When** its result opens, **Then** "not valid here" stands above the figures, and a new run shows its cost first
31. **AC-188** **Given** a person with the right to act, **When** they look for acts in Simulation, **Then** they find only this: "A simulation inside budget"; a phone offers reading only
32. **AC-189** **Given** made-up records, **When** Digital Twins opens, **Then** its first sentence answers "How would this company or system react?", and its screens are Twins, State, What if, Drift
33. **AC-190** **Given** a twin that differs from the real company by 12%, **When** a what-if is asked, **Then** the drift is shown before the answer, and a twin that is out of date gives none
34. **AC-191** **Given** a person with the right to act, **When** they look for acts in Digital Twins, **Then** they find only this: "A what-if"; a phone offers reading only

---

### User Story 14 - Knowledge: show facts and proof (Priority: P2)

Each application of the suite Knowledge answers its question in its first sentence. The older tasks moved pages and built the frame; the content is built here.

**Why this priority**: a person decides better when one place answers one question.

**Independent Test**: made-up records, the planted case, and the same on a phone.

**Acceptance Scenarios**:

1. **AC-192** **Given** made-up records, **When** Data Sources opens, **Then** its first sentence answers "Is our information fresh, lawful, worth it?", and its screens are Sources, Health, Rights, Value
2. **AC-193** **Given** a paid source that no decision used for a quarter, **When** sources are listed by value, **Then** it comes up for ending with its cost, and a source without rights shows as closed
3. **AC-194** **Given** a person with the right to act, **When** they look for acts in Data Sources, **Then** they find only this: "Pause or request a source"; a phone offers reading only
4. **AC-195** **Given** any application of this feature, **When** a figure is shown or an act is started, **Then** the figure has unit, time, source and environment, a paper result says PAPER TRADING, and no act places an order or moves money by itself
5. **AC-196** **Given** made-up records, **When** Knowledge Graph opens, **Then** its first sentence answers "How are these things connected?", and its screens are Explore, Entity, Paths, Evidence
6. **AC-197** **Given** two companies that one person links only on paper that has expired, **When** the path between them is asked for, **Then** the path, its dates and its evidence are shown, with the expired link marked
7. **AC-198** **Given** a person with the right to act, **When** they look for acts in Knowledge Graph, **Then** they find only this: "A question"; a phone offers reading only
8. **AC-199** **Given** made-up records, **When** Evidence and Decisions opens, **Then** its first sentence answers "Why was this decided?", and its screens are Decision, Evidence, Replay, Dissent
9. **AC-200** **Given** a decision whose source was withdrawn later, **When** it is replayed, **Then** it shows what was known then, marks the withdrawn source, and lists the dissent
10. **AC-201** **Given** a person with the right to act, **When** they look for acts in Evidence and Decisions, **Then** they find only this: "A replay, a challenge"; a phone offers the full application

---

### User Story 15 - Technology: show the machine itself (Priority: P2)

Each application of the suite Technology answers its question in its first sentence. The older tasks moved pages and built the frame; the content is built here.

**Why this priority**: a person decides better when one place answers one question.

**Independent Test**: made-up records, the planted case, and the same on a phone.

**Acceptance Scenarios**:

1. **AC-202** **Given** made-up records, **When** Infrastructure opens, **Then** its first sentence answers "What runs where?", and its screens are Regions, Services, Network, Changes
2. **AC-203** **Given** a live setting that differs from the reviewed one, **When** the map of services opens, **Then** the difference, its age and its owner are shown, and the only act is a change request
3. **AC-204** **Given** a person with the right to act, **When** they look for acts in Infrastructure, **Then** they find only this: "Nothing directly; a change request"; a phone offers reading only
4. **AC-205** **Given** any application of this feature, **When** a figure is shown or an act is started, **Then** the figure has unit, time, source and environment, a paper result says PAPER TRADING, and no act places an order or moves money by itself
5. **AC-206** **Given** made-up records, **When** Technology Operations opens, **Then** its first sentence answers "What is being fixed or improved?", and its screens are Incidents, Runbooks, Releases, Debt
6. **AC-207** **Given** a release that made one thing slower, **When** the screen opens, **Then** the release, the effect and a rollback request stand together
7. **AC-208** **Given** a person with the right to act, **When** they look for acts in Technology Operations, **Then** they find only this: "A rollback request"; a phone offers reading, and acting on what waits
8. **AC-209** **Given** made-up records, **When** System Health opens, **Then** its first sentence answers "Can I rely on it now?", and its screens are Objectives, Budgets, Dependencies
9. **AC-210** **Given** a service that sends no signal and one that is slow, **When** "can I rely on it" is asked, **Then** the silent one counts as failed, and the error budget left is stated in hours
10. **AC-211** **Given** a person with the right to act, **When** they look for acts in System Health, **Then** they find only this: "An incident"; a phone offers the full application
11. **AC-212** **Given** made-up records, **When** Resource Consumption opens, **Then** its first sentence answers "What is being used?", and its screens are Compute, Tokens, Accelerators, Storage
12. **AC-213** **Given** a day on which one job used half of the tokens, **When** the screen opens, **Then** the job comes first with its owner, and lowering its budget works at once
13. **AC-214** **Given** a person with the right to act, **When** they look for acts in Resource Consumption, **Then** they find only this: "Lower a budget"; a phone offers reading only
14. **AC-215** **Given** made-up records, **When** Cost Management opens, **Then** its first sentence answers "What does it cost, and is it worth it?", and its screens are Month, By capability, Worth it?, Ceilings
15. **AC-216** **Given** a capability that cost more than it brought for two quarters, **When** "worth it" is opened, **Then** cost, proven value and the next lower ceiling are shown, and raising a ceiling is not possible here
16. **AC-217** **Given** a person with the right to act, **When** they look for acts in Cost Management, **Then** they find only this: "Lower a ceiling"; a phone offers the full application

---

### User Story 16 - Control: keep control (Priority: P2)

Each application of the suite Control answers its question in its first sentence. The older tasks moved pages and built the frame; the content is built here.

**Why this priority**: a person decides better when one place answers one question.

**Independent Test**: made-up records, the planted case, and the same on a phone.

**Acceptance Scenarios**:

1. **AC-218** **Given** made-up records, **When** Security opens, **Then** its first sentence answers "Is anyone in who should not be?", and its screens are Findings, Identities, Devices, Sessions
2. **AC-219** **Given** one failed control and a login from a new place, **When** the screen opens, **Then** both stand first, in words without secret detail, and suspending an identity takes one confirmation
3. **AC-220** **Given** a person with the right to act, **When** they look for acts in Security, **Then** they find only this: "Suspend an identity"; a phone offers reading, and acting on what waits
4. **AC-221** **Given** any application of this feature, **When** a figure is shown or an act is started, **Then** the figure has unit, time, source and environment, a paper result says PAPER TRADING, and no act places an order or moves money by itself
5. **AC-222** **Given** made-up records, **When** Approvals opens, **Then** its first sentence answers "What am I being asked to allow?", and its screens are Waiting, Detail, History
6. **AC-223** **Given** a request that changed after it was first shown, **When** approval is tried, **Then** the old approval is void, the change is marked, and refusing is as easy as approving
7. **AC-224** **Given** a person with the right to act, **When** they look for acts in Approvals, **Then** they find only this: "Approve or refuse, in its own window"; a phone offers the full application
8. **AC-225** **Given** made-up records, **When** Audit History opens, **Then** its first sentence answers "Who did what, when?", and its screens are Timeline, Record, Integrity
9. **AC-226** **Given** a record that was altered afterwards, **When** integrity is opened, **Then** the exact place of the break is shown, and an export carries its proof
10. **AC-227** **Given** a person with the right to act, **When** they look for acts in Audit History, **Then** they find only this: "An export"; a phone offers reading only
11. **AC-228** **Given** made-up records, **When** Administration opens, **Then** its first sentence answers "Who may do what?", and its screens are People, Roles, Regions, Activations
12. **AC-229** **Given** a person who would get two rights that must stay apart, **When** a role change is proposed, **Then** the conflict is named and the change is only a proposal
13. **AC-230** **Given** a person with the right to act, **When** they look for acts in Administration, **Then** they find only this: "A role change proposal"; a phone offers reading only
14. **AC-231** **Given** made-up records, **When** Settings opens, **Then** its first sentence answers "How should it behave for me?", and its screens are Display, Notices, Devices, Voice, Privacy
15. **AC-232** **Given** a person who turns notices off, **When** the setting is saved, **Then** urgent stops still arrive, and the screen says so before saving
16. **AC-233** **Given** a person with the right to act, **When** they look for acts in Settings, **Then** they find only this: "Preference changes"; a phone offers the full application

---

### User Story 17 - Prove this feature against the blueprint's own lists (Priority: P2)

Failures are survived, forms and records keep their rules, and worked examples come out the same.

**Why this priority**: a list that is never tried is only paper.

**Independent Test**: each entry of the lists once, with made-up data.

**Acceptance Scenarios**:

1. **AC-234** **Given** the interfaces `IF-79`, `IF-90`, `IF-91`, **When** a right, a wrong, an old and a repeated message arrive, **Then** each is handled as its row of Appendix B says: the right one is taken where the row allows it, and a closed interface has no address and answers nothing
2. **AC-235** **Given** the record kinds `DE-96`, `DE-97`, `DE-98`, **When** one is written, changed, read without a right and reaches its end, **Then** its key, its changeability, its label and its keeping time are those of Appendix C, and no second store claims to be its source
3. **AC-236** **Given** the figures of `WE-44`, `WE-45`, **When** the finished parts work through them, **Then** each amount, order of steps and refusal equals the blueprint to the last digit shown, and a difference is reported as a fault in the program or in the example

### Edge Cases

- A selection that another window may not show: that window says so and keeps its own object.
- Two devices change one workspace: both versions are kept and the person chooses.
- Ten windows with live data on an old computer: hidden windows stop first.
- A right is taken away while a view is open: its content is removed at the next check, at most a minute later.

## Requirements *(mandatory)*

### Functional Requirements

Shell

- **FR-001**: Layout, objects and context MUST survive a restart, and a failing application MUST NOT take the shell down. (AC-001, AC-003)
- **FR-002**: Linked windows MUST follow one typed selection. (AC-002)
- **FR-003**: The brake MUST be at one place on every screen. (AC-004)
- **FR-004**: Rights MUST be decided by the server for each person and view. (AC-005)

Finding

- **FR-005**: Search MUST rank objects first, and commands MUST NOT perform protected actions. (AC-006, AC-007)
- **FR-006**: All objects MUST have one page, address, preview and menu. (AC-008)

Applications

- **FR-007**: Every existing page MUST have one recorded end, and old addresses MUST keep working. (AC-009, AC-010)
- **FR-008**: Every view MUST define all eight states. (AC-011)
- **FR-009**: A figure MUST NOT be shown without currency, time, source and environment. (`CTL-87`; AC-012)

Assistant

- **FR-010**: Each number in an answer MUST link to a record or calculation, and missing knowledge MUST be said. (AC-013, AC-014)
- **FR-011**: Content MUST never act as an instruction, and the assistant MUST NOT approve or loosen. (`CTL-100`; AC-015, AC-016)

Pictures

- **FR-012**: Pictures MUST come from the same records as tables, lead to evidence, state their freshness and have an equal in words. (AC-017 to AC-019)
- **FR-013**: A control that submits, changes or cancels an order MUST NOT exist. (AC-021)
- **FR-014**: The environment MUST be named in every window, and posture MUST read `PAPER TRADING`. (AC-020)
- **FR-015**: Each role MUST have exactly the rights of §61.12. (AC-022)
- **FR-016**: Several screens and three themes MUST work as §61.2 says. (AC-023)
- **FR-017**: The parts of the blueprint listed in this story MUST exist and behave as its conditions say. (§61.2, 61.3, 61.4, 61.5, 61.8, 61.11; AC-024 to AC-046)
- **FR-018**: Each application of the suite Home MUST answer its question first and offer only the acts listed for it. (§61.4; AC-047 to AC-053)
- **FR-019**: Each application of the suite Money MUST answer its question first and offer only the acts listed for it. (§61.4; AC-054 to AC-081)
- **FR-020**: Each application of the suite Invest MUST answer its question first and offer only the acts listed for it. (§61.4; AC-082 to AC-097)
- **FR-021**: Each application of the suite Trade MUST answer its question first and offer only the acts listed for it. (§61.4; AC-098 to AC-122)
- **FR-022**: Each application of the suite Discover MUST answer its question first and offer only the acts listed for it. (§61.4; AC-123 to AC-138)
- **FR-023**: Each application of the suite Companies MUST answer its question first and offer only the acts listed for it. (§61.4; AC-139 to AC-157)
- **FR-024**: Each application of the suite Intelligence MUST answer its question first and offer only the acts listed for it. (§61.4; AC-158 to AC-191)
- **FR-025**: Each application of the suite Knowledge MUST answer its question first and offer only the acts listed for it. (§61.4; AC-192 to AC-201)
- **FR-026**: Each application of the suite Technology MUST answer its question first and offer only the acts listed for it. (§61.4; AC-202 to AC-217)
- **FR-027**: Each application of the suite Control MUST answer its question first and offer only the acts listed for it. (§61.4; AC-218 to AC-233)
- **FR-028**: The failures, forms, records and examples listed in this story MUST be tried one by one, and each difference reported. (Chapters 46, 47 and 63; Appendices B and C; AC-234 to AC-236)

### Key Entities

- **Workspace**: name, windows, link groups, context, version, owner.
- **Application**: identifier, suite, views, rights, objects it can open.
- **Object address**: kind, identifier, view, period, scenario.
- **Figure**: amount, unit, time, source, environment.
- **Page end**: old address, decision, new address, reason.

## Success Criteria *(mandatory)*

### Measurable Outcomes

Targets come from the blueprint's design values. None has been measured.

- **SC-001**: A person who has never seen the system answers the fifteen questions of §61.1 in five minutes without help.
- **SC-002**: No figure is shown without its four companions.
- **SC-003**: Every old page has an end, and every old address leads somewhere.
- **SC-004**: Four linked windows follow a selection within 300 ms on the named test computer.

## Assumptions

- The existing web console, its components and tokens are kept and rebuilt into the shell step by step.
- Applications whose data does not exist yet show the state *empty* with the reason.
- One web application with separate builds for each suite is enough at first.

## Dependencies

| Needs | From |
|---|---|
| Home, notices, ask, summary | `ALG-COMMAND` |
| Sessions, rights, approvals, brake | `ALG-AUTH` |
| Records for each suite | `ALG-LEDGER`, `ALG-MEMORY`, `ALG-INVEST`, `ALG-REGION`, `ALG-TOURNEY`, `ALG-QUANTUM`, `ALG-PLANS`, `ALG-MARKETS`, `ALG-LEARN` |
| Consumed by | `ALG-MOBILE` |

## Open owner decisions

- **OD-DIRECTION**: whether the applications for trading, markets and quantum work are wanted as the blueprint now says. Affects FR-007.
