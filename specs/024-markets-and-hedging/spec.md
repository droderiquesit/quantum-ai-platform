# Feature Specification: Markets, Hedging and Goods

**Feature Key**: `ALG-MARKETS` (product outcome `PO-24`)

**Feature Branch**: none; the package lives in `specs/024-markets-and-hedging`

**Created**: 2027-01-01

**Status**: Draft

**Input**: "Every kind of market has a place, a rule and a way to be refused." Governing source: `docs/blueprint-v4.md`, chapter 60, components `EC-23` and `EC-24`, with `EC-20` to `EC-22`.

## Purpose, actors and scope

Markets differ in what can go wrong: a contract can be worded badly, a hedge can cost more than the loss, a box can sit unsold. This feature gives each kind of market its own honest arithmetic, protects the whole enterprise with an independent hedge function, and creates nothing that it would not be allowed to sell.

| Actor | May | May not |
|---|---|---|
| Owner | Set personal limits; allow an activity | Be pushed to raise a limit |
| Hedge engine | Propose protection, with its cost | Bypass a limit; take a view for profit |
| Commerce engine | Find and value goods, draft listings | Buy, list or pay without a warrant |
| Independent risk check | Refuse | Be overruled by a hedge |

**In scope**: market records by class, event contracts, personal wagering limits, hedging of everything the enterprise owes and owns, goods for resale, and designs of new products and contracts, all studied or simulated.

**Out of scope**: real orders (`ALG-EXECUTE`), plans with several legs (`ALG-PLANS`), quotes (`ALG-REFLEX`), companies (`ALG-ACQUIRE`, `ALG-VENTURE`), and real purchases of goods until money may leave.

**Terms**: A *complete set* is all outcomes of one event, which pays one in total. *Basis risk* is the part of a loss that a hedge does not follow. *Landed cost* is everything spent until goods are sold.

## Clarifications

### Session 2027-01-01

Answers come from the governing source, not from the owner.

- Q: Are sports contracts planned? → A: They are in the design, closed by default, and depend on law. The owner said on 2027-01-01 that they are wanted (§60.1, §60.4, `DEC-72`). FR-002.
- Q: May the system bet on DraftKings or FanDuel by itself? → A: No. FanDuel's terms forbid automated means, and a site whose terms were not read counts as by hand only. The system writes a bet card and a person places it (§60.4). FR-006, FR-015.
- Q: Does the hedge engine belong to trading? → A: No. It is separate from strategies and from risk control (§60.5). FR-007.
- Q: Is buying goods the same as a business? → A: No. A lot is a position with weight; a shop is a venture (§60.6, §60.7). FR-010.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Give every market a record (Priority: P1)

A market is usable only when its fees, hours, settlement, rules and legal answer are known.

**Why this priority**: a market without its rules looks easier than it is.

**Independent Test**: register one market of each class with one fact missing.

**Acceptance Scenarios**:

1. **AC-001** **Given** a market without fees, hours, settlement or a source for its result, **When** it is registered, **Then** it can be studied and not used, and the missing fact is named
2. **AC-002** **Given** a class of market that the law or the owner has not allowed, **When** a proposal uses it, **Then** it is refused with the reason
3. **AC-003** **Given** the map of all classes, **When** it is read, **Then** each class shows its state: studied, simulated, or closed and by whom
4. **AC-019** **Given** each class of §60.2 that can be held, services excluded, among them real estate, private lending, venture shares and digital assets with staking, **When** one synthetic life cycle runs, **Then** it is entered, valued, stressed, settled, taxed and closed through the same interfaces, and a missing custody route or tax treatment refuses it

---

### User Story 2 - Read the rules of an event first (Priority: P1)

Rules are read before prices, size allows for a total loss, and personal limits only tighten.

**Why this priority**: most surprises in event markets are in the text.

**Independent Test**: settle 50 past contracts from their text.

**Acceptance Scenarios**:

1. **AC-004** **Given** a contract with unclear resolution text, **When** it is valued, **Then** it is refused, whatever its price
2. **AC-005** **Given** several contracts on one event, **When** size is computed, **Then** they count as one position that can lose everything
3. **AC-006** **Given** a complete set that costs less than one, **When** it is offered as free profit, **Then** fees, locked money, cancellation and tie rules are counted first
4. **AC-007** **Given** a personal limit for money or time, **When** software or a message asks for more, **Then** it is refused; only the person can raise it, after a waiting time
5. **AC-008** **Given** a losing day, **When** the next size is computed, **Then** it is not larger because of the loss
6. **AC-009** **Given** an operator that forbids automated use, **When** it is registered, **Then** the system stops at analysis
7. **AC-021** **Given** a site that is by hand only, **When** a good bet is found, **Then** a card shows event, side, site, worst price, amount, reason and end time, no program signs in to the site, and after the end or at a worse price it says *no bet*
8. **AC-022** **Given** a method, **When** it asks for real use, **Then** it is refused before 500 paper bets that were recorded before the result and beat the closing price
9. **AC-023** **Given** the worked bet of §60.4, **When** it is priced, **Then** break-even, profit for each bet, tax and what remains equal the blueprint
10. **AC-024** **Given** secret information, another person's account or a hidden location, **When** a bet would use it, **Then** it is refused
11. **AC-025** **Given** a state or country and an operator, **When** the map of places is read, **Then** it is open, paper only or closed with date and source; an answer for one place never opens another, and a missing answer means paper only

---

### User Story 3 - Protect the whole enterprise (Priority: P1)

Exposures of companies, debts, costs and positions are added up, and the cheapest good protection is proposed.

**Why this priority**: separate books hide one shared risk.

**Independent Test**: plant one currency risk in three places.

**Acceptance Scenarios**:

1. **AC-010** **Given** the same risk in three places, **When** exposures are added, **Then** it is shown once, with its parts
2. **AC-011** **Given** an unwanted risk, **When** protection is proposed, **Then** reducing, netting, instruments, insurance, contracts and doing nothing are compared, in normal and stressed times
3. **AC-012** **Given** a hedge that explains less than the agreed share of what it should cover, **When** the review runs, **Then** it is reported and looked at again
4. **AC-013** **Given** a hedge that would break a limit or add risk, **When** it is proposed, **Then** it is refused like any other order

---

### User Story 4 - Buy and sell goods without fooling yourself (Priority: P2)

Goods are worth what most of them will bring, after every cost, in the time they take.

**Why this priority**: the best price is not the usual price.

**Independent Test**: value 200 units with returns and slow sales.

**Acceptance Scenarios**:

1. **AC-014** **Given** a product that looks cheap, **When** it is valued, **Then** landed cost, returns, damage, fees, tax handling and days to sell are included, with a spread of outcomes
2. **AC-015** **Given** a product with unclear right to resell, a recall or doubtful origin, **When** it is found, **Then** it is refused
3. **AC-016** **Given** a first purchase, **When** it is proposed, **Then** it is a small test lot, with the day on which unsold stock is written down
4. **AC-020** **Given** the same item in a shop, an auction and a resale place, **When** prices are compared, **Then** variant, condition and signs of a fake are compared first, and an unsure match is not a gain

---

### User Story 5 - Create only what may be offered (Priority: P3)

New products and markets are designed and simulated, and a legal answer comes before any offer.

**Why this priority**: a new contract can be a regulated act.

**Independent Test**: design one contract and ask what it needs.

**Acceptance Scenarios**:

1. **AC-017** **Given** a design for a new contract, index or market, **When** it is finished, **Then** it has rules for the result, a simulation with hostile traders, and the licences it would need
2. **AC-018** **Given** a design without a legal answer, **When** somebody wants to offer it, **Then** it is refused

---

### User Story 6 - Keep the working rules of earlier designs (Priority: P2)

Small rules that older designs had worked out are built here and tested one by one.

**Why this priority**: each prevents a loss that somebody already thought of.

**Independent Test**: one made-up case for each rule.

**Acceptance Scenarios**:

1. **AC-026** **Given** the rules `RR-M23`, `RR-M24`, `RR-M25`, `RR-M26`, `RR-M27`, `RR-M37`, `RR-M38`, `RR-M40`, `RR-M49`, `RR-M52`, `RR-M53`, `RR-M61` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
2. **AC-027** **Given** the rules `RR-R10`, `RR-R13`, `RR-R14`, `RR-R15`, `RR-R16`, `RR-R23`, `RR-R24`, `RR-R25`, `RR-R26`, `RR-R27`, `RR-R28` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
3. **AC-028** **Given** the rules `RR-R30`, `RR-R39`, `RR-R40`, `RR-R45`, `RR-R46`, `RR-R52`, `RR-R53`, `RR-R54`, `RR-R58`, `RR-R59` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
4. **AC-029** **Given** a number in one of these rules, **When** it changes, **Then** the change has a date and its evidence, a looser one waits for the owner, and of two differing rules the stricter one holds

---

### User Story 7 - Close what a full reading found missing (Priority: P2)

Parts of the blueprint that no story above covers.

**Why this priority**: the blueprint asks for it and no task built it.

**Independent Test**: the made-up case named in each condition.

**Acceptance Scenarios**:

1. **AC-030** **Given** a share, an option, an event contract, a pallet of goods and a private company, **When** they are entered, **Then** the eleven questions of section 60.1 are answered for each, or the gap is named
2. **AC-031** **Given** these positions, **When** they are compared, **Then** each shows after-tax cash flows over time, steps to cash, stress losses, capital used and hours of attention
3. **AC-032** **Given** a thing nobody trades, **When** it is valued, **Then** the method, range and date are shown, and without a method it supports no size
4. **AC-033** **Given** recorded prices of several sites, **When** one is slow, **Then** it is compared with the average of all after each site's margin is taken off
5. **AC-034** **Given** weather, injury or line-up news, **When** it arrives, **Then** the price change in the minutes after it is measured, and news known only to insiders is refused
6. **AC-035** **Given** one question on two markets, **When** a gap is found, **Then** it counts only if both rule texts are equal and both sides are still open
7. **AC-036** **Given** a bonus, **When** it is valued, **Then** only what remains after its conditions counts
8. **AC-037** **Given** a model that knows a small league better, **When** its forecasts are judged, **Then** they are compared with the closing price
9. **AC-038** **Given** a standing budget for rare losses, **When** it costs money in a quiet month, **Then** the month alone is no reason to end it, and its review covers years
10. **AC-039** **Given** the exposures, **When** they are sorted, **Then** risks nobody pays us for are protected first, and paid ones are kept inside a limit
11. **AC-040** **Given** the euro example of section 60.5, **When** it is computed, **Then** the extra cost is $132,000 and 75% cover leaves $33,000 open
12. **AC-041** **Given** a fast pre-approved envelope, **When** an instrument is not named in it, **Then** the hedge is an ordinary proposal

---

### User Story 8 - Bring its brains to life (Priority: P2)

Each brain answers from its own inputs, keeps its own memory, is judged from outside and fails as written.

**Why this priority**: a brain that is only a name on a list cannot be trusted or stopped.

**Independent Test**: made-up inputs, a planted case and a switched-off brain.

**Acceptance Scenarios**:

1. **AC-042** **Given** the contract of `BN-05` and made-up inputs of each kind ("Prices, volumes, positioning"), **When** it is asked, **Then** it gives its outputs ("Regime, fair-value ranges, anomalies"), each with sources, version and time, and each number with a range or chance, and a missing input is named
2. **AC-043** **Given** a calm price series that jumps to a storm on one day, **When** the series is read up to each day, **Then** the change of regime is named with its delay, and no day uses a later price
3. **AC-044** **Given** the Market brain is switched off, **When** its answer is needed, **Then** its written fallback holds and is shown: "Base rates and last regime, marked old"
4. **AC-045** **Given** results that became known later, **When** a brain of this story is judged, **Then** its measure is computed outside the brain, and its weight follows with the reason
5. **AC-046** **Given** the contract of `BN-19` and made-up inputs of each kind ("Net exposures, hedge instruments, costs"), **When** it is asked, **Then** it gives its outputs ("Hedge proposals, hedge ratios, unhedgeable list"), each with sources, version and time, and each number with a range or chance, and a missing input is named
6. **AC-047** **Given** an exposure whose cheapest protection costs more than the loss it avoids, **When** ways to protect are compared, **Then** doing nothing is proposed with both figures, and what cannot be protected is listed
7. **AC-048** **Given** the Hedging brain is switched off, **When** its answer is needed, **Then** its written fallback holds and is shown: "Exposure is reduced instead of hedged"
8. **AC-049** **Given** the contract of `BN-20` and made-up inputs of each kind ("Event contracts, polls, models, rules text"), **When** it is asked, **Then** it gives its outputs ("Probabilities, resolution risks"), each with sources, version and time, and each number with a range or chance, and a missing input is named
9. **AC-050** **Given** a question whose rules settle it differently from its headline, **When** it is priced, **Then** the rules decide, the risk of a disputed result is stated, and the market price is shown beside the forecast
10. **AC-051** **Given** the Prediction brain is switched off, **When** its answer is needed, **Then** its written fallback holds and is shown: "Market price is used; no position"
11. **AC-052** **Given** the contract of `BN-43` and made-up inputs of each kind ("Schedules, injuries, odds, rule books"), **When** it is asked, **Then** it gives its outputs ("Probabilities, limits by person and place"), each with sources, version and time, and each number with a range or chance, and a missing input is named
12. **AC-053** **Given** a match postponed after the prices were taken, and a place where betting is closed, **When** both are looked at, **Then** the rule book decides what the postponed one is worth, and the closed place gets analysis on paper only
13. **AC-054** **Given** the Event and Sports Markets brain is switched off, **When** its answer is needed, **Then** its written fallback holds and is shown: "Nothing is placed"
14. **AC-055** **Given** the contract of `BN-44` and made-up inputs of each kind ("Chain data, exchange data, code audits"), **When** it is asked, **Then** it gives its outputs ("Token risk, flows, custody status"), each with sources, version and time, and each number with a range or chance, and a missing input is named
15. **AC-056** **Given** a token whose owner can create more at will, and an exchange that stops payouts, **When** both are looked at, **Then** the token is refused with the clause in its code, and everything at the exchange is shown as not available
16. **AC-057** **Given** the Digital Asset brain is switched off, **When** its answer is needed, **Then** its written fallback holds and is shown: "Assets on the chain are frozen at last value"
17. **AC-058** **Given** the contract of `BN-45` and made-up inputs of each kind ("Listings, fees, freight, returns"), **When** it is asked, **Then** it gives its outputs ("Buy lists, landed margin, restock plans"), each with sources, version and time, and each number with a range or chance, and a missing input is named
18. **AC-059** **Given** an item that looks cheap until freight, returns and duty are counted, **When** it is offered, **Then** the margin after all costs over the likely days is negative, and it is not put on the buying list
19. **AC-060** **Given** the Physical Commerce brain is switched off, **When** its answer is needed, **Then** its written fallback holds and is shown: "No new purchases; stock is sold"

---

### User Story 9 - Trade digital assets on paper from data to custody (Priority: P2)

From prices and chain data to a practice trade, a transfer and safe keeping, all with made-up coins.

**Why this priority**: digital coins fail in their own ways: a chain stops, an exchange closes, a transfer cannot be undone.

**Independent Test**: a made-up exchange and a made-up chain that fail on command.

**Acceptance Scenarios**:

1. **AC-061** **Given** the same coin priced in dollars, in two dollar coins and in euros, **When** it is stored, **Then** the four prices stay four, and a dollar coin never counts as a dollar without its own rate
2. **AC-062** **Given** a made-up exchange that goes silent for a minute on a Sunday, **When** prices are read, **Then** the gap is marked, the book is rebuilt from a fresh copy, and no holiday is assumed
3. **AC-063** **Given** a made-up chain that takes back its last three blocks, **When** a payment was in one of them, **Then** the payment becomes unknown again, and everything that used it is told
4. **AC-064** **Given** two readers of the same chain that disagree, **When** a balance is asked for, **Then** the answer is not given, and the disagreement is reported
5. **AC-065** **Given** a token whose maker can create, freeze or swap it, or one that ten wallets own, **When** its sheet is written, **Then** each of these powers is named with its evidence, and a token without a full sheet cannot be proposed
6. **AC-066** **Given** a dollar coin that falls further below a dollar than the owner allows, 97 cents in the made-up case, **When** the next check runs, **Then** it is marked as broken, its real price is used everywhere, and no new money goes into it
7. **AC-067** **Given** a token in its first sale, a plan that borrows money on coins, or a place that the law or the venue closes to the owner, **When** it is proposed, on paper too, **Then** it is refused and the rule is named
8. **AC-068** **Given** smallest sizes, price steps, fees and request limits written by hand from each exchange's own published rules, with the day they were read, **When** a paper order is placed, **Then** it follows the rules of that exchange, and an order that the real one would refuse is refused here
9. **AC-069** **Given** any real address, login or order of an exchange, **When** the practice venue runs, **Then** none is known to it, and every result says PAPER TRADING
10. **AC-070** **Given** a made-up transfer to an address registered less than 24 hours ago, on a wrong network, or without the note the receiver needs, **When** it is asked for, **Then** it is refused, and a strategy can never ask for one
11. **AC-071** **Given** a first transfer to a new place, **When** it is approved by a person, **Then** on the made-up chain a small test amount goes first, the rest waits until it has arrived, and a lost answer is looked up and never sent again
12. **AC-072** **Given** the finished program, **When** someone looks for a way to a real network, address or key, **Then** there is none: it can only be built for the made-up chain, and real use stays closed
13. **AC-073** **Given** coins at two exchanges, at a keeper and in cold storage, **When** they are shown, **Then** each place has its share, its cap from `RR-R11` (60% of the wealth above insured amounts at one keeper other than the home account, 25% that may be stranded if a venue fails), the loss if it fails and the time until the coins are usable
14. **AC-074** **Given** an exchange that stops payouts, **When** the next check runs, **Then** everything there counts as not available, and no cap is stretched to make up for it
15. **AC-075** **Given** following a trend, the gap between spot and future, and a reward for locking coins, **When** each is tested on paper, **Then** fees, funding, waiting time, penalties and the fall of the coin itself are taken off, and holding the coin is the comparison
16. **AC-076** **Given** any reward for locking or lending coins, **When** it is shown, **Then** who pays it and what may be lost stand beside it, and without both it is refused
17. **AC-077** **Given** one coin swapped for another, a fee paid in a coin and a reward received, **When** they are booked, **Then** the swap is a sale and a purchase, the fee has its own lot, and the reward has the value of its day
18. **AC-078** **Given** coins moved between two of our own places, **When** it is booked, **Then** no sale is created, the lots and their dates move along, and only the fee is a cost
19. **AC-079** **Given** a dollar coin that breaks, an exchange that closes, a chain that stops and a stolen bridge within one made-up day, **When** the day runs, **Then** paper trading in them stops, the largest loss stays under the cap of each place, and the owner gets one clear message
20. **AC-080** **Given** the day after, **When** the books are closed, **Then** what is lost, what is locked and what is only late are three separate sums, and the lessons are written down
21. **AC-081** **Given** a swap in a made-up pool that is large for its size, with a watcher who trades in front of it, **When** its result is computed, **Then** the price moved by ourselves, the watcher's gain and the chain fee are taken off
22. **AC-082** **Given** a bridge between two chains, or an open-ended right for a program to move our coins, **When** a plan uses it, **Then** the plan is refused, and the missing proof is named

---

### User Story 10 - Take every class of market through its whole life (Priority: P2)

Each class of §60.2 is entered, valued, stressed, settled, taxed and closed once.

**Why this priority**: a class that was never closed on paper is not ready.

**Independent Test**: one made-up instrument of each class from entry to tax.

**Acceptance Scenarios**:

1. **AC-083** **Given** one made-up instrument of the class public equities, **When** it is entered, valued, stressed, settled, taxed and closed, **Then** each step leaves a record, and the result after costs and tax equals a second calculation
2. **AC-084** **Given** a share that is split and then taken off the market, **When** its life is run on paper, **Then** the split changes the number and not the value, and the removal leaves a final value and no open position
3. **AC-085** **Given** no dated answer on the law for a person, place and class, **When** real use is asked for, **Then** it is refused, and study on paper goes on
4. **AC-086** **Given** one made-up instrument of the class ETFs and funds, **When** it is entered, valued, stressed, settled, taxed and closed, **Then** each step leaves a record, and the result after costs and tax equals a second calculation
5. **AC-087** **Given** a fund that trades 2% above what it holds, **When** its life is run on paper, **Then** the premium is shown as a cost, and its holdings are added to those we already have
6. **AC-088** **Given** one made-up instrument of the class bonds, **When** it is entered, valued, stressed, settled, taxed and closed, **Then** each step leaves a record, and the result after costs and tax equals a second calculation
7. **AC-089** **Given** a bond that pays half-yearly and is sold between two payments, **When** its life is run on paper, **Then** the interest earned so far is counted once, and the price falls when rates rise by the amount its terms give
8. **AC-090** **Given** one made-up instrument of the class options, **When** it is entered, valued, stressed, settled, taxed and closed, **Then** each step leaves a record, and the result after costs and tax equals a second calculation
9. **AC-091** **Given** an option that is worth nothing on one path and ten times as much on another, **When** its life is run on paper, **Then** the loss stays inside the amount set at the start, and being exercised on a holiday is handled
10. **AC-092** **Given** one made-up instrument of the class futures, **When** it is entered, valued, stressed, settled, taxed and closed, **Then** each step leaves a record, and the result after costs and tax equals a second calculation
11. **AC-093** **Given** a contract that is settled in cash each day and must be rolled, **When** its life is run on paper, **Then** a bad day calls for money from the stated place, the position is closed or rolled before delivery, and no goods arrive
12. **AC-094** **Given** one made-up instrument of the class foreign exchange, **When** it is entered, valued, stressed, settled, taxed and closed, **Then** each step leaves a record, and the result after costs and tax equals a second calculation
13. **AC-095** **Given** a currency that its state holds and then lets go, **When** its life is run on paper, **Then** the sudden move is in the stress test, and a conversion is booked with its rate, time and fee
14. **AC-096** **Given** one made-up instrument of the class commodities, **When** it is entered, valued, stressed, settled, taxed and closed, **Then** each step leaves a record, and the result after costs and tax equals a second calculation
15. **AC-097** **Given** a contract whose later months cost more than the near one, **When** its life is run on paper, **Then** the cost of holding is counted, and a delivery duty is never left open
16. **AC-098** **Given** one made-up instrument of the class digital assets, **When** it is entered, valued, stressed, settled, taxed and closed, **Then** each step leaves a record, and the result after costs and tax equals a second calculation
17. **AC-099** **Given** one coin bought, moved to cold storage, moved back and sold, **When** its life is run on paper, **Then** each step has its fee, its waiting time and its tax lot, and nothing counts as available before it has arrived
18. **AC-100** **Given** one made-up instrument of the class prediction markets, **When** it is entered, valued, stressed, settled, taxed and closed, **Then** each step leaves a record, and the result after costs and tax equals a second calculation
19. **AC-101** **Given** a complete set of answers that costs 98 cents and one question that is declared void, **When** its life is run on paper, **Then** the void case is in the value, and the money is shown as locked until the answer is final
20. **AC-102** **Given** one made-up instrument of the class sports and regulated gambling, **When** it is entered, valued, stressed, settled, taxed and closed, **Then** each step leaves a record, and the result after costs and tax equals a second calculation
21. **AC-103** **Given** ten paper bets, one of them void and one limited by the site, **When** its life is run on paper, **Then** the result is compared with the last price before the start, and tax is counted on wins as the law of the place says
22. **AC-104** **Given** one made-up instrument of the class private companies, **When** it is entered, valued, stressed, settled, taxed and closed, **Then** each step leaves a record, and the result after costs and tax equals a second calculation
23. **AC-105** **Given** a small company bought with a loan and a seller's note, **When** its life is run on paper, **Then** cash to the owner comes after debt, tax and repairs, and a sale ends every guarantee that the contract ends
24. **AC-106** **Given** one made-up instrument of the class venture capital, **When** it is entered, valued, stressed, settled, taxed and closed, **Then** each step leaves a record, and the result after costs and tax equals a second calculation
25. **AC-107** **Given** ten small stakes, of which seven end at zero, **When** its life is run on paper, **Then** the total loss is the normal case in the plan, later rounds make our share smaller, and money for them is kept apart
26. **AC-108** **Given** one made-up instrument of the class funds and alternatives, **When** it is entered, valued, stressed, settled, taxed and closed, **Then** each step leaves a record, and the result after costs and tax equals a second calculation
27. **AC-109** **Given** a fund that asks for money in its worst year and pays back late, **When** its life is run on paper, **Then** the call is met from money reserved for it, and the value is marked as the manager's own estimate
28. **AC-110** **Given** one made-up instrument of the class real estate, **When** it is entered, valued, stressed, settled, taxed and closed, **Then** each step leaves a record, and the result after costs and tax equals a second calculation
29. **AC-111** **Given** a house with a roof to repair and four empty months, **When** its life is run on paper, **Then** rent, repairs, tax, empty months and sale costs give the yearly cash, and the value has a range
30. **AC-112** **Given** one made-up instrument of the class commercial lending, **When** it is entered, valued, stressed, settled, taxed and closed, **Then** each step leaves a record, and the result after costs and tax equals a second calculation
31. **AC-113** **Given** a borrower who pays late and then stops, **When** its life is run on paper, **Then** the value falls before the first missed payment when the warning signs say so, and the security is valued at a forced sale
32. **AC-114** **Given** a paid task to find money for another company, **When** its life is run on paper, **Then** it is refused as a licensed activity and ends in a question for counsel, and our own research stays possible
33. **AC-115** **Given** one made-up instrument of the class market making, **When** it is entered, valued, stressed, settled, taxed and closed, **Then** each step leaves a record, and the result after costs and tax equals a second calculation
34. **AC-116** **Given** informed made-up traders against our quotes, **When** its life is run on paper, **Then** quotes widen and leave before the loss budget is used, and rebates are never the reason to stay
35. **AC-117** **Given** one made-up instrument of the class fast and statistical trading, **When** it is entered, valued, stressed, settled, taxed and closed, **Then** each step leaves a record, and the result after costs and tax equals a second calculation
36. **AC-118** **Given** an edge that shrinks by half each quarter, **When** its life is run on paper, **Then** its end is forecast, its size falls with it, and the slowest data path is the one that is assumed

---

### User Story 11 - Prove this feature against the blueprint's own lists (Priority: P2)

Failures are survived, forms and records keep their rules, and worked examples come out the same.

**Why this priority**: a list that is never tried is only paper.

**Independent Test**: each entry of the lists once, with made-up data.

**Acceptance Scenarios**:

1. **AC-119** **Given** the interfaces `IF-86`, `IF-87`, **When** a right, a wrong, an old and a repeated message arrive, **Then** each is handled as its row of Appendix B says: the right one is taken where the row allows it, and a closed interface has no address and answers nothing
2. **AC-120** **Given** the record kinds `DE-92`, `DE-93`, **When** one is written, changed, read without a right and reaches its end, **Then** its key, its changeability, its label and its keeping time are those of Appendix C, and no second store claims to be its source

### Edge Cases

- An event is cancelled: the rules for cancellation were part of the value.
- A currency hedge ends before the payment: the gap is shown.
- Goods are damaged on the way: insurance and loss are counted in the realized result.
- Two hedges for one risk: the second is refused unless the first is replaced.

## Requirements *(mandatory)*

### Functional Requirements

Markets

- **FR-001**: Every market MUST have a complete record before use, and its state MUST be visible. (AC-001, AC-003)
- **FR-002**: Classes that are not allowed MUST be refused. (`CTL-95`; AC-002)

Events

- **FR-003**: Unclear resolution text MUST refuse a contract. (AC-004)
- **FR-004**: Contracts on one event MUST count as one position with total loss possible. (AC-005, AC-006)
- **FR-005**: Personal limits MUST be tightened by anyone and raised only by the person, and losses MUST never raise a size. (`CTL-96`; AC-007, AC-008)
- **FR-006**: Operators' rules on automation MUST be followed. (AC-009)
- **FR-015**: Bets on sites that are by hand only MUST end as a card for a person. (§60.4; AC-021, AC-024)
- **FR-017**: Every state, country and operator MUST have its own legal state on one map. (`DEC-72`; AC-025)
- **FR-016**: A betting method MUST be proven against closing prices, and every price MUST include tax. (§60.4; AC-022, AC-023)

Hedging

- **FR-007**: Exposures of the whole enterprise MUST be added before a hedge is proposed. (AC-010)
- **FR-008**: Each hedge MUST show its cost, stress result, basis risk and alternatives. (AC-011, AC-012)
- **FR-009**: Hedges MUST pass the same checks as other orders. (AC-013)

Goods

- **FR-010**: Goods MUST be valued at landed cost with a spread of outcomes and days. (AC-014, AC-016)
- **FR-011**: Goods without a clean right to resell MUST be refused. (AC-015)

Creation

- **FR-012**: New products and markets MUST have result rules, a hostile simulation and a legal answer before any offer. (AC-017, AC-018)
- **FR-013**: Every class MUST complete one synthetic life cycle before it counts as simulated. (AC-019)
- **FR-014**: Goods MUST be matched by variant, condition and authenticity before prices are compared. (§64.9; AC-020)
- **FR-018**: The working rules of chapter 66 assigned to this feature MUST each be enforced and named in the answer. (§66; AC-026, AC-027, AC-028, AC-029)
- **FR-019**: The parts of the blueprint listed in this story MUST exist and behave as its conditions say. (§60.1, 60.4, 60.5; AC-030 to AC-041)
- **FR-020**: Each brain of this story MUST have a contract, a memory of its own, an outside measure and a written way to fail. (§53.3, §57.2; AC-042 to AC-060)
- **FR-021**: Digital assets MUST be read, judged, traded on paper, moved in rehearsal and booked with their own rules. (§60.9, §58.9; AC-061 to AC-082)
- **FR-022**: Each class of §60.2 MUST pass one whole made-up life before it can be proposed. (§60.2, §60.8; AC-083 to AC-118)
- **FR-023**: The failures, forms, records and examples listed in this story MUST be tried one by one, and each difference reported. (Chapters 46, 47 and 63; Appendices B and C; AC-119, AC-120)

### Key Entities

- **Market record**: class, venue, fees, hours, settlement, result source, legal state, state.
- **Exposure**: risk, amount, place, horizon.
- **Hedge**: exposure, method, cost, stress results, effectiveness, ends.
- **Commerce lot**: product, units, landed cost, outcomes, days, write-down date, right to resell.
- **Personal limit**: kind, amount, set by, waiting time.

## Success Criteria *(mandatory)*

### Measurable Outcomes

Targets come from the blueprint's design values. None has been measured.

- **SC-001**: No contract with planted unclear text gets a value.
- **SC-002**: One planted risk in three places appears once.
- **SC-003**: The value of a test lot can be recomputed by hand.
- **SC-004**: No path raises a personal limit without the person.

## Assumptions

- The existing event-market, hedge, commerce and market-creation code is kept and extended.
- Sports events are closed by default and studied only.
- All results here are studies or simulations.

## Dependencies

| Needs | From |
|---|---|
| Books and exposures of companies | `ALG-LEDGER`, `ALG-OPERATE` |
| Plans, quotes, permits | `ALG-PLANS`, `ALG-REFLEX`, `ALG-EXECUTE` |
| Limits and legal answers | `ALG-AUTH`, `ALG-EXECUTE` |
| Consumed by | `ALG-SHELL`, `ALG-LEARN` |

## Open owner decisions

- **OD-ACTIVITIES**: which classes of market to open first, and in which states and countries event and sports markets may open first. The owner wants them worldwide; until the law of a place is answered, that place is studied with paper bets. Affects FR-002.
- **OD-PARAMS**: the yearly budget for protection against rare events. Until set, hedges are compared and not proposed. Affects FR-008.
