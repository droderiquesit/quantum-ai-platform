# Feature Specification: Capital Manager and Global Treasury

**Feature Key**: `ALG-TREASURY` (product outcome `PO-29`)

**Feature Branch**: none; the package lives in `specs/029-global-treasury`

**Created**: 2027-01-02

**Status**: Draft

**Input**: "One strategy for money and assets around the world: every currency, region and kind of asset, any new exchange, tracking, timing, finance platforms and loans. Money flows through wallets, centralized and decentralized exchanges and multi-asset banks, many times a day. One service knows each strategy, decides to the second how much goes where and which place gives, learns, grows by the owner's risk setting, and keeps cost and tax low." Governing source: `docs/blueprint-v4.md`, chapters 67 to 73, component `EC-27`, and §27.13.

## Purpose, actors and scope

The wallet already knows how much there is and how much each place should hold. This feature answers what comes next: which road is the cheapest that still arrives in time, whether the trip is needed at all, whether a loan is the better road, how any new bank, exchange or currency joins without new programs, and where every dollar is at this moment. Working money lives in our own wallets and flows many times a day, by itself, inside a mandate the owner signs once. Banks stay at the edge. This feature plans, checks and follows, and proves everything on simulated wallets and venues. It opens nothing and can reach no real place.

| Actor | May | May not |
|---|---|---|
| Treasury desk | Keep sheets, compare roads and loans, number and follow movements, warn | Move money, change a currency, open an account, ask for or sign a loan, raise a limit |
| Owner | Sign ranges and limits; confirm each change of currency; sign loans; open accounts | - |
| Counsel and tax adviser | Say what is allowed and how it is taxed | Approve a payment |
| Judge of the books | Compare both statements of each movement | Correct the books to make them fit |

**In scope**: road, currency, region and lender sheets; the ten steps for a new place; ways to avoid a trip; comparison of roads; signs that money should move; one number for each movement; loan offers and the distance to a lender's call; risk limits of the chapter; one page; the network of wallets, exchanges and multi-asset banks; the flow mandate; the engine that plans flows all day; the second guard in the wallet; pools, coins and chains; the Capital Manager that judges each call for money, its size, its giver, its cost and its tax, and learns.

**Out of scope**: the wallet, its ranges and the loan register (`ALG-LEDGER`), choosing what money is used for (`ALG-ALLOC`), hedges (`ALG-MARKETS`), money inside deals with many legs (`ALG-PLANS`), loans for buying a company (`ALG-ACQUIRE`), permission (`ALG-AUTH`), and the service that sends with a warrant (`ALG-EFFECT`), which uses the money plug of this feature.

**Terms**: A *place* is an account or address where money or assets can be. A *road* is one way between two places. A *sheet* is a dated record of facts about a road, a currency or a lender. A *movement* is one trip, from need to matched statements. A *call* is a lender's demand for more security.

## Clarifications

### Session 2027-01-02

Answers come from the governing source, not from the owner.

- Q: May the desk change currencies by itself? → A: No. A person confirms each change (§27.10). FR-007.
- Q: May money go from one exchange straight to another? → A: Only between registered places of the same owner, inside a signed flow mandate (§68.4). Coins change the chain only through their own issuer (§68.6). Shares between brokers are a person's act (§67.4). FR-005, FR-006.
- Q: May the desk take a loan? → A: It finds, compares and prepares. A person signs (§27.10, §67.8). `OD-BORROW` asks only about draws on a signed line. FR-022.
- Q: Which providers are chosen? → A: A first choice and a spare for each job (§72.2). No account is open; the owner opens each one. FR-011, FR-074.
- Q: May it serve other people's money? → A: No. That is a licensed business (§67.10). FR-025.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Know every road (Priority: P1)

Roads, currencies and regions are described by dated facts that age.

**Why this priority**: a price list does not show the true cost or the last safe hour.

**Independent Test**: build sheets for three roads, four currencies and two holidays from made-up facts.

**Acceptance Scenarios**:

1. **AC-001** **Given** a road with fees, rate difference, latest hours, closed days and terms, **When** its sheet is written, **Then** every fact has a source and a date, and a missing fact is shown as missing
2. **AC-002** **Given** a price older than 30 days or terms older than 90, **When** the road is asked for, **Then** it is not offered until it is read again
3. **AC-003** **Given** facts about a currency, **When** its group is set, **Then** it is open, with care, controlled, closed or a coin, and the deciding fact is named
4. **AC-004** **Given** a fact that becomes worse, **When** the sheet changes, **Then** the currency moves down at once; moving up waits for a person
5. **AC-005** **Given** ten finished trips whose real cost differs from the sheet, **When** the sheet is updated, **Then** the real figures are used, and the difference is shown
6. **AC-006** **Given** two places in different time zones, each with a holiday, **When** the last safe hour is asked, **Then** both calendars and the margin for delay are counted

---

### User Story 2 - Choose the best road, or none (Priority: P1)

The desk first tries to avoid a trip, then compares whole costs.

**Why this priority**: the cheapest trip is the one not made.

**Independent Test**: replay `WE-50` and plant one cheaper road for each reason to refuse it.

**Acceptance Scenarios**:

1. **AC-007** **Given** two entities that owe each other 8,000 and 5,000 under a filed agreement, **When** the trip is examined, **Then** one payment of 3,000 is proposed and both debts are booked in full
2. **AC-008** **Given** enough of the currency already there, or arriving in time, **When** the trip is examined, **Then** no transfer is proposed
3. **AC-009** **Given** several roads, **When** they are compared, **Then** for the length expected at the start, fee, rate difference, lost interest, tax, the way back and the cost of being late are in one figure
4. **AC-010** **Given** the cheapest road arrives too late, is forbidden by terms, passes through an account that is not ours, or breaks a limit, **When** the roads are ranked, **Then** it is thrown out, and the reason is shown
5. **AC-011** **Given** the need of `WE-50`, **When** the roads are compared, **Then** the figures match to the cent: $1,080.00, $298.00, $83.00 and $27.50, and day 16 is the turning point
6. **AC-012** **Given** the same need for sixty days, **When** the roads are compared, **Then** changing dollars wins, $83.00 against $330.00
7. **AC-013** **Given** an asset that is wanted somewhere else, **When** its ways are compared, **Then** hedging, borrowing against it, moving it and selling it are shown from cheap to dear, with tax
8. **AC-014** **Given** a change of currency at a bank, broker or money service as the best road, **When** the proposal is written, **Then** it waits for a person, with the rate and the time until which it holds
9. **AC-015** **Given** a place that matters with only one road, or two from one provider, **When** the map is checked, **Then** it is shown as a weakness

---

### User Story 3 - Add any place the same way (Priority: P1)

Ten steps lead from a name to a signed range.

**Why this priority**: the hundredth exchange must not cost as much as the first.

**Independent Test**: add a third made-up place of each type with sheets only.

**Acceptance Scenarios**:

1. **AC-016** **Given** a new place, **When** the steps run in order, **Then** a step without its result stops the rest, and the missing result is named
2. **AC-017** **Given** a place with a way in and no way out, **When** its roads are checked, **Then** it is refused
3. **AC-018** **Given** no written answer that the activity is allowed there, **When** the place is offered, **Then** it is refused
4. **AC-019** **Given** a third place of a known type that may be used, **When** it is added, **Then** no program changes, only sheets
5. **AC-020** **Given** the practice step in our own simulator, **When** arrivals, delays, returns, wrong amounts and a lost answer are played, **Then** each is recorded correctly before an account is opened
6. **AC-021** **Given** a registered place, **When** the first trip is proposed, **Then** it is one small sum there and back, and the range waits until both statements match
7. **AC-022** **Given** candidates for one job, such as home bank, travel account or broker, **When** they are compared, **Then** each has one job, its reasons, its limits and its exit, and nothing is chosen by the software
8. **AC-023** **Given** a payment connector or treasury suite, **When** it is offered, **Then** it is shown beside the hours it saves, and our own books stay the record

---

### User Story 4 - Know when to move (Priority: P1)

Eight signs, three looks a day, and a test for each trip.

**Why this priority**: money in the wrong place on the right day is useless.

**Independent Test**: run one made-up week in three regions.

**Acceptance Scenarios**:

1. **AC-024** **Given** each of the eight signs planted once, **When** the look runs, **Then** each leads to its own proposal, and a movement without a sign or a person's order is refused
2. **AC-025** **Given** the close of Asia, Europe and America, **When** the desk looks, **Then** each look covers five business days with the holidays of both ends
3. **AC-026** **Given** an uncertain need, **When** the trip is weighed, **Then** it is proposed only when chance times harm is larger than its whole cost
4. **AC-027** **Given** a better use found elsewhere, **When** the trip is weighed, **Then** the low end of its gain must be at least twice the cost of both trips
5. **AC-028** **Given** a bank, venue, coin or country that weakens, **When** the sign is seen, **Then** new money is closed, and the owner is asked about the rest
6. **AC-029** **Given** a morning, **When** the page opens, **Then** one sentence for each region says what will be short, what is idle and what is proposed, or that nothing is worth moving

---

### User Story 5 - Follow every dollar (Priority: P1)

One number and one state from need to matched statements.

**Why this priority**: money that is lost between two systems looks like profit or theft.

**Independent Test**: send 10,000 made-up movements through every order of events.

**Acceptance Scenarios**:

1. **AC-030** **Given** a movement, **When** it passes through its states, **Then** it keeps one number, is free only when the receiving side's own statement shows it, and is closed only when both statements match
2. **AC-031** **Given** a lost answer, **When** the state is *unknown*, **Then** it is never sent again until the other side's statement is read
3. **AC-032** **Given** arrivals, delays, returns, repeats and losses in any order, **When** the total is counted, **Then** it never changes except by booked fees, rates and losses
4. **AC-033** **Given** the same money, **When** it is shown by place, currency, entity, purpose and time to cash, **Then** all five totals are equal, or the place stops
5. **AC-034** **Given** a finished movement, **When** it is opened two years later, **Then** reason, compared roads, expected and real cost and time, official rate and approval are there
6. **AC-035** **Given** a movement past its time, **When** the clock runs, **Then** it is late, and a person is told
7. **AC-054** **Given** a month of finished trips, **When** the month ends, **Then** the share that arrived in time and the cost against the official rate are shown beside the targets of §67.5
8. **AC-036** **Given** foreign accounts that together pass $8,000 on one day, **When** the day ends, **Then** a warning is given before $10,000, and the highest balance of each account is kept for the adviser

---

### User Story 6 - Borrow with open eyes (Priority: P2)

A loan is one more road, compared by its whole cost and its dangers.

**Why this priority**: a cheap loan can cost the company.

**Independent Test**: offer six made-up loans, four of them with a hidden trap.

**Acceptance Scenarios**:

1. **AC-037** **Given** offers with different interest, fees, unused money and leaving costs, **When** they are compared, **Then** one yearly figure for each is shown, and guarantees and call rights stand beside it
2. **AC-038** **Given** a loan without two separate sources of repayment, **When** it is offered, **Then** it is refused
3. **AC-039** **Given** a use whose low end does not pay the whole cost after tax with 3 points to spare, **When** the loan is offered, **Then** it is refused, unless it is a bridge cheaper than every other road or agreed safety left unused
4. **AC-040** **Given** security that falls 35% while the rate rises 3 points, **When** the loan is stressed, **Then** it is refused if anything fails
5. **AC-041** **Given** a loan for bets, for winning back a loss, for a distribution or to pay a loan that could not be paid, **When** it is offered, **Then** it is refused
6. **AC-055** **Given** a signed loan, **When** a day ends, **Then** what may still be drawn is shown, and the owner is reminded 30 days before its rate or a condition changes
7. **AC-042** **Given** a loan that passes, **When** its papers are prepared, **Then** a person applies and signs, and the signed loan goes to the loan register
8. **AC-043** **Given** security that may still fall by 50%, 35% or 20%, **When** the distance is measured, **Then** the three steps follow: nothing more borrowed, repayment prepared, alarm
9. **AC-044** **Given** a bad week, **When** ready money is counted, **Then** the order of the ladder is kept, prices are those of a bad day, and lines that can be cancelled count as zero
10. **AC-045** **Given** `OD-BORROW` is not answered, **When** a draw on a signed line is proposed, **Then** it waits for a person

---

### User Story 7 - Survive any one failure (Priority: P1)

Each danger has a limit and an act.

**Why this priority**: the dangers of money are well known and still sink companies.

**Independent Test**: plant each of the thirteen dangers once.

**Acceptance Scenarios**:

1. **AC-046** **Given** each of the thirteen dangers of §67.10, **When** it is planted, **Then** its act follows, and the reason names the danger
2. **AC-047** **Given** a starting limit, **When** the system proposes a change, **Then** it may lower it at once, and raising waits for the owner
3. **AC-048** **Given** a request to hold or move money for somebody else, **When** it arrives, **Then** it is refused and goes to counsel
4. **AC-049** **Given** money that outgrows its setup, **When** the size is checked, **Then** the next setup is proposed only after 90 days without an unexplained difference

---

### User Story 8 - See it and trust it (Priority: P2)

One map, one list and one proof.

**Why this priority**: the owner decides from one page, on a phone.

**Independent Test**: run the made-up year and open the page.

**Acceptance Scenarios**:

1. **AC-050** **Given** needs, movements, roads, loans and limits, **When** the page opens, **Then** the map, the list for approval, what is on the way, and the distance to each lender's call are shown in plain words, marked as paper
2. **AC-051** **Given** a made-up year with 12 currencies, 30 places and the holidays of six countries, **When** it is played, **Then** every need known in time is met in time
3. **AC-052** **Given** any part of this feature, **When** it runs, **Then** nothing can reach a real bank, exchange or lender
4. **AC-053** **Given** the exchange of proposals and its three record kinds, **When** valid, wrong, old and repeated ones arrive, **Then** the contract of the blueprint is kept

---

### User Story 9 - Let working money flow (Priority: P1)

Money moves back and forth all day, by itself, when it pays.

**Why this priority**: banks sleep at night and money that waits earns nothing.

**Independent Test**: plan the day of `WE-51` on simulated wallets, exchanges and a multi-asset bank; the full year also needs story 10.

**Acceptance Scenarios**:

1. **AC-056** **Given** a flow mandate with sums, places, coins, chains, limits and an end, **When** it is signed in the test, **Then** moves inside it need no further approval, and each still has its own permission
2. **AC-057** **Given** a move outside one term of the mandate, or after its end, **When** it is planned, **Then** it is refused, and software can narrow the mandate and never widen it
3. **AC-058** **Given** a hub, two exchanges, a trading wallet, a broker, a prediction market and a multi-asset bank, **When** money is needed somewhere, **Then** keeping it still is tried first, then a chain, and a bank last
4. **AC-059** **Given** tax, wages and bills that only a bank can pay, **When** they come near, **Then** the edge is supplied from the hub in time
5. **AC-060** **Given** a balance, price, plan or bill that changes, **When** the engine looks, **Then** all places are planned together, opposite moves cancel, and the needs of 15 minutes, 4 hours, 24 hours and the weekend are counted
6. **AC-061** **Given** a move that is not worth twice its cost there and back, or returns within 30 minutes without paying for both trips, **When** it is planned, **Then** it does not happen, and the reason is shown
7. **AC-062** **Given** a daily budget for costs that is used up, **When** the engine looks, **Then** only protection and dated duties still move
8. **AC-063** **Given** the seven transfers and one swap of `WE-51`, **When** they are replayed, **Then** every balance, the cost of $43.20 and the total of $199,956.80 match to the cent
9. **AC-064** **Given** an evening, **When** the day is closed, **Then** one line compares what the flow cost with what it brought, against money left still

---

### User Story 10 - Guard the flow (Priority: P1)

One program decides, another signs, and neither trusts the other.

**Why this priority**: a wallet that moves by itself is the first thing a thief looks for.

**Independent Test**: switch off each guard once and see the next one hold.

**Acceptance Scenarios**:

1. **AC-065** **Given** a transfer over each term that §68.5 gives to the wallet, while the first guard is switched off, **When** the simulated wallet is asked to sign, **Then** it refuses, and a simulated exchange refuses a payout to an address outside its own list
2. **AC-066** **Given** a single computer, person or provider, **When** it tries to sign alone, **Then** it cannot
3. **AC-067** **Given** a pool on a chain, **When** a trade is planned, **Then** only a listed pool is used, the trade is rehearsed, it has a lowest price, and the right it gives covers this amount once
4. **AC-068** **Given** a payment on a chain, **When** it is seen by one reader, or its block is taken back, **Then** it is not counted as arrived
5. **AC-069** **Given** a dollar coin under $0.995 for five minutes, or under $0.98, **When** the price is read, **Then** the first limits it and changes inside the mandate; the second waits for the owner
6. **AC-070** **Given** each event of §68.7, alone and together with one other, **When** it is planted, **Then** its act follows, no loss passes its cap, and work goes on elsewhere
7. **AC-071** **Given** a halt, **When** it is called, **Then** no new transfer is signed after one minute, and what is on its way is followed to its end
8. **AC-072** **Given** a swap, a fee paid in coins and a move between own wallets, **When** the books are read, **Then** the first two have a tax record and a lot, the third has neither gain nor loss
9. **AC-073** **Given** a simulated year with 20 places, 4 coins, 3 chains and up to 200 transfers a day, **When** it is played, **Then** every term of the mandate holds in every minute, and the total never changes without a booked reason
10. **AC-076** **Given** a venue that weakens, a mandate that ended within 7 days or a used-up budget, **When** free money lies outside the hub, **Then** it still goes home to the same registered address, and to nowhere else
11. **AC-077** **Given** a recovery key or a program that wants to change the wallet's rules, **When** it is used, **Then** only addresses registered before are reachable after 24 hours, and rules change only by two confirmations of a person
12. **AC-078** **Given** a mandate that ends in ten days, **When** the day begins, **Then** the owner sees cost and gain and is asked to sign again, and silence ends it
13. **AC-074** **Given** the four stages from simulation to the signed mandate, **When** the time of a stage has passed, **Then** the next stage is proposed only without an unexplained difference, and only the owner opens it
14. **AC-075** **Given** the flow page on a phone, **When** it is opened, **Then** it shows where money is, what moves now, today's cost and gain, what is left of each limit, and one button that stops everything

---

### User Story 11 - Decide how much and from where (Priority: P1)

Strategies ask and say why. One service decides the size and the giver, by the second.

**Why this priority**: money lies idle in Vienna while a chance in Asia passes.

**Independent Test**: replay `WE-52` with made-up calls.

**Acceptance Scenarios**:

1. **AC-079** **Given** a call for money, **When** it has no proven strategy, no loss estimate or no end, **Then** it is refused with the reason
2. **AC-080** **Given** a call, its own numbers and an independent estimate, **When** its size is set, **Then** the worse of the two counts, impossible numbers are refused, and it is the smallest of evidence, loss, room, place, togetherness and money, and the cap that won is named
3. **AC-081** **Given** several places with free money, **When** a giver is chosen, **Then** in replays no place falls below its floor on more than 1 day in 100, and in 1,000 cases with up to 6 places and 4 calls the choice equals the best of all
4. **AC-082** **Given** two calls for the same dollar, in any order, **When** they are judged, **Then** only one gets it, and the reservation ends by itself
5. **AC-083** **Given** an event or a call, **When** it arrives, **Then** 99 of 100 get an answer within one second, and balances, risk and money on the way are checked every second
6. **AC-084** **Given** an idea that is good at several places, or one that is over, **When** it is carried out, **Then** its size is divided by result after cost, and the money comes back to its next best use
7. **AC-085** **Given** the two calls of `WE-52`, **When** they are replayed, **Then** sizes of $25,000 and $12,500, transfers of $18,000 and $9,500, and a total of $199,989.30 match to the cent
8. **AC-086** **Given** a stopped service, an old balance or everyone calling at once, **When** it happens, **Then** no dollar is sent twice, old places rest, and protection goes first

---

### User Story 12 - Grow by the owner's risk setting (Priority: P1)

The owner picks Careful, Balanced or Bold. Size follows money that has really arrived.

**Why this priority**: a size that was right at $10,000 can ruin at $1 million.

**Independent Test**: change the setting and play a good and a bad month.

**Acceptance Scenarios**:

1. **AC-087** **Given** no choice by the owner, **When** real money is asked for, **Then** the answer is zero, and paper uses Careful
2. **AC-088** **Given** a chosen setting, **When** ideas lose together, a day goes badly or money falls from its highest point, **Then** each limit of the setting stops or halves new ideas, and a stricter limit of chapter 35 wins
3. **AC-089** **Given** software that wants a bolder setting, **When** it asks, **Then** it is refused; only the owner goes up, after 24 hours, and software may go down at once
4. **AC-090** **Given** profit that has arrived, **When** its tax and earmarks are set aside, **Then** working money grows by at most 10% a month and never above the sum the owner signed, and shrinks at once after a loss
5. **AC-091** **Given** a new step in size, **When** it is reached, **Then** the owner sees the setting in dollars and is asked whether it still fits, and growth stops until the answer

---

### User Story 13 - Keep cost and tax low (Priority: P1)

It compares what remains, and only in lawful ways.

**Why this priority**: a gain that goes to fees and tax is no gain.

**Independent Test**: compare made-up owners in two countries.

**Acceptance Scenarios**:

1. **AC-092** **Given** two ways to the same goal, **When** they are compared, **Then** fees, price moved, currency, borrowing and tax are all counted, and the one that leaves more wins
2. **AC-093** **Given** a made-up US owner and a swap, **When** it is done at a US or a UK exchange, **Then** the US tax is the same, and the page says why
3. **AC-094** **Given** assets near one year, several lots, or real losses, **When** a sale is planned, **Then** waiting, lots and losses are shown with saving and risk, and safety is never delayed for tax
4. **AC-095** **Given** a tax rule without an adviser's answer, or an old one, **When** it is needed, **Then** the cautious rate counts and the sheet is marked
5. **AC-096** **Given** a way that hides, reports a false place or masks a connection, **When** it is proposed, **Then** it is refused

---

### User Story 14 - Learn and explain (Priority: P2)

It compares what it expected with what came, and can show why every dollar is where it is.

**Why this priority**: a manager that never looks back repeats its mistakes.

**Independent Test**: replay a made-up year with one dishonest strategy.

**Acceptance Scenarios**:

1. **AC-097** **Given** a finished move, **When** the day is closed, **Then** size, arrival, cost, tax, gain and the result of staying are compared with what was expected
2. **AC-098** **Given** a strategy that flatters itself, **When** it calls again, **Then** its estimates are lowered at once, and it never gets more than an honest copy of itself
3. **AC-099** **Given** a new version, **When** it has been better on 30 later days on paper and passed independent tests, **Then** it may be proposed; it can go back in one step
4. **AC-100** **Given** the learning part, **When** it tries to change a limit, the setting, the mandate, a guard or its own score, **Then** it is refused and reported
5. **AC-101** **Given** twelve simulated months, **When** it is compared with the best of equal shares, no moves and fixed ranges, **Then** it stays in use only if it leaves more in at least 8, with no larger fall from the highest point
6. **AC-102** **Given** any dollar, **When** the owner taps it, **Then** where, why, since when, what it earns and risks, who asked and where it goes next are shown, and it agrees with the books to the cent

---

### User Story 15 - Catch short chances (Priority: P1)

Money already waits where chances come quickly. It is refilled afterwards.

**Why this priority**: a game ends in two minutes and money travels for ten.

**Independent Test**: replay `WE-53` in both endings.

**Acceptance Scenarios**:

1. **AC-103** **Given** a chance that ends before money could arrive, **When** it is judged, **Then** only the ready purse pays, or the chance is let go; a purse never holds more than three times what one idea may lose, and all purses used in the same second stay inside the day's budget
2. **AC-104** **Given** a purse that was used, **When** the chance is over, **Then** it is refilled from the place that misses the money least, and both carry one chain number
3. **AC-105** **Given** a chain of chances, **When** it is planned, **Then** each link is worth it alone, money that has not arrived counts as zero, and the worst case of all links fits one loss budget, also when a strategy calls them separate
4. **AC-106** **Given** a link that fails, **When** the next one is due, **Then** it does not start, and each open piece has its own way out
5. **AC-107** **Given** a venue that wants a person, or one the owner may not use, **When** a bet is ready, **Then** without the five keys and counsel's answer it stays paper; otherwise a finished card waits for the owner's tap, or nothing happens
6. **AC-108** **Given** a collectible with a firm funded offer, with many real sales, or with only a story, **When** its size is set, **Then** the six caps, at most 0.25%, or zero count, and sales between the same hands are ignored
7. **AC-109** **Given** the evening of `WE-53`, **When** it is replayed with a won and a lost game, **Then** the banked share is provisional until everything is paid and matched, and then $276.72 and $0.00, and every figure matches to the cent

---

### User Story 16 - Bank a share for good (Priority: P1)

The owner's share to keep leaves the game and never comes back by software.

**Why this priority**: what was won once should not be lost later.

**Independent Test**: say "bank 20%" and play a good and a bad month.

**Acceptance Scenarios**:

1. **AC-110** **Given** a share the owner has set, **When** profit has arrived and tax is set aside, **Then** the share goes to the vault before anything is invested again, counted over the month
2. **AC-111** **Given** money in the vault, **When** a strategy, a loan, a loss or any program reaches for it, **Then** nothing moves, and it never counts as free money; only the owner takes it out, in two steps 24 hours apart
3. **AC-112** **Given** a change of the share, **When** the owner makes it, **Then** more starts at once and less after 24 hours

---

### User Story 17 - Treat every asset and market the same way (Priority: P1)

Shares, bonds, currencies, options, futures, coins, collectibles, bets, metals, loans, property and companies stand in one list.

**Why this priority**: a service that knows only coins misses most of the world.

**Independent Test**: add a made-up thirteenth kind without touching the service.

**Acceptance Scenarios**:

1. **AC-113** **Given** twelve kinds of assets, **When** each asks for money, **Then** all are measured in dollars that can be lost, per day, after cost and tax, and the sizes of the table in §69.15 come out
2. **AC-114** **Given** a new kind or place, **When** its profile and sheet are complete, **Then** it takes part without a change to the service; while they are not, everything counts as lost and unsellable
3. **AC-115** **Given** a chance with legs in two kinds or two countries, **When** it is planned, **Then** it is one chain, the opening hours of both places count, and both laws count

---

### User Story 18 - Run it as one service that never sleeps (Priority: P1)

Nine parts, one live picture, one decision maker, a second copy ready.

**Why this priority**: a manager that sleeps or doubles itself loses money.

**Independent Test**: kill the active copy at each step of a move.

**Acceptance Scenarios**:

1. **AC-116** **Given** the books and the live picture, **When** the picture is thrown away and built again, **Then** both agree to the cent
2. **AC-117** **Given** many calls and places, **When** they are solved together, **Then** the answer comes within its deadline, is at least as good as serving each call by itself, and the best checked answer or the simple rule serves if time runs out
3. **AC-118** **Given** an active copy that dies at any step, or two copies that both believe they lead, **When** moves are on the way, **Then** no dollar is doubled or lost, the older number is refused, and a second region moves nothing before it has compared all balances
4. **AC-119** **Given** 1,000 calls an hour, first from simulated regions and later from each running one, **When** each step is timed, **Then** 99 of 100 end within one second and each step is shown with its time
5. **AC-120** **Given** the eight patterns of §70.5, **When** each is played with two different kinds of assets, **Then** the same program serves them, and no name from the sheets and profiles is found in it
6. **AC-121** **Given** a finished day, **When** it is replayed at night, **Then** the gap to the best possible plan is shown by cause, refused chances included, and luck is kept apart from skill
7. **AC-122** **Given** the eight measures of §70.7, **When** a month ends, **Then** they stand on one page beside the cost of the service, and the simple rules take over if it costs more than it brings

---

### User Story 19 - Move money through one plug and any provider (Priority: P1)

We build the decision, the permission and the books, and connect to others for holding, sending and trading.

**Why this priority**: a provider that cannot be replaced owns us.

**Independent Test**: drive all eight ways through invented providers and break each one.

**Acceptance Scenarios**:

1. **AC-123** **Given** each of the eight ways of §71.2, **When** it is driven through an invented provider, **Then** the movement ends as arrived and matched, returned, or unknown, under one number
2. **AC-124** **Given** a provider that answers late, twice, falsely or not at all, **When** money is on the way, **Then** nothing is sent twice, a repeat needs a fresh warrant with the same number, the reservation is freed exactly once, and the books are right to the cent
3. **AC-125** **Given** money that nobody expected, less or more than was sent, or an arrival that the chain takes back, **When** it is seen, **Then** only the expected and final sum is usable, and the rest is set aside until the sheet or a person explains it
4. **AC-126** **Given** one provider is exchanged for another, **When** the tests run again, **Then** only its plug and its sheet changed
5. **AC-127** **Given** a key that could pay out and also add an address, or a paying key where the provider's own limits are unproven, **When** a connection is registered, **Then** it is refused
6. **AC-128** **Given** a job with one provider only, or a real provider without the owner's opening, **When** money would depend on it, **Then** the page warns, and no route to the real provider exists

---

### User Story 20 - Use named banks and services (Priority: P2)

Each job has a first choice and a spare, and betting money is the owner's own.

**Why this priority**: a plan without names cannot be priced, and a wrong name can break the law.

**Independent Test**: fill the sheets of the named services and try to open one with a question left.

**Acceptance Scenarios**:

1. **AC-129** **Given** the named services of §72.2, **When** their sheets are filled, **Then** each has a source, a date, a price, its open questions and its spare; an unknown price counts as an open question, and the number of jobs equals the table
2. **AC-130** **Given** a service with an open question, a sheet older than one day at the opening, or older than 90 days on the list, **When** its opening is asked for, **Then** it is refused and the question is shown
3. **AC-131** **Given** company money and a betting site whose terms allow one individual only, **When** a movement there is proposed, directly or through a payout that no person signed, **Then** it is refused, and the owner's own purse has its own books

---

### User Story 21 - Work with every exchange in the world (Priority: P2)

One book, four levels, eight families, and a maker that stops before real money.

**Why this priority**: chances lie between places nobody compares.

**Independent Test**: list every official place, then add the third exchange of a family with a sheet only.

**Acceptance Scenarios**:

1. **AC-132** **Given** the official list of trading places, **When** the book is built, **Then** every place in force has one line with country, kind and one of four levels; main places and parts each equal the list, and places without an official code are counted apart
2. **AC-133** **Given** two exchanges of a family work, **When** a third is added, **Then** a sheet is enough and no program changes
3. **AC-134** **Given** a service that only reads bets, **When** its abilities are listed, **Then** it has no function to place an order
4. **AC-135** **Given** an agent wrote a connector, **When** the same agent tries to pass it, **Then** it is refused, and the maker has no function that can produce level 4, which is made only from the owner's signature
5. **AC-136** **Given** two coins with one name, or two bets that treat overtime differently, **When** they are compared, **Then** they are not joined, and a doubtful pair is never traded as one
6. **AC-137** **Given** more places want to be watched than the budget allows, **When** speeds are given, **Then** hot and warm stay inside their numbers and the least useful place cools down
7. **AC-138** **Given** a borrowed library, **When** it runs, **Then** it can read public prices only and no key

### Edge Cases

- Fees of a chain are paid in its own coin and that coin runs out: the move waits, and the store is filled first.
- A venue changes its payout address rules in the middle of a day: it is closed to new money until its sheet is read again.
- The official rate is missing: no change of currency is proposed.
- Two needs want the same last money: duties first, then open positions, then the best use.
- A provider freezes the account during a trip: the money counts as not free, and the second road is used for what is left.
- A currency is renamed or loses zeros: the old code is closed with a date, and both totals match.
- A lender cancels an unused line: the ladder is counted again the same minute.
- A trip arrives in two parts: each part is matched, and the movement ends with the last.
- The desk is down: bills and loan payments go on from the duty calendar.

## Requirements *(mandatory)*

### Functional Requirements

Roads

- **FR-001**: Sheets MUST hold dated facts with sources, MUST show what is missing, and MUST NOT offer a road when they are too old. (§67.5, §67.14; AC-001, AC-002)
- **FR-002**: Each currency MUST have a group decided by facts, MUST move down at once and up only by a person. (§67.3; AC-003, AC-004)
- **FR-003**: Real costs and times MUST correct the sheet, and both ends' calendars MUST be counted. (§67.5, §67.3; AC-005, AC-006)

Choice

- **FR-004**: Ways to avoid a trip MUST be tried first. (§67.5; AC-007, AC-008)
- **FR-005**: Roads MUST be compared by whole cost, and a road that is late, forbidden, not ours or over a limit MUST be thrown out with its reason. (`CTL-106`, `DEC-76`; AC-009 to AC-012)
- **FR-006**: Ways to have an asset elsewhere MUST be compared with their tax. (§67.4; AC-013)
- **FR-007**: Each change of currency at a bank, broker or money service MUST wait for a person. (§27.10; AC-014)
- **FR-008**: A place that matters MUST have two roads from two providers, or be shown as weak. (§67.5; AC-015)

New places

- **FR-009**: A place MUST pass ten steps in order, with a way out, a legal answer and a small trip there and back. (`DEC-77`, §67.6; AC-016 to AC-018, AC-020, AC-021)
- **FR-010**: A further place of a known type MUST need sheets only. (`DEC-77`; AC-019)
- **FR-011**: Platforms MUST be compared by job, limits and exit, and the software MUST NOT choose one or replace our own books. (§67.2; AC-022, AC-023)

Timing

- **FR-012**: Each movement MUST come from one of eight signs or a person's order, and MUST pass the test of its worth. (§67.7; AC-024, AC-026, AC-027)
- **FR-013**: The desk MUST look at the close of three regions, five business days ahead. (§67.3; AC-025)
- **FR-014**: A weakening place MUST be closed to new money at once. (§67.7; AC-028)
- **FR-015**: Each region MUST have one plain sentence each morning. (§67.7; AC-029)

Following

- **FR-016**: Each movement MUST keep one number and one state, and money MUST be free only after confirmed arrival, and real cost and time MUST be shown against the targets. (§67.9, §67.5; AC-030, AC-034, AC-035, AC-054)
- **FR-017**: An unclear transfer MUST NOT be sent again. (`CTL-105`; AC-031)
- **FR-018**: The total and the five views MUST agree after any order of events. (`INV-03`; AC-032, AC-033)
- **FR-019**: Foreign accounts MUST be added up each day, with a warning before the reporting line. (§67.9; AC-036)

Borrowing

- **FR-020**: Offers MUST be compared by whole yearly cost, with guarantees and call rights shown apart. (`DEC-78`; AC-037)
- **FR-021**: A loan MUST be refused when one of four questions has no good answer, or when its purpose is forbidden. (`CTL-107`; AC-038 to AC-041)
- **FR-022**: The desk MUST NOT apply, sign or draw; the signed loan MUST go to the register. (§67.8; AC-042, AC-045)
- **FR-023**: The distance to a call and the ladder of ready money MUST be measured each day at bad-day prices, and the next change of a loan MUST be announced. (§67.8; AC-043, AC-044, AC-055)

Safety

- **FR-024**: Each of the thirteen dangers MUST have a limit and an act, and only the owner MUST be able to raise a limit. (§67.10; AC-046, AC-047)
- **FR-025**: Money of others MUST be refused. (§67.10; AC-048)
- **FR-026**: The setup MUST grow only after a clean period. (§67.11; AC-049)

View and proof

- **FR-027**: One page MUST show needs, movements, loans and limits in plain words. (§67.7, §67.9; AC-050)
- **FR-028**: A whole made-up year MUST be played without a late need that was known in time, and without any route to a real provider. (§67.14, `INV-17`; AC-051, AC-052)
- **FR-029**: Proposals and records MUST keep the contract of the blueprint. (`IF-95`, `DE-106`, `DE-107`, `DE-108`; AC-053)

Flow

- **FR-030**: Working money MUST move without a further approval inside a signed flow mandate, and MUST NOT move outside it. Software MUST NOT widen it, and silence MUST end it. (`DEC-79`, §68.4; AC-056, AC-057, AC-074, AC-078)
- **FR-031**: Moves that only bring money home MUST keep the right of way. (§68.4; AC-076)
- **FR-032**: Keeping money still MUST be tried before a chain, and a chain before a bank, and the edge MUST be supplied in time. (`DEC-80`, §68.1, §68.2; AC-058, AC-059)
- **FR-033**: All places MUST be planned together at every event, for four time windows. (§68.3; AC-060)
- **FR-034**: A flow MUST be worth twice its cost there and back, inside a daily budget, counting fees, moved prices and the difference to an independent price, and each day MUST show whether it paid. (`CTL-109`, §68.3; AC-061, AC-062, AC-064)
- **FR-035**: The worked day MUST be reproduced to the cent. (`WE-51`, §68.9; AC-063)

Guard

- **FR-036**: A second, independent guard MUST check each transfer before signing, nobody MUST be able to sign alone, and no program MUST be able to change the rules. (`CTL-108`, §68.5; AC-065, AC-066, AC-077)
- **FR-037**: Pools and chains MUST be used only by the rules of the chapter. (§68.5, §68.6; AC-067, AC-068)
- **FR-038**: Each planted event MUST be answered by its act, and a halt MUST stop new transfers within one minute. (§68.7; AC-069 to AC-071)
- **FR-039**: Each swap and each fee paid in coins MUST leave a tax record. (§68.8; AC-072)
- **FR-040**: A simulated year MUST hold every term in every minute. (§68.11; AC-073)
- **FR-041**: One page MUST show the flow, its limits and the stop. (§68.3; AC-075)

Judgment

- **FR-042**: Strategies MUST only ask; one service MUST set size and giver. (`DEC-81`, §69.1, §69.2; AC-079)
- **FR-043**: No idea MUST get more than its smallest cap, and no dollar MUST be promised twice. (`CTL-110`, §69.4, §69.5; AC-080 to AC-082)
- **FR-044**: Calls MUST be answered within one second, and everything MUST be checked every second. (§69.3; AC-083)
- **FR-045**: Money MUST be spread by result after cost and brought back when the idea is over. (§69.6; AC-084)
- **FR-046**: The worked calls MUST be reproduced to the cent. (`WE-52`, §69.11; AC-085)
- **FR-047**: A stopped service, old data or many calls MUST NOT send money twice. (§69.16; AC-086)

Risk setting

- **FR-048**: Only the owner MUST be able to raise the risk setting, and every limit of it MUST be able to stop an idea. (`DEC-82`, §69.7; AC-087 to AC-089)
- **FR-049**: Size MUST grow only from money that has arrived. (§69.7; AC-090, AC-091)

Cost and tax

- **FR-050**: Ways MUST be compared by what remains after cost and tax, for the real owner. (§69.8; AC-092, AC-093)
- **FR-051**: Lawful savings MUST be shown with their risk, and the unknown MUST count at the cautious rate. (§69.8; AC-094, AC-095)
- **FR-052**: Hiding or false reports MUST be refused. (§69.8; AC-096)

Learning

- **FR-053**: Each move MUST be compared with what was expected, and hopeful callers MUST be corrected. (§69.9; AC-097, AC-098)
- **FR-054**: A new version MUST prove itself on paper first, and learning MUST NOT touch limits. (`CTL-111`, §69.9; AC-099, AC-100)
- **FR-055**: The service MUST beat simple rules or step aside. (§69.18; AC-101)
- **FR-056**: Each dollar MUST be explained on one page that agrees with the books. (§69.10; AC-102)

Short chances

- **FR-057**: Chances shorter than the trip MUST be paid from a ready purse or let go. (`DEC-83`, §69.12; AC-103, AC-104)
- **FR-058**: Each link of a chain MUST stand alone, and the whole chain MUST share one loss budget. (§69.12; AC-105, AC-106)
- **FR-059**: Venue rules and the law of the owner's place MUST be kept at any speed. (§69.12; AC-107)
- **FR-060**: Collectibles MUST be sized by real buyers, never by stories. (§69.12; AC-108)
- **FR-061**: The worked evening MUST be reproduced to the cent. (`WE-53`, §69.14; AC-109)

Banked share

- **FR-062**: The banked share MUST leave before anything is invested again, and no program MUST be able to take it back. (`DEC-84`, `CTL-112`, §69.13; AC-110 to AC-112)

Every asset

- **FR-063**: Every kind of asset and every place MUST be judged by the same service and measure. (§69.15; AC-113, AC-115)
- **FR-064**: A new kind or place MUST need only a profile and a sheet, and unknown MUST mean the worst case. (§69.15; AC-114)

One service

- **FR-065**: One live picture MUST agree with the books and MUST be rebuilt from them. (§70.1; AC-116)
- **FR-066**: All calls MUST be solved together before a deadline, beside a simple rule. (§70.4; AC-117)
- **FR-067**: Only one copy MUST decide, and a second MUST be able to take over. (`DEC-85`, §70.2; AC-118, AC-119)
- **FR-068**: The same program MUST serve every pattern and every kind without naming a place. (§70.5; AC-120)
- **FR-069**: Each day MUST be replayed, and the service MUST show what it brings and costs. (§70.6, §70.7; AC-121, AC-122)

Plug and connections

- **FR-070**: All providers MUST be reached through one form, and what one cannot do MUST be said. (`DEC-86`, §71.5; AC-123, AC-126)
- **FR-071**: A movement without an answer MUST be looked up by two readers and never sent again blindly. (§71.1, §71.9; AC-124)
- **FR-072**: Each arrival MUST be matched or set aside. (§71.9; AC-125)
- **FR-073**: No key MUST both pay out and add addresses, and no real provider MUST be reachable before the owner opens it. (§71.4, §71.8; AC-127, AC-128)

Named services

- **FR-074**: Each job in use MUST have a named first choice and a spare with dated sheets, and an open question MUST block the opening. (`DEC-87`, §72.2, §72.7; AC-129, AC-130)
- **FR-075**: Company money MUST NOT reach an account that belongs to a person. (§72.3; AC-131)

World of exchanges

- **FR-076**: The venue book MUST hold every place of the official lists with exactly one of four levels, and the levels MUST be counted apart. (`DEC-88`, §73.1, §73.2; AC-132)
- **FR-077**: A new exchange of a known family MUST be added with a sheet and no new program. (§73.4; AC-133)
- **FR-078**: A connector for bets MUST have no order function. (§73.4; AC-134)
- **FR-079**: The connector maker MUST stop at practice and MUST read and pay only inside a mandate the owner signed; level 4 MUST need the owner, and a writer MUST NOT pass its own connector. (§73.5; AC-135)
- **FR-080**: Items MUST be joined by official number, address or exact question, never by name. (§73.7; AC-136)
- **FR-081**: Watching MUST stay inside a budget of places. (§73.6; AC-137)
- **FR-082**: A borrowed library MUST NOT read a key. (§73.3; AC-138)

### Key Entities

- **Venue line**: official code, name, country, kind, level, family, gateway, watch speed, last check.
- **Service sheet**: name, job, first or spare, price, source, date, open questions.
- **Connection**: provider, job, abilities, state, spare, rights of its key.
- **Arrival**: place, sum, coin, movement it belongs to.
- **Live picture**: places, sums, trips, risks, reservations, age of each fact.
- **Lead**: which copy decides, its number, its end.
- **Regret**: day, gap to the best plan, cause.
- **Asset profile**: kind, open hours, when sale money is free, stress loss, trap, owner of the source.
- **Ready purse**: place, size, reason, last use, refill.
- **Chain**: number, links, worst case, state of each link, way out of each.
- **Vault**: share by business, what it holds, sum banked, who may open it.
- **Call for money**: strategy, why, place, by when, end, cautious chance, gain and loss, room.
- **Size decision**: six caps, the one that won, giver, reservation, cost, tax.
- **Risk setting**: name, loss per idea and day, two falls, money kept free, who chose it.
- **Tax sheet**: owner, country, asset, account type, rate, source, date, adviser's answer.
- **Flow mandate**: sum, places, coins, chains, limits, cost budget, start, end, signature.
- **Flow plan**: moment, needs of four windows, moves, moves refused, cost, gain.
- **Coin and chain sheet**: issuer, price, health, blocks to wait, fee store, readers.
- **Pool sheet**: address, who can change it, size, examinations, failures.
- **Road sheet**: both ends, currencies, sizes, latest hours, closed days, fees, rate difference, terms, dates, real costs and times.
- **Currency sheet**: code, decimals, group, deciding fact, controls, tax, holidays.
- **Place file**: type, operator, licence, who keeps the money, ten steps with results, range.
- **Movement**: number, reason, entity, ends, amounts, compared roads, state, expected and real cost and arrival, rate, approval.
- **Loan offer**: lender, amount, currency, interest, fees, unused money, leaving cost, security, guarantee, call right, four answers.
- **Money limit**: danger, value, who set it, act.

## Success Criteria *(mandatory)*

### Measurable Outcomes

Targets come from the blueprint's design values. None has been measured.

- **SC-001**: `WE-50` is reproduced to the cent, with its turning point.
- **SC-002**: In a made-up year with 12 currencies and 30 places, no need known in time is met late.
- **SC-003**: In 10,000 random orders of events the total never changes without a booked reason, and nothing is sent twice.
- **SC-004**: A third place of each of the nine types that may be used is added without a change of program.
- **SC-005**: All thirteen dangers and all four loan questions stop what they should stop.
- **SC-006**: `WE-51` is reproduced to the cent, and in a simulated year no term of the mandate is broken for a single minute.
- **SC-007**: `WE-52` is reproduced to the cent, 99 of 100 calls are answered within one second, and no size passes a cap.

## Assumptions

- The wallet, its ranges, the calendar of needs and the loan register are built by `ALG-LEDGER`.
- Rates, fees, holidays and offers in tests are invented. No account is opened and no provider is called.
- Starting limits come from §67.10 and §67.11 until the owner signs others.

## Dependencies

| Needs | From |
|---|---|
| Wallet, ranges, needs, loans, statements | `ALG-LEDGER` |
| Limits, halt, permission | `ALG-AUTH` |
| Legal answers and capability sheets of venues | `ALG-EXECUTE` |
| Exposures and hedges | `ALG-MARKETS` |
| Best use of money | `ALG-ALLOC` |
| Consumed by | `ALG-PLANS`, `ALG-SHELL`, `ALG-ALLOC` |

## Open owner decisions

- **OD-BORROW**: whether the desk may draw on a credit line the owner has signed, and how much. A yes first changes §36.5 of the blueprint. Until then each draw needs a person. Affects FR-022.
- **OD-EARMARK**: the banked share and what the vault holds. Until then 20% is shown on paper. Affects FR-062.
- **OD-ACTIVITIES**: the tax home, companies and an adviser. Until then the cautious rate. Affects FR-051.
- **OD-WALLET**: the flow mandate, signed once: the sum of working money, places, coins, chains and limits. Until then the engine plans on paper. Affects FR-012, FR-030.
- **OD-PARAMS**: one of Careful, Balanced or Bold, and the limits of §67.10. Until then real actions are denied, and the starting values serve only for calculations on paper, with Careful. Affects FR-024, FR-048.
- **OD-ACTIVITIES**: which countries and markets come first. Until then sheets are written and no account is opened. Affects FR-009.
- **OD-LIVE**: real money at all. Until then everything is a simulation. Affects FR-028.
