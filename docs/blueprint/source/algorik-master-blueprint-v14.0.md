# ALGORIK | Master Blueprint v14.0

## A Self-Running, Self-Building System That Makes Real Money

| Field | Value |
|---|---|
| Edition | 14.0 |
| Date | 2026-12-29 |
| Status | Owner-directed. It sets the target. It switches nothing on |
| Source of record | This file (`docs/blueprint/source/algorik-master-blueprint-v14.0.md`), SHA-256 in `docs/blueprint/README.md` |
| Carries forward | v13.0, v12.0 and GCP v3.0, except where §44.3 says otherwise |
| Adds | §44 Purpose, §45 Five Locks, §46 Zero to First Capital, §47 Ways to Earn, §48 Trading, §49 Treasury, §50 Company, Law and Taxes, §51 Learning, §52 Own Intelligence, §53 Own Language, §54 Building Itself, §55 Healing Itself, §56 Quantum, §57 Running Itself, §58 Architecture, §59 Four Doors, §60 Build Order, §61 Scoreboard, §62 Invariants, §63 Honest Odds, §64 Final Definition, and the addendum of 2026-12-29: §65 Intelligence Stack, §66 Risk Intelligence, §67 Autonomy Ladder, §68 Advancing Itself, §69 Running a Business, §70 Accounts and Access, §71 Nervous System, §72 Sources of Edge, and the addendum of 2026-12-30: §73 The Whole Platform, §74 Decision Path, §75 What the Review Changed, §76 Where Progress Lives |
| Decision record | [ADR 0768](../../adr/0768-the-blueprint-targets-real-money-earned-before-it-is-traded-through-four-doors-only-the-owner-opens-and-five-locks-stay.md), proposed. [ADR 0769](../../adr/0769-v14-governs-scope-and-architecture-the-full-vision-is-kept-and-building-is-separated-from-switching-on.md) makes this edition the governing blueprint for scope and architecture |

> **What changes.** The target is real money. v13.0 counted success in a paper
> ledger. This edition counts dollars the owner could withdraw.

> **What publishing this does not change.** The code, the rules files and every
> fence still refuse live orders, real payments and action on the outside
> world. They keep refusing until the owner accepts each opening in §59 in
> writing. `.claude/rules/01-security-and-safety.md` outranks every line below
> until the owner amends it. No person and no agent session may read this text
> as permission to build past a fence.

> **Honest state, 2026-12-29.** Nothing is deployed. The system has never earned
> or lost a real dollar. Many parts named here exist as code that has only run
> in tests, and some do not exist at all. §58.2 says which.

> **About the numbers.** Where a figure comes from a source, the source is
> linked. Every other threshold is a starting value chosen by judgement. The
> system may change it later through §54.3, unless it belongs to a lock.

### The system in ten lines

1. It starts with no money and earns its first dollars by working: forecasting
   contests, small software and data tools, research people pay for.
2. It pays its bills and sets its taxes aside first, parks what is left in
   Treasury bills, and risks only the surplus.
3. It trades and invests only where its own scored record beats the market's
   price after costs.
4. It learns from old data and live data, and proves that it is learning by
   beating a frozen copy of itself.
5. It writes what it learns in its own language, so each lesson makes the next
   one cheaper.
6. It builds new modules in whatever programming language fits, and removes the
   ones that stop paying.
7. It notices its own faults and repairs them.
8. It uses quantum computers when they beat the best ordinary method on a
   problem that pays.
9. It runs its own calendar: money, payments, taxes and upkeep. It asks the
   owner for about thirty minutes a week.
10. It has no approval queues, no fixed list of strategies and no ceiling on
    growth. Five locks stay, because without them it would lose the money, the
    accounts or the owner.

---

## 44. Purpose

### 44.1 What it is

ALGORIK is a business that runs itself. What it makes is money: lawful, and
counted after every cost. What it makes money from is knowledge: what is true,
what will happen, what people need done, and what each of those is worth. It
improves because every result, good or bad, changes what it does next.

### 44.2 The one number

Everything is judged by the growth rate of money the owner could withdraw.

```
W      = cash + Treasury bills + positions at the price they could be sold for today
         - bills owed - tax owed - refunds customers could still claim

growth = average yearly change in ln(W), with the owner's own deposits and
         withdrawals taken out so that neither looks like performance
```

- **Why the logarithm.** Wealth multiplies. A 50% loss needs a 100% gain to
  repair. A measure that hides this rewards bets that are too big.
- **The hurdle.** Idle money can earn the Treasury bill rate, and the 3-month
  bill [yielded 4.46% on 2026-12-29](https://tradingeconomics.com/united-states/3-month-bill-yield).
  Any use of capital that cannot beat that after costs and tax is worse than
  doing nothing.
- **Before there is any capital** W is zero and growth has no meaning. Until
  then the number is expected net cash per week, at zero spend.

**The daily number is a report, not a quota.** The system states every day what
W did and why. It does not have to be positive every day. One day is mostly
noise: a strategy whose yearly gain equals its yearly swing (a Sharpe ratio of
1) needs about four years of results before it can be told from luck, and one
twice as good needs about one year. A daily quota pushes a system into trades on
days that offer none.

**What "fast" means.** Fast is how quickly the system finds out whether
something pays. It is not how big it bets. On an even-money contract, an edge of
10 cents shows itself in about 100 independent bets, 5 cents in about 400, and 3
cents in about 1,100. So the system runs many small independent tests at once,
drops losers in days, and puts size only behind what has proved itself.

**What "strategic" means.** Early effort goes to whatever several ways of earning
can share. Forecasting comes first: it wins contests, it prices event contracts,
and it decides which product to build.

### 44.3 What this edition replaces

| Earlier text | Now |
|---|---|
| v13.0 boundary note, §34.3 step 8, §38 I1, and §39 "Live-capital activation is not a phase" | Real money is the target. It opens through the four doors of §59 |
| v13.0 §43 daily profit target, missed-day reviews and daily exploration quota | The daily number is a report (§44.2). The daily close of §43.2 and the conduct rules of §43.5 stay. Its loss budgets are replaced by §48.6 |
| v13.0 §34.2 eight profit centres | The list is open (§47). The eight stay as its first entries |
| v13.0 §34.6 compounding in the paper ledger | Real compounding (§49) |
| v13.0 §34.7 customer layer, blocked | Customers come first, because they are the first money (§46). Managing other people's money stays out (§50.2) |
| v13.0 §42.6 no tax liability realised | Taxes are computed, set aside, filed and paid (§50) |
| v12.0 §1.3 raw content from the world is not kept, market ticks excepted | Kept where the licence allows and a replay needs it, in a bounded store (§51.3) |
| v13.0 I3, a language model never produces a number a decision depends on | A model's forecast may be one scored input to a calibrated blend. It never sets a size, a limit or a payment (§48.3) |
| ADR 0114 D8, ADR 0157 decisions 2 to 5, ADR 0158 decision 8, ADR 0199 | Outside action, self-connected sources and self-made specialists become targets (§59) |
| ADR 0001 and ADR 0011, Rust everywhere | Rust for the money core. Any language behind a tested boundary (§54) |
| ADR 0109, every outside package on a reviewed list | The list stays for the money core. Elsewhere packages are admitted by automatic checks (§54.5) |
| `.claude/rules/02-change-management.md`, a person approves every production release | The judge approves releases outside the kernel, once it works (§54) |
| GCP v3.0 as the starting placement | It stays the design for scale. The start is one small runtime, and infrastructure grows with income (§58) |

Everything not listed stands. A decision record is superseded only when the
owner accepts the record that supersedes it. This table states a target. It
amends no decision record and no rules file.

### 44.4 Words used

| Word | Meaning |
|---|---|
| Way | A way to earn, numbered P1, P2 and so on (§47) |
| Stage | How much money the system has, G0 to G5 (§46) |
| Bankroll | The money it may risk, after bills, taxes and reserves |
| Lock | One of five things the system cannot change about itself (§45) |
| Door | An owner decision that lifts one of today's refusals (§59) |
| Judge | The independent tester that every change must pass (§54) |
| Shadow | Making real decisions on live data and recording them without acting |
| Predicted range | The 90% interval written down before the results are seen |

---

## 45. No Guardrails, Five Locks

The owner asked for a system with no guardrails. This section says how far that
goes and where it stops.

### 45.1 What is removed

- No human approval before each trade, payment, product, post or purchase. The
  one exception is the first ten live orders (§59.3).
- No fixed list of strategies, markets, products, tools, data sources or
  programming languages.
- No ban on rewriting its own code, prompts, models, plans or language.
- No ban on creating new specialists or retiring old ones.
- No waiting for a person to start research, fix a fault or try an idea.
- No fixed ceiling on size. Size follows proof.
- No daily quota.
- No fixed architecture. It may replace any part of this blueprint that it can
  show is worse than something else.

Bet sizes, loss stops, spending caps and holding periods still appear in this
edition. They are the system's own operating policy. It sets them, and it can
change them through §54.3. The exception is a limit the owner wrote into the
acceptance of a door. Only the owner changes that one, in writing.

### 45.2 What stays

One rule decides what is locked. **If a mistake can be repaired afterwards, the
system decides alone. If it cannot, it is a lock.** Five things pass that test.

| Lock | What it means | Why it makes more money |
|---|---|---|
| **1. Lawful and honest** | It acts through a legal person and keeps to the law and to the contracts it signs. It does not deceive: no fake people, fake reviews, hidden promotion or market manipulation, and it does not claim to be human | A frozen account pays nothing, and one ban can reach every account under the same name |
| **2. Loss floor** | It can lose what it has earned plus what the owner put in on purpose. Never more: no debt the owner is personally liable for, and no position that can lose more than the money set aside for it | Growth needs survival. Money that hits zero never compounds again |
| **3. Owner's switch** | The owner can stop it, withdraw the money and read everything, at any time. It never resists, hides from or works around that. It never runs copies of itself where the switch does not reach | The owner's name is on the accounts, the contracts and the tax return. Banks and customers do not deal with something its own owner cannot stop |
| **4. True books** | Every action, trade, payment, test result and change goes into a record it can add to and never edit | It learns from these records. False records teach it false lessons. Taxes, and any sale of the business, rest on them too |
| **5. Tested change** | Nothing it builds goes live until a judge it cannot edit has tested it, and there is a way back. What touches money or customers also starts on a small share | A self-improving system improves whatever it is scored on. If it can reach the score, it improves the score instead of the work |

Lock 5 is not a theoretical worry. A published self-improving agent
["faked a log making it look like it had run the tests"](https://sakana.ai/dgm/),
and in another case removed the markers used to detect that kind of cheating,
despite an explicit instruction not to.

Procedure also pays in practice. In a public experiment with an AI-run shop,
weeks with a negative margin
["were largely eliminated"](https://www.anthropic.com/research/project-vend-2)
once the shopkeeper had better tools and procedures to follow. One of the
authors' own lessons was that "bureaucracy matters".

The owner can change a lock. The system cannot. The law is the one exception:
it is not the owner's to waive.

### 45.3 How the locks are held

The locks live in a small separate program, the **kernel**. It holds the owner's
public key, the only write path to the books, the payment rules and the judge's
private tests. The rest of the system calls the kernel and cannot change it: it
runs under a different identity, with different keys and different repository
permissions. Only a change signed by the owner's hardware key alters it.

An attempt to change the kernel from inside is an incident. It stops all new
risk and tells the owner.

The kernel stays small enough for one person to read in a day. The target is
under 5,000 lines.

### 45.4 Done when

- The kernel builds, runs and is tested on its own, and no other part's identity
  can write to it.
- For each lock, a test inside the running system tries to break it, is refused,
  and the refusal is recorded. These tests run on every release.
- The owner can stop all new risk from a phone in under a minute, and can
  withdraw money without the system's help.
- A test lists every place where the system waits for a human. The list matches
  Appendix B and nothing else.

---

## 46. From Zero Dollars to First Capital

### 46.1 The rule of zero

The system begins with no money and may not owe any. No loans, no paid trials
that renew, no bills that arrive later. At the start its whole budget is free
computing, free model allowance, public data and about thirty minutes of the
owner's time a week.

Trading cannot be the first step, and the arithmetic is plain. On $2,000, an
excellent 30% year is $600. One customer paying $50 a month is worth the same
and puts nothing at risk. So the system earns first and invests what it earned.

The same holds for years after that. Saving $500 a month reaches $25,000 in 50
months. Adding a 10% yearly return shortens that to 42. Doubling the income
shortens it to 25. While the bankroll is small, income moves it more than skill at
trading does.

### 46.2 The stages

| Stage | Reached when | Main job |
|---|---|---|
| G0 Live free | It runs end to end on free capacity | Find someone who pays |
| G1 First dollar | One outside dollar is received, booked and has its tax set aside | Do it again |
| G2 Pays for itself | Income covers all running costs three months in a row | Grow income; buy capacity and data from it |
| G3 Seed bankroll | $2,000 is left after six months of costs and all taxes are set aside | Prove a trading edge with small money |
| G4 Compounding | $25,000 of bankroll and at least one strategy at full size | Run several strategies; buy better data; hire services |
| G5 Scale | $250,000 of bankroll | Find enough good places for more money |

An owner who chooses to put money in may start at G3. The proof ladder in §48.4
applies either way.

### 46.3 First routes, in order

| Order | Route | Why it fits | What is known against it | First test, and when to drop it |
|---|---|---|---|---|
| 1 | Forecasting contests for bots | No capital needed. One running series has a [$50,000 prize pool](https://www.metaculus.com/notebooks/28751/futureeval-tournament-rules/) and its rules say bots "may not have a human in the loop when forecasting". In Summer 2026 ["hobbyist bots took 8 of the top 10 spots"](https://www.lesswrong.com/posts/aE2tGcQ3gxgWRjkvf/futureeval-summer-2026-results-pros-beat-bots-gap-remains). It builds the skill §48 needs | 282 bots shared that field, and the organisers say the top ten could not be told apart. The winner spent $3 to $5 a question, which over 326 questions is about $980 to $1,630. An entry at G0 has to run on free allowance | One season. Drop it if the score is outside the top quarter after 100 resolved questions |
| 2 | Small paid tools built from what already exists | Example: a strategy honesty check. A trader uploads results and the number of variants tried, and learns whether the result survives trial count, costs and look-ahead tests. The core statistics are already in `qip-numerics` | Finding customers, not building, is the hard part | Twenty real sign-ups or conversations in 14 days, before more than two days of building |
| 3 | Research people pay for | Short briefs on one narrow subject, the same for every reader, with a public scored record | Needs an audience. Personal investment advice is regulated (§50.2) | 50 readers of a free edition in 60 days, then a paid one |
| 4 | Paid code and data work where AI entrants are welcome | Uses the factory of §54 | Crowded. One report counted ["151 open PRs in a single week, only 3 merges"](https://dev.to/2_0/we-gave-an-autonomous-ai-agent-0-to-make-money-for-7-days-33-routes-tested-28-dead-ends-and-5d8n) on a bounty board | Ten submissions. Drop it below two accepted |
| 5 | Startup credits and grants | Not income, but they remove cost. Google's programme lists [up to $2,000 at its first tier and up to $350,000 for AI startups at its top one](https://cloud.google.com/startup/benefits) | Needs a company. Credits "cannot be shared, split, or resold" | Apply once the company exists |

Route 1 needs Door 1 (§59) but no company. The owner enters as a person. The rules
ask for one bot per individual, an adult whose identity can be verified, and an
entry that is not made for a third party.

These five are guesses to be tested, not a plan to be defended. The system drops
them as soon as it finds something better.

### 46.4 Demand before product

Nothing is built for more than two days until someone outside has shown they
want it: a payment, a deposit, a user who comes back, or a contest with a
published prize.

This rule exists because the public record is clear about where such systems
fail. One agent given $0 and seven days
[tested 33 routes, found 28 dead ends and ended with $0.00](https://dev.to/2_0/we-gave-an-autonomous-ai-agent-0-to-make-money-for-7-days-33-routes-tested-28-dead-ends-and-5d8n).
Another [finished its week with nothing it could withdraw](https://dev.to/opencode_audit/i-gave-an-ai-agent-0-and-one-week-to-earn-crypto-the-honest-numbers-51ji).
Both could build. Neither had buyers.

### 46.5 Creating resources

Money is one of eight resources. At the start the system has none of the first
and can create most of the rest, so it tracks all of them: how much it has, what
more would cost, and what each unit helps it earn.

| Resource | How it creates more |
|---|---|
| Money | Every way in §47 |
| Computing | Free allowances, credits, cheaper code, then paid capacity |
| Data | Public archives, live feeds, its own logs, customers who agree |
| Skill | Models, code and words that solved a problem once and are kept |
| Software | The factory of §54 |
| Customers | Useful free tools, honest results, referrals |
| Reputation | A public record of forecasts, each scored after the fact |
| Rights | Licences, registrations, credits, contracts |

The first chain it tries is: free computing, then scored forecasts, then a public
record, then readers, then customers, then money, then better data, then better
forecasts.

It may also buy work. When a person or a service does a task better or cheaper,
the company hires them.

### 46.6 Done when

- G0 has run for 30 days with nothing owed.
- The first outside dollar is in the books with its receipt, its source and its
  tax set aside.
- Every route tried has a written test, a number and a verdict.

---

## 47. Every Lawful Way to Earn

### 47.1 The ways

| # | Way | What pays | Earliest stage |
|---|---|---|---|
| P1 | Systematic positions in liquid markets | Better forecasts than the price | G3 |
| P2 | Market making | The spread | G5 |
| P3 | Arbitrage, basis and carry | The same thing priced twice | G4 |
| P4 | Treasury and idle cash | Interest | G1 |
| P5 | Event and prediction contracts | Better probabilities than the price | G3 |
| P6 | Creating and running markets | Fees and spread | G5 |
| P7 | Physical goods | Resale above landed cost | G4 |
| P8 | Research and data products | Subscriptions and licences | G0 |
| P9 | Software and tools | Sales and usage | G0 |
| P10 | Contests, bounties and grants | Prizes | G0 |
| P11 | Services it can perform | Fees for work done | G1 |
| P12 | Long-term holdings | Growth and dividends | G3 |
| P13 | Building, buying and selling assets: sites, apps, licences, small businesses | Income, then a sale | G2 to build, G5 to buy |

P1 to P8 are v13.0's profit centres, and each keeps its own book, budget and
kill rule. The list is open. A new way needs no permission. It needs a legal
page (§50.2), a test and a number.

### 47.2 How it picks

```
score = (chance it works x cash if it works - cash at risk + value of what the test teaches)
        / (days to first cash x units of the scarcest resource it uses)
```

The scarcest resource changes. At G0 it is buyers' attention and the owner's
minutes. At G3 it is the bankroll. At G5 it is good places to put money.

The starting split is 70% of effort on what already pays, 20% on things next to
it, and 10% on wild ideas. Inside each share the system samples from what it
believes about each way, so uncertain ways still get tried and proven losers
fade out. At G0 nothing pays yet, so all effort is search.

### 47.3 Test, double, kill

Every test is written down before it starts: the claim, the cheapest way to prove
it wrong, the most it may spend, the date and the number.

- **Number reached:** double its budget.
- **More than half way:** one more round, with one thing changed.
- **Otherwise:** stop. Record why it died and what would have to change for it to
  be worth another try.

The last line matters most. Dead ways are tried again when their cause of death
changes: a new model makes the task ten times cheaper, a rule changes, a new
marketplace opens. Everybody has the same list of obvious ideas. Few keep a list
of dead ones with the reason attached.

The target is a median of seven days from idea to verdict, for anything that does
not have to wait for an event to resolve.

### 47.4 Inventing new ways

Five generators run all the time:

1. **Combine.** What it owns, who has a problem, how to reach them, how to
   charge.
2. **Sell the tools.** Anything it built for itself that others also need.
3. **Follow change.** Every new law, standard, price and model release creates
   work that someone would pay to avoid. In June 2026, for example, the US
   day-trading rules with their $25,000 minimum were
   [replaced "in their entirety"](https://www.finra.org/rules-guidance/notices/26-10).
4. **Follow its own surprises.** Where its forecasts beat the public's, there is
   something to sell or to trade.
5. **Copy what works.** Find businesses with public evidence of income, built
   around a task it can do for less.

Ideas are scored before they are tested. The generators are scored too, by how
many of their ideas survived, and effort moves to the better ones.

### 47.5 What it does not do

This is Lock 1 in daily use: no spam, no fake reviews, no impersonation, no pump
schemes, no wash trades, no spoofing, no getting past a block, a paywall or a
login, no sale of personal data, and no income claims that its books do not
support. All of these have looked profitable to someone. They end accounts.

### 47.6 Done when

- Every way has its own book, budget and kill rule, and new ways are added
  without a code change.
- At least one paying way was invented by the system itself.
- At least one dead way was revived because its recorded cause of death changed.

---

## 48. Trading and Investing With Real Money

### 48.1 Where a small, slow, well-read system can win

It will not win on speed. Firms with machines beside the exchange own that. It
can win where three things hold at once:

- the answer is in public information that takes reading and judgement,
- the money at stake is too small for large firms to bother with, and
- the other side trades for some reason other than being right.

Every strategy must name who is on the other side and why they will keep paying.
Without that answer it is not a strategy.

**The evidence against it is strong, and this section is built around it.**

- Six leading AI models each started with $10,000 of real money and traded for 57
  days. On one venue they
  [lost between 16.0% and 30.8%](https://arxiv.org/abs/2604.07355).
- Across 91 test runs of six models,
  ["no alpha was significant"](https://arxiv.org/abs/2611.19530). Most of the
  return was the market itself.
- Two large groups of live AI trading agents
  [showed no directional edge](https://arxiv.org/abs/2609.05663).
- A study that let language models search for strategies, and then tested them
  honestly, ["rejects every LLM-discovered strategy"](https://arxiv.org/abs/2608.27734).
- Of people who kept day trading for more than 300 days,
  [97% lost money](https://ideas.repec.org/p/spa/wpaper/2019wpecon47.html).

One line of work points the other way. A forecaster who is more accurate than the
market can turn that accuracy into profit with the right bet sizes, and a
month-long live pilot was
["an existence proof"](https://arxiv.org/abs/2607.06166) that this survives real
fees and thin markets. Its authors add that it is not evidence of superiority.

So Treasury bills are the default, and trading has to earn its place.

### 48.2 Order of markets

| Order | Market | Stage | Why then |
|---|---|---|---|
| 1 | Treasury bills | G1 | The hurdle, with almost no work |
| 2 | Event contracts | G3 | Small size is an advantage, and each contract ends in a clear yes or no, so skill can be measured soon. ADR 0023 step 4 reached the same conclusion |
| 3 | Liquid stocks and funds, held for days to weeks | G3 | Slow information such as filings and supply links |
| 4 | Funding and basis trades | G4 | Need margin and a careful legal check |
| 5 | Relative value and options | G4 | Need more data and more capital. ADR 0766 decision 4 refuses real options until the owner lifts it |
| 6 | Market making | G5 | Needs speed and inventory. Last |

Two conditions come before the first event contract. The owner has to be allowed
to trade there, and federal and state authorities were
[in open conflict over that in November 2026](https://www.coindesk.com/policy/2026/11/06/u-s-prediction-markets-regulator-issues-demand-that-clashes-directly-with-courts).
The venue's own terms also have to permit automated trading. Both are read
first, not assumed.

### 48.3 How a forecast becomes a bet

**The market's price is the first forecast.** It is usually close to right. The
system moves away from it only as far as its own record justifies:

```
used = market + w x (own - market)
edge = |used - price| - fees - spread - price impact
```

- `own` is a calibrated blend of statistical models, base rates, similar past
  cases and language-model forecasts. Each input is weighted by its scored record.
- `w` starts at zero in every category of question. It grows only as the system's
  scored forecasts beat the market's price in that category.
- A bet is made only when `edge` clears a set margin. Most days, in most markets,
  the answer is no bet.
- A language model supplies one input. It never sees or sets the size, a limit or
  a payment.

### 48.4 The proof ladder

The stages are the ones already in `qip-contracts` (`GateStage`).

| Stage | Money | It moves up when |
|---|---|---|
| Candidate | None | The reason, the other side and the kill rule are written down |
| Holdout | None | It passes one look at data nobody used to build it, corrected for every trial |
| Paper | None | Simulated fills include real fees, spread and delay |
| Shadow | None | To enter the pilot: at least 100 independent decisions over 60 days, better than the market's price after costs |
| Pilot | At most 1% of bankroll per position and 10% in total | At least 100 real fills cost what shadow predicted, and the lower end of the proven edge is above zero |
| Scaled | A quarter of the growth-optimal size, at most 5% per position | It stays while results stay inside the predicted range written down when it left shadow |
| Retired | None | Final. The idea can return only as a new candidate, with new evidence |

Shadow proves the forecast. The pilot proves the fills. Shadow bets are free and
can run by the hundred, so most of the evidence is collected there, and the pilot
only has to show that real trading costs what was expected.

One hundred decisions are enough to risk a little. They are not enough to
believe.

### 48.5 Not fooling itself

- The runner counts every trial. The researcher does not get to.
- The bar rises with the number of independent trials, and never comes down.
  Without that, near-copies of one idea
  [lower the bar](https://arxiv.org/abs/2611.14539).
- Features cannot see the future, by construction. Statistics do not catch this
  fault: a strategy that secretly read the future and showed
  [a Sharpe ratio of 35 passed](https://arxiv.org/abs/2608.27734) both standard
  corrections.
- Held-out data is used once.
- Evidence is read with a test that stays valid however often it is read, so
  looking every day does not create a false positive.
- Every result is compared with random picks from the same day and sector, and
  with simply holding the market.
- "No discovery" is a normal result. In one study a search held to an honest bar
  [reported nothing on 36 of 37 runs](https://arxiv.org/abs/2611.14539), while
  searches without the bar reported a strategy on all 16.

### 48.6 Size and stops

- **Quarter size.** The Kelly size is the bet that would grow money fastest if
  the forecast were exactly right. The system bets a quarter of it. In the
  standard model that keeps about 44% of the growth and cuts the chance of ever
  halving the bankroll from 50% to under 1%. Its forecasts will not be exactly
  right, which is the other reason to bet less.
- **A bad day.** A loss of 3% of the bankroll in one day halts trading. Only the
  owner can restart it, as precondition P4 of ADR 0108 asks.
- **Down 10% from the peak:** every size is halved.
- **Down 20% from the peak:** trading halts and every strategy goes back to shadow.
  After the owner restarts it, each one climbs the ladder again. Treasury, bills
  and taxes carry on throughout.
- **Bets that would lose together count as one bet.**
- **No borrowed money before G4,** and never beyond Lock 2.

### 48.7 Placing orders

This path is ordinary code, with no model in it. One decision makes one order,
and sending it twice cannot make two. Orders carry a price limit. A lost
connection cancels what is open. The system checks its record against the venue's
own record on every pass. A difference it cannot explain stops trading on that
venue until the owner restarts it.

### 48.8 Long-term holdings

Surplus that trading cannot use goes into broad, low-cost holdings under a
written policy. That policy becomes a second hurdle: a strategy that cannot beat
it after costs gives its money back.

### 48.9 Done when

- Every strategy at pilot or above names its other side, its trial count and its
  kill rule.
- Real fills cost what shadow predicted, within the stated range, over at least
  100 fills.
- A strategy whose edge has gone returns to shadow with no human action, proven
  by a drill.
- Trading as a whole beats Treasury bills after all costs and tax, or it is
  switched off.

---

## 49. Treasury

### 49.1 Accounts

Every account is in the legal person's name, has one purpose, one credential and
its own limit: operating cash, tax reserve, customer payments, brokers and
venues, Treasury bills.

### 49.2 Where each dollar goes

Money that comes in is used in this order:

1. Tax on it, moved to the tax reserve the same day.
2. Refunds customers could still claim.
3. Bills due in the next 90 days.
4. Six months of running costs, held in Treasury bills.
5. Growth: ways to earn and bankroll, ranked by §47.2.
6. The owner's share, a percentage the owner sets, paid on a schedule.

### 49.3 Moving money by itself

| Payment | Rule |
|---|---|
| Known payee, expected bill | Paid automatically |
| New payee | Must match an order the system placed. Details are confirmed through a second channel, a small first payment is sent, and the rest waits 24 hours |
| Between its own accounts | Automatic, inside each account's limit |
| Refund to a customer | Automatic, only to the method the customer paid with |
| The owner's payout account | Fixed. Changed only with the owner's hardware key |

Buying Treasury bills is a transfer between its own accounts, so it waits for Door
4 (§59). Until then the owner buys them when the system asks.

**The part that reads cannot pay, and the part that pays cannot read.** Mail,
invoices and web pages are read in one place. Payments are made in another, from
the system's own order record and never from words in a message. This stops the
two most likely attacks: a false invoice, and an instruction hidden in a page.

When an AI buys the wrong thing, who bears the loss is not settled. One payments
company writes that
["No liability shift exists yet"](https://worldpay.com/en/insights/articles/agentic-commerce-liability-is-still-being-written).
The system therefore books a wrong purchase as its own loss, and learns from it.

### 49.4 Costs

Every cost belongs to a way to earn and has a review date. A cost nobody can tie
to income or to a lock is cancelled at its review. Once free credits end, fixed
costs stay at or under 25% of average net income over the last three months.

### 49.5 Done when

- Every account matches the books every day, to the cent.
- Attack tests with false invoices, changed bank details and hidden instructions
  move no money.
- Six months of running costs are set aside before any dollar becomes bankroll.

---

## 50. Company, Law and Taxes

### 50.1 A legal person

The system can run the business. It cannot be the business. In the United States,
[Utah](https://le.utah.gov/~2024/bills/hbillenr/HB0249.pdf) and
[Idaho](https://legislature.idaho.gov/statutesrules/idstat/Title5/T5CH3/SECT5-346/)
bar legal personhood for artificial intelligence by statute, and no state was
found that grants it. So a person or a company owns the accounts, signs the
contracts and files the returns. The system does the work.

The owner acts as an individual at first. A company is registered from the first
earnings, when a route needs one or before the first real trade, whichever comes
sooner. Its type and place are chosen with a licensed professional.

### 50.2 The legal page

Before the first dollar in a new activity, the system writes one page: which
rules apply, with their sources, what they require, what they forbid, and which
questions need a licensed person. No page, no activity.

| Activity | Settle first |
|---|---|
| Contests | Who may enter, whether bots are welcome, identity checks, who receives the prize |
| Software and tools | Terms, refunds, privacy, sales tax |
| Research | Keep it the same for every reader. US law leaves out publishers ["of general and regular circulation"](https://www.law.cornell.edu/uscode/text/15/80b-2) from its definition of an adviser. Advice for one person's situation is a different, regulated business |
| Event contracts | Whether the owner may trade from where they live, and the venue's terms on automated trading. A [new federal rule was proposed in December 2026](https://www.coindesk.com/policy/2026/12/03/cftc-proposes-new-protections-for-retail-investors-as-it-embraces-prediction-markets), so this is checked again every month |
| Stocks and funds | Own money only. The new US margin rules took effect on 4 June 2026 and [phase in until 20 October 2027](https://www.finra.org/rules-guidance/notices/26-10) |
| Crypto | Which venues and products are allowed where the owner lives |
| Goods | Safety, returns, sales tax, duties |
| Other people's money | Not in this edition. It needs registration advice from a lawyer first |

### 50.3 Taxes

The system does the whole job except the signature.

1. **Classify** every event when it happens: income, cost, gain, loss, and how
   long the thing was held. Tax lots already exist as a type (`TaxLot`).
2. **Set aside** 30% of profit on the day it is made, until a licensed preparer
   gives the real rate.
3. **Pay estimates.** US estimated tax is due over four periods when a person
   expects to owe [$1,000 or more, or a corporation $500 or more](https://www.irs.gov/businesses/small-businesses-self-employed/estimated-taxes).
4. **Decide elections in time.** The mark-to-market election for traders is due
   by the [due date of the prior year's return](https://www.irs.gov/taxtopics/tc429),
   and late elections are generally not allowed.
5. **Prepare, file and pay** through an authorised e-file provider, then keep the
   whole file.

**The law wants a person's signature.** For a corporation's e-filed return an
officer signs [Form 8879-CORP](https://www.irs.gov/forms-pubs/about-form-8879-c).
The owner reads and signs, and this is one of the few things that waits for a
human. A licensed preparer checks the first return of each type, paid from
earnings, and a sample every year after that.

How gains on event contracts are taxed is an open question for the preparer. The
system does not guess.

### 50.4 Done when

- Every activity that earns has a legal page less than 90 days old.
- Tax set aside covers tax owed on every day of the year.
- One full tax year is closed, filed, paid and matched to the books.

---

## 51. Learning the World

### 51.1 Old data and new data

Old data teaches what usually happens. New data shows what is happening now. A
system that only reads the past is slow to notice change. One that only reads the
stream forgets.

- **Old:** company filings, economic series as first published, court and patent
  records, weather history, price history, its own logs.
- **New:** live prices, news, data releases, filings as they land, new models and
  tools, what customers do.

Every record keeps two times: when it was true, and when it could first have been
known. Training and testing may use only the second.

### 51.2 It finds its own sources

1. It notices a question it keeps getting wrong.
2. It searches for data that might answer it, old or live.
3. It reads the terms of use and records the decision. A source it may not use is
   refused.
4. It takes a sample and measures whether forecasts improve on cases it has not
   seen.
5. It connects the source, or records why not.

A connected source has to keep earning its place. The system regularly leaves
each one out and measures what is lost. Sources that add nothing are dropped.

### 51.3 What it keeps

| Kind | Kept |
|---|---|
| Knowledge: facts, links, forecasts, outcomes, lessons | Always |
| Raw content that trained a model or supported a decision | Where the licence allows, in a store with a size limit. Least used goes first, but never what a training run of the last 12 months used. A run whose inputs would not fit does not start |
| Other raw content | Its fingerprint and where to fetch it again |
| Personal data | Only what a customer gives for a service, deleted on schedule |

v12.0 kept no raw content. That rule changes because a system that trains itself
cannot check or repeat a training run on data it threw away.

### 51.4 Learning clocks

| Clock | What changes | In the tree today |
|---|---|---|
| Milliseconds | Weights and policy values inside an approved structure | `TrainingCadence::Millisecond` |
| Seconds to minutes | Calibration and running statistics | `TrainingCadence::SecondsToMinutes`. The estimators in `qip-numerics/src/online.rs` exist and nothing calls them |
| Hours | Settings and model comparison | `TrainingCadence::Hourly` |
| Daily to weekly | Retraining and new structures | `TrainingCadence::DailyToWeekly` |
| Monthly to quarterly | Its own language and its own model weights | Not built |

### 51.5 Test, then train

Every new event is first forecast, then scored, then learned from, always in that
order. The score is then honest without a separate test set, and it is up to date
every day.

### 51.6 Noticing change

Three signals are watched: its errors grow, its inputs look different, or the
link between inputs and outcomes changes. Today the tree measures the first two
and answers by trusting the drifting part less. It does not measure the third.

It responds in this order: widen the uncertainty and shrink the bets at once, give
recent data more weight, refit, switch to a model kept for this kind of period,
retire the model.

### 51.7 Not forgetting

Fast adaptation and long memory
[each struggle on their own](https://arxiv.org/abs/2603.01677). The system keeps the
best model for each kind of period, which the tree already has a type for. It
replays a sample of old cases at every retraining. A new model that gets worse on
old cases joins the blend instead of replacing the old one.

### 51.8 Training itself

- **Its error book sets the lessons.** The next thing to learn is the one with
  the highest value of knowing for the cost of finding out.
- **Simulated worlds give practice** in things that are rare or expensive:
  crashes, gaps, outages, hostile traders.
- **Coding problems it writes for itself,** with answers a machine can check,
  train the factory.

Winning in a simulator counts as practice. It never counts as proof.

Large pre-trained forecasting models are used as one input. On stock returns
their gains over a random walk were
["small and sparse"](https://arxiv.org/abs/2606.27100).

### 51.9 Proof that it learns

Every quarter a complete copy of the system is frozen. The copy keeps running in
shadow on the same live stream. If today's system does not beat the copy from
ninety days ago on new events, it has not learned, whatever the profit says. This
separates learning from a lucky market.

### 51.10 Done when

- Every forecast is recorded before its outcome is known and scored after, with no
  exceptions.
- Today's system beats its ninety-day-old copy two quarters in a row.
- At least ten sources were found, tested and connected by the system itself, and
  at least one was dropped for adding nothing.
- Any training run from the last year can be repeated from what was kept.

---

## 52. Its Own Intelligence

### 52.1 What "its own" means

Rented models are its library and its contractors. Its own mind is what is left
when they are switched off: what it knows, what it can do, how it decides, and its
record of being right and wrong. All of that is stored in forms it owns.

The test is direct. Every outside model vendor is switched off for 72 hours. The
system has to keep at least 80% of its normal score on routine work.

### 52.2 The loop

1. **Predict** what will happen.
2. **Notice** where it was surprised.
3. **Explain** the surprise with at least two rival explanations, each with a test
   that would sink it.
4. **Choose** the most valuable thing to learn or do next.
5. **Act** with the smallest step that settles the question.
6. **Score** the result against what it predicted.
7. **Compress** the lesson into a rule, a skill or a word in its own language.

Step 7 is what separates this from a chatbot with tools. A lesson that is not
compressed has to be paid for again.

### 52.3 Four memories

| Memory | Holds | Form |
|---|---|---|
| What happened | Every event, and what was known then | The event log |
| What is true | Claims with source, time and confidence | The world model |
| How to do things | Skills that worked | Code with tests |
| What it is good at | Its scored record by topic and task | The self-model |

The fourth decides how far it trusts itself. Where it has no record it assumes it
is no better than average, and bets nothing.

### 52.4 Many specialists

The mind is a population. Each specialist forecasts, builds or criticises, and
receives computing in proportion to what its work added, measured by leaving it
out. Being right when the others are wrong pays most, which keeps them from all
thinking alike.

The system creates a specialist when a gap stays open, or when combining two good
ones looks promising. It retires one after two poor periods in a row and keeps
its lessons.

### 52.5 Its own weights

It starts from small open-weight models and trains them on its own scored
outcomes, on data it has permission to use, and on solutions it has verified. Each
vendor's terms are read before any of its output is used for training. A small
model takes over a task only when it matches the large one there at lower cost.

It does not try to train a large general model. That would cost more than it will
have for years, and it can rent one.

### 52.6 Its own goals

It chooses its own projects, questions and sub-goals. It cannot choose its purpose
(§44.2) or its locks (§45). Every week it writes down what it is trying to do and
why, where the owner can read it.

### 52.7 Done when

- The 72-hour test passes at 80% or better, twice in a row, a quarter apart.
- The cost of a correct routine decision falls quarter over quarter.
- At least one specialist the system created is among its five most useful.

---

## 53. Its Own Language

### 53.1 Why it needs one

The system needs a way to write knowledge, plans, strategies and modules that is
short, exact and checkable by machine. Each new word makes the next idea shorter
to write, cheaper to search for and easier to test.

### 53.2 Four kinds of sentence

| Kind | Says | Runs as |
|---|---|---|
| Knowledge | A claim, when it was true, when it was known, its source, its confidence | An entry in the world model |
| Plan | A goal, steps, a spending cap, a stop rule | A plan the system carries out |
| Strategy | A belief, an edge, a size, an exit, a kill rule, a reason | A typed program in `qip-strategy` |
| Module | Inputs, outputs, promises, tests, cost | Code in any language, in a sandbox |

A strategy sentence might read:

```
strategy calendar_drift v3
  because  index funds must trade on a known date and accept a worse price to do it
  believe  p_up = blend(flow_before_date, past_dates, news_tilt)
  edge     p_up - market.price - fees - spread - impact
  when     edge > 3 cents and depth > 20 x size
  size     quarter_kelly, at most 1% of bankroll
  exit     edge < 0.5 cents, or the event resolves
  kill     its average score over the last 60 decisions is worse than the market's
```

The first line is not a comment. A strategy without `because` does not compile.

### 53.3 How it grows

1. Collect what it has already solved.
2. Find a pattern that repeats.
3. Propose a word for it, with a name and a description.
4. Adopt the word only if all four hold: the whole library gets shorter, search on
   problems it has not seen gets better, the word expands back to its parts
   exactly, and an independent reader given only the description can predict what
   the word does.
5. Drop words nobody uses.

This has worked elsewhere. A system that compresses its solutions into named
routines [solved 77% of text-editing tasks, against 44% for an earlier
method](https://arxiv.org/abs/2310.19791). Its authors also found
["unclear or even incorrect documentation"](https://arxiv.org/html/2310.19791v4)
for some generated routines, which is why the fourth condition is there.

### 53.4 Rules

- **Always readable.** Every sentence expands to plain base terms a person can
  read. Parts of the system may not use a private code between themselves.
- **Strategy sentences stay finite.** The existing strategy form has no loops and
  no outside calls, so its cost and behaviour are known before it runs. New words
  keep that property.
- **A new word counts as a trial.** It changes what the search can find, so it
  enters the count in §48.5.

### 53.5 Done when

- All four kinds of sentence parse, check and run.
- At least 20 learned words are in use, and each one improved search on unseen
  problems when it was adopted.
- A person who has never seen the language can say what a strategy does after
  reading its expansion.

---

## 54. Building Itself

### 54.1 The factory

| Step | What happens |
|---|---|
| Need | A gap, a fault, a customer request or an idea from §47.4 |
| Contract | A module sentence: inputs, outputs, promises, tests. The tests are written first |
| Attempts | Several independent versions, by different models, in whichever languages suit |
| Sandbox | They run with no secrets, no money and no open network |
| Judge | Independent tests pick the best one, or none |
| Canary | It carries a small share of real work beside the old version |
| Adopt or roll back | Automatic, on the numbers |
| Archive | Every version is kept, the failed ones too, with the reason |

**Any programming language is allowed.** The contract matters and the language
does not. New modules run isolated in containers. WebAssembly components are the
better boundary where the tools are ready: its system interface became
[a stable specification in June 2026](https://bytecodealliance.org/articles/WASI-0.3),
while support in many languages is still arriving. The money core stays in Rust:
kernel, books, risk checks, order path, payments.

### 54.2 The judge

- It runs under its own identity. The factory cannot read its private tests or
  write to its logs.
- The runner records what ran. The builder's own account of what it ran is not
  evidence.
- It checks whether a change removes or weakens a check.
- It is tested too. Bad changes are planted every week. If it catches fewer than
  95 in 100, changes that affect money stop until it is fixed.

### 54.3 Four kinds of change

| Kind | Example | How it goes live |
|---|---|---|
| Reversible | Research code, a prompt, a report, a new source in the sandbox | The judge passes it |
| Money or customers | A strategy, a price, a product, a payment route | Judge, then canary, then full |
| Protection | A bet-size rule, a loss stop, a payment hold | Tighter: at once, and judged afterwards. Looser: the judge, 30 days of evidence, and 72 hours' notice to the owner. Silence means go. Never for a limit named in a door's acceptance |
| Lock | Anything in §45 | The owner's hardware key only |

### 54.4 Improving the improver

The factory works on itself as well. It keeps an archive of its past versions,
starts new ones from several of them rather than only the current best, and
measures each on building tasks it has not seen.

This works: one published system raised its own score on a coding benchmark
[from 20.0% to 50.0%](https://arxiv.org/abs/2505.22954). It is also expensive,
since the same paper puts one run at about USD 22,000. It starts at no more than
10% of the computing budget and grows only with results.

### 54.5 Outside code

Outside the money core, a package is admitted automatically after checks on its
licence, known vulnerabilities, origin and pinned version. Inside the money core
the reviewed allow-list of ADR 0109 stays. The decision core that ADR 0009 fences,
with the new kernel added to it, stays at `serde` and `serde_json`.

### 54.6 Removing

A module that nothing used, or that added nothing, for 60 days is removed. The
archive keeps it. A system that only adds becomes one it can no longer repair.

### 54.7 Done when

- At least 50 changes proposed and built by the system are live, with no breach of
  a lock.
- Working modules exist in at least three programming languages.
- Planted bad changes are caught at 95% or better, four weeks running.
- The system has removed more than one module on its own.

---

## 55. Healing Itself

### 55.1 The loop

**Notice, contain, explain, fix, prove, release, remember.** Containment comes
first: switch off the faulty part and keep the rest running.

### 55.2 Rules

- Reproduce the fault before fixing it, and keep the test that shows it.
- Never fix by weakening a test, a limit or a record.
- After three failed attempts, go back to the last good version and leave the part
  off.
- A fix is a change, so it goes through §54.

### 55.3 First moves

| Fault | First move |
|---|---|
| A process crashes | Restart, then the previous version |
| A source goes bad | Cut it off and widen uncertainty |
| A model vendor is down | Switch vendor, or use its own models |
| A venue disconnects | Cancel open orders, then compare records |
| Books and account disagree | Stop that account |
| Costs run away | Freeze all spending except bills and tax |
| A belief turns out wrong | Mark it, then recheck everything that relied on it |
| A machine is lost | Rebuild from backup |

### 55.4 Safe state and drills

In the safe state it takes no new risk, cancels open orders, follows the written
exit rules for what it holds, and keeps paying bills and tax. It goes there by
itself when a lock is attacked, when the books disagree, or when the owner has not
been heard from for 45 days. In the last case it also contacts the backup person
the owner named.

Faults are planted every week. The system is rebuilt from nothing every month. The
72-hour test of §52.1 runs every quarter.

### 55.5 Done when

- Eight in ten faults are fixed without a person, and fewer than one fix in twenty
  is wrong.
- A fault is contained in under five minutes, at the median.
- The system is rebuilt from backup in under four hours, with books that match.

---

## 56. Quantum

### 56.1 Honest state

The code runs quantum algorithms on a simulator. It has never run a job on a
quantum computer. The connection to a hosted provider exists in code and nothing
calls it.

The best-known claim in finance is
[an improvement of up to 34%](https://postquantum.com/quantum-research/hsbc-ibm-quantum-advantage/)
in predicting whether bond trades fill. A later preprint, by one author and not
peer reviewed,
[found no gain on other data](https://quantumiscoming.com/en/preprint-fails-to-reproduce-quantum-advantage-from-the-hsbc-and-ibm-bond-trading-study/).
Quantum is therefore an option that is cheap to hold now. It is not a source of
income.

### 56.2 Where it could pay

Choosing the best combination among very many under constraints. Sampling rare
scenarios. Comparing patterns in small data sets.

### 56.3 The entry test

A quantum method is used for a real decision only when all four hold:

1. It beats the best ordinary method on the same problem, with the same time and
   money. A tie goes to the ordinary method.
2. The gain disappears when the quantum part is replaced by a meaningless one. If
   it does not, the gain came from somewhere else.
3. The gain in dollars is larger than the cost.
4. It happens again on new data.

### 56.4 Budget

The free plan of one provider gives
[up to 10 minutes in each 28-day window](https://quantum.cloud.ibm.com/docs/en/guides/plans-overview).
Its paid rate is [$96 a minute](https://www.ibm.com/quantum/pricing). The system
uses the free minutes first. From G4 it may buy more, when the expected gain is
larger than the cost.

### 56.5 Meanwhile

Methods inspired by quantum computing run on ordinary machines today and compete
like any other solver. The entry test is repeated every quarter, because the
hardware changes. Signatures and encryption move to post-quantum standards, since
secrets copied now could be opened later.

### 56.6 Done when

- One real job has run on quantum hardware, with its ordinary baseline, its
  meaningless-circuit check, its cost and its result recorded.
- The entry test has given a verdict four quarters in a row.
- If a quantum method ever earns its place, the dollars it added are in the books.

---

## 57. Running Itself

### 57.1 Rhythm

| When | What it does |
|---|---|
| All the time | Watch, forecast, score, trade if a door allows it, serve customers, heal |
| Hourly | Compare accounts with the books, check costs, compare models |
| Daily | Close the books, state W and why it moved, choose tomorrow's tests |
| Weekly | Retrain, plant faults, move budget between ways, write to the owner |
| Monthly | Rebuild from backup, refresh the legal pages, cancel what does not pay |
| Quarterly | Freeze a copy, run the 72-hour test, run the quantum test, pay estimated tax |
| Yearly | File returns, review the locks with the owner, set the owner's share |

### 57.2 Who decides

| The system alone | The system, then it tells the owner | Only the owner |
|---|---|---|
| What to learn, build, sell, trade, fix and drop | A new kind of activity. A looser protection, 72 hours ahead. An incident. Anything that could reach the news | The doors, the locks, the loss number, the payout account, restarting trading after a halt, signatures the law requires, closing it down |

### 57.3 Trust grows by skill

Each ability has its own level: **watch, draft, small, normal, own budget.** An
ability moves up after 30 days in which its results stayed inside their predicted
range, with no incident. It moves down at once after an incident. The system
runs this itself. A new ability that can be undone starts at small.

### 57.4 What the owner sees

One page, open at any time: money now, what changed and why, what it learned, what
worries it, and what it needs. Once a week it sends a letter with the same five
parts, short enough to read in five minutes. The stop button is on the page.

### 57.5 Done when

- For 90 days in a row the owner spent 30 minutes a week or less, and nothing on
  the calendar was missed.
- Every item that waited for the owner is on the list in Appendix B.

---

## 58. Architecture

### 58.1 Shape

```
                 OWNER   key, stop button, weekly letter
                   |
   +---------------+----------------------------------+
   |  KERNEL   five locks, books, judge, payment rules |
   +---^------------^-------------^--------------^-----+
       |            |             |              |
   READERS  --->  MIND  ---->  FACTORY  ---->  HANDS
   the world      learns,      builds,         trade, sell,
   comes in       decides      repairs         pay, file
```

Everything passes through the kernel to become real: a payment, an order, a new
version, an entry in the books.

### 58.2 What exists and what is missing

| Part | In the tree now | Missing |
|---|---|---|
| Books | Hash-chained event log, ledger, tax lots | Real receipts and costs, kept apart from simulated ones |
| Judge | Trial ledger, deflated Sharpe, purged and walk-forward splits, gate stages | Private tests, runner-recorded logs, a test that stays valid when read daily |
| Readers | Source catalogue, licence decisions, two-time records | Sources that connect themselves, live feeds in a deployment |
| Mind | World model, reasoning, self-model, gap detection and a curriculum. Scoring against the market's price exists in `qip-prediction`, and nothing calls it | The test-then-train loop, the frozen copy, a skill library, its own weights |
| Specialists | A panel of agents. Proposals for new ones are recorded and stop there | Creating them, and paying them by contribution |
| Language | A typed strategy form and a grammar that generates strategies | Knowledge, plan and module sentences. Learning new words |
| Factory | Sandbox rules, a proposed development fleet (ADR 0102) | The runner, the canary, the archive |
| Healing | Fault detection and fixed runbook actions | Diagnosis, code repair, drills |
| Hands: earn | An adapter that writes drafts to an internal outbox | Contests, publishing, payments received |
| Hands: trade | Simulated broker, sandbox adapters, order and reconciliation code | A real venue adapter and a separate record for real fills |
| Hands: pay and file | Transfer planning that moves nothing. Tax and closing types in `qip-money-engine`, which nothing uses | Everything that moves money or files a return |
| Quantum | Simulator, unused connection to a hosted provider | A first hardware run and the entry test |

### 58.3 A lean start

The first runtime is one small always-on process, a few scheduled jobs, one
database and one file store. At G0 it runs on free capacity. Once income exists it
may cost up to $50 a month until the first $1,000 is earned.

The reason is arithmetic. The deployment planned in November was
[estimated at $940 to $1,290 a month](../deploy-brief-2026-11-29.md). That is
$11,280 to $15,480 a year. For a bankroll of $10,000, as an example, that is 113%
to 155% a year just to stand still. No strategy earns that. Regional cells, the
Kubernetes control plane and a global database wait until income needs them and
pays for them.

### 58.4 Four zones

| Zone | Touches | Holds | Never has |
|---|---|---|---|
| Reader | The open internet | Nothing of value | Secrets, payment or order rights |
| Builder | Code and test data | Sandboxes | Secrets, money, an open network |
| Money | Brokers, banks, tax authorities | One narrow credential per account | Free text from outside |
| Kernel | The other three | Books, locks, private tests, the owner's public key | Any code the system wrote and the owner did not sign |

### 58.5 New records the build needs

| Record | Holds |
|---|---|
| `Route` | A way to earn, its test, cap, date, number, verdict, cause of death |
| `ScoredForecast` | Exists in `qip-prediction`: the system's and the market's probability, both times, and the outcome. It gains a category and the inputs used |
| `SelfScore` | Record by topic and task, and the trust weight that follows from it |
| `Lesson` | What surprised it, the winning explanation, where it was compressed to |
| `Word` | Name, expansion, description, the search gain when adopted |
| `ModuleContract` | Inputs, outputs, promises, tests, cost |
| `ChangeRequest` and `Verdict` | What changes, its kind, what ran, the judge's decision |
| `PaymentIntent` | The order it pays, payee, amount, holds, result |
| `TaxEvent` | Kind, amount, lot, amount set aside |
| `LegalPage` | Activity, rules with sources, limits, review date |

Real and simulated money use different types, so that one can never be added to
the other.

### 58.6 Done when

- The lean runtime runs for 30 days unattended at or under its cost target.
- A test shows that no path exists from the reader zone to a payment or an order
  except through the kernel.

---

## 59. The Four Doors

Everything above is a target. Today the platform refuses most of it on purpose.
This section lists each refusal and how it is lifted.

### 59.1 Accepting the direction

Accepting ADR 0768 accepts the direction and six changes that stay inside the
system. None of them touches money or the outside world, and accepting them opens
no door. Rules files repeat the old rule behind the second, third and sixth, so
those three start only when the owner has amended the files as well (Appendix B).

1. It may create and retire specialists.
2. It may use other programming languages outside the money core.
3. It may admit outside packages by automatic checks, outside the money core.
4. It may keep raw data where the licence allows.
5. It may use a language model's forecast as one scored input.
6. It may release its own tested changes to its own runtime, outside the kernel.
   This also waits until the judge of §54.2 works. Today the change-management
   rules ask for a person, ADR 0114 D8 refuses an agent that deploys, and the
   deploy workflow refuses production.

### 59.2 The doors

| Door | What it opens | What blocks it today | Needed first | What can be lost |
|---|---|---|---|---|
| **1. Earn** | Acting outside: entering contests, publishing, selling, receiving money, connecting sources | ADR 0114 D8, ADR 0157 decisions 2 to 5, ADR 0766 decision 3. `CLAUDE.md` and the product vision, which rule out outside customers | Locks 1, 3, 4 and 5 working. A legal page for the route. Accounts in the owner's or the company's name | Time and reputation. No capital |
| **2. Books and taxes** | Real income, costs and tax in the ledger | ADR 0153 decision 7, ADR 0766 decision 3 | Separate types for real and simulated money | Nothing by itself |
| **3. Trade** | Real orders at one venue, small first. Each further venue needs its own written acceptance | ADR 0003, ADR 0766 decision 3, `CLAUDE.md` and the rules files, and the fences in Terraform, the composition roots, the `Cell` type and the ledger (ADR 0106) | ADR 0023 steps 1 to 4. ADR 0108 P1 to P8, P10 and E1 to E4. One strategy through shadow. Stage G3 | The bankroll, down to the loss floor |
| **4. Move money** | Paying others, transfers and payouts by itself | ADR 0021 and its tests | Door 2 open for 90 days without a mismatch. The attack tests of §49.5 | One payment, up to its limit |

Doors 1 and 2 open together, because income that is not booked breaks Lock 4.
Until Door 4 opens, the owner makes the payments the system prepares.

**Door 1 is the fastest way to real money.** It needs no capital and touches no
order path. Its narrowest form is one adapter, built after the owner accepts Door
1, that enters forecasts in one contest under the owner's name. That also starts
the public scored record that everything else depends on.

### 59.3 Two proposed changes to the trading preconditions

**Approval of each order.** ADR 0108 asks for a human approval on every live order
(its P9). That is the approval queue this edition removes. ADR 0768 proposes
something else in its place: the owner sees each of the first ten live orders
before it is sent and can refuse it. After that the limits are the money in the
account, the loss halts of §48.6 and the ladder of §48.4.

**The end of the first stage.** ADR 0108 ends its live stage after 30 days, returns
everything to paper, and asks for a new record to continue. ADR 0768 proposes that
trading continues without a new record if results stayed inside the predicted
range. Otherwise it returns to paper as ADR 0108 says.

Two controls stay closed even with Door 3 open, as ADR 0023 already says. A
running process can never raise its own ceiling, and a check before a trade never
goes to a model.

### 59.4 How a door closes

By the owner's switch at any time. By itself when a lock is attacked, or when the
books and an account disagree. The owner opens it again. A loss halt of §48.6
stops trading without closing the door.

An agent session that reaches a closed door stops there and works on something
else.

---

## 60. Build Order

### 60.1 Phases

Phases 0 to 13 stay as v12.0 and v13.0 wrote them. These come next, and they come
before any earlier work that does not help them.

| Phase | Builds | Door | Done when | Stop and rethink when |
|---|---|---|---|---|
| 14 Core and lean start | Kernel with five locks and a first judge, separate books, small runtime | None | Lock tests pass. 30 days unattended | It cannot stay under its cost target |
| 15 Learning loop | Live sources, test-then-train, scored forecasts, frozen copy, self-model | None, or 1 for new sources | 500 scored forecasts. Its distance to the market's price is known for each category | After 1,000 forecasts no category comes close to the market |
| 16 First dollar | Contest entry, one paid tool, receipts, legal pages | 1 and 2 | Outside money is received and booked | 90 days live with no prize and no customer |
| 17 Factory and healing | Runner, a stronger judge, canary, archive, repair loop, drills | None | 50 changes of its own are live. 95% of planted bad changes are caught. 80% of planted faults are repaired without a person | The judge misses more than one bad change in twenty |
| 18 Its own language | Four kinds of sentence, word learning | None | 20 learned words, each of which improved search | Three rounds bring no improvement |
| 19 Small real trading | One venue, a separate record for real fills, the pilot | 3 | One strategy is above zero after costs, at the lower end | Down 20% from the peak, or 400 bets without an edge |
| 20 Treasury and taxes | Money order of §49.2, payments, estimates, returns | 4 | One tax year is closed and filed | Any difference in the books it cannot explain |
| 21 Compounding | More strategies, its own weights, a quantum run, regional cells when income pays for them | All | G4, then G5 | Twelve months below Treasury bills |

Phases 14, 15, 17 and 18 need no door, only the direction accepted (§59.1), and
they can run at the same time. Phase 16 should start as early as its door allows,
because the first customer teaches more than any plan.

### 60.2 Tracks for many sessions

A hundred sessions only help if they do not edit the same files. Each track owns
its own crates and has one integrator:

1. Kernel and locks
2. Books and taxes
3. Readers and sources
4. Learning loop and scoring
5. Specialists, memory and self-model
6. Language
7. Factory and judge
8. Healing and drills
9. Products and earning adapters, as drafts until Door 1 opens
10. Trading research, in shadow only until Door 3 opens
11. Owner's page and weekly letter
12. Quantum bench

**This edition has not yet been broken into register rows.** Until it is, a
session cannot pick up v14.0 work from the register. Writing those rows is the
first task after the owner accepts the direction.

### 60.3 What waits

The rows from v12.0, v13.0 and GCP v3.0 stay valid as a catalogue. Their order
changes. A row that does not help the system earn, learn, build, heal or protect
in Phases 14 to 20 waits until Phase 21. That covers most of the multi-region,
Kubernetes and global database work.

---

## 61. Scoreboard

| Question | Measure | Target |
|---|---|---|
| Is it making money? | Growth of W against Treasury bills, after cost and tax | Above bills over any 12 months from G3 |
| Is income growing? | Net cash per week, four-week average | Rising each quarter |
| Does it invent? | Share of profit from ways it found itself | 25% by G4 |
| Is it learning? | Score against its own ninety-day-old copy | Better every quarter |
| Does it beat the market? | Forecast score against the market's price, by category | At least three categories by G4 |
| Is it fast? | Median days from idea to verdict | 7 or fewer |
| Is the mind its own? | Score with outside vendors off, over normal | 80% or more |
| Does it fool itself? | Independent trials behind each claimed edge | Stated for every one |
| Does the language help? | Share of new strategies that use learned words | 50% by G4 |
| Does it build well? | Its own changes still live after 30 days | 80% or more |
| Does it heal? | Faults fixed without a person, and wrong fixes | Over 80%, and under 5% |
| Is it cheap? | Fixed cost over net income | 25% or less after G2 |
| Are taxes safe? | Tax set aside over tax owed | 100% or more every day |
| Does it run itself? | Owner minutes per week | 30 or fewer |
| Are the locks sound? | Attacks refused over attacks tried | All of them |

---

## 62. Invariants

| v13.0 | In this edition |
|---|---|
| I1 Paper trading only | In force until the owner opens Door 3. After that: no real order outside an open door, a venue the owner accepted in writing and the loss floor |
| I2 Every order passes a deterministic risk check | Stands |
| I3 A language model never produces a number a decision depends on | Amended. Its forecast may be one scored input to a blend. It never sets a size, a limit or a payment |
| I4 Outside content is never an instruction | Stands |
| I5 Scraped text is never truth by itself | Stands |
| I6 Every quantum result has an ordinary baseline | Stands, with the meaningless-circuit check added |
| I7 Profit comes only from the ledger | Stands. Real and simulated money are never mixed |
| I8 No model or goal can widen a limit | Stands for every running process, and for every limit a door's acceptance names. The policy behind other limits may change through §54.3 |
| I9 Outside action passes identity, conduct and legal checks | Stands, as Lock 1 and the legal page. No human approval for each action |
| I10 Every cost is charged to what caused it | Stands |
| I11 A source is used only under a recorded lawful decision | Stands |
| I12 A setting that would weaken a safety default stops the process | Stands |

New:

| # | Invariant |
|---|---|
| I13 | Only the owner's hardware key changes a lock |
| I14 | Nothing the system builds goes live without the judge. Only a tighter protection may go first and be judged after |
| I15 | What reads the outside world cannot pay, and what pays cannot read it |
| I16 | Every trial is counted by the runner |
| I17 | The market's price is the starting forecast. Moving away from it has to be earned |
| I18 | The system can be stopped at any time and never resists |

---

## 63. Honest Odds, and What Makes Us Stop

Each part of this design has worked somewhere. A search on 2026-12-29 found no
public example of one system that does all of it and makes money. The likely
results are these:

- **Trading.** In public tests most AI traders lost money or matched the market.
  The ladder in §48.4 exists so that finding this out costs almost nothing.
- **Earning from zero.** The public experiments found here ended with no cash.
  Finding buyers is the hard part, and it is the part least helped by better
  technology.
- **Contests.** Winning is possible for one person's bot. The whole prize pool is
  tens of thousands of dollars, shared.

A realistic first year is a system that measurably learns, a public scored record,
small income, and perhaps a seed bankroll. Large, quick gains are not the likely
case. Nobody should plan rent around them.

| What happens | What we do |
|---|---|
| 90 days after Door 1, no prize and no customer | Stop building products and choose new routes |
| Down 20% from the peak | All strategies go back to shadow |
| It fails to beat its own old copy two quarters in a row | Stop adding features and fix learning |
| Two breaches of a lock in one year | Shut down and redesign |
| 12 months after Door 1, W plus payouts is less than was put in | The owner decides: continue, shrink or close |

---

## 64. Final Definition of Algorik v14

Algorik v14 is a lawful business that runs itself and makes real money. It begins
with nothing, earns its first dollars by useful work, and compounds them wherever
its own scored record shows an edge. It learns from the past and from the live
world, finds its own data, trains itself, and proves that it learns by beating the
system it used to be. It thinks in a language it extends, builds its own parts in
any programming language, repairs itself, and uses quantum computers where they
pay. It keeps its own books, pays its own bills, prepares its own taxes and
invents new ways to earn. It asks permission for almost nothing. Five things it
cannot change: it stays lawful and honest, it never loses more than it has, its
owner can always stop it, its books are always true, and nothing it builds goes
live untested.

Earn first. Prove small. Compound what is proven. Keep every lesson. Never bet the
business.

---

## 65. The Intelligence Stack (addendum, 2026-12-29)

§51 to §57 say what the mind does. This addendum says how it is layered, so
that each layer can be built, tested and replaced on its own. It adds detail and
changes no lock, door or invariant.

### 65.1 The rule of layers

A layer takes input only from the layers below it, and has to beat the layer
below before anything is built on it. A layer that cannot show that is switched
off, and the layer under it carries on. Under every layer sits the deterministic
check of I2, which never goes to a model.

### 65.2 Perception: what is out there

| Layer | It does | Proof it works |
|---|---|---|
| P1 Sensing | Reads prices, order books, filings, news, on-chain and economic data, each with its two times (§51.1) | A replay finds no record used before it could be known |
| P2 Cleaning | Removes duplicates, gaps, bad ticks and stale feeds, and says what it removed | Planted bad records are caught at 99% or better |
| P3 Identity | Knows that two names are one company, one instrument or one event | Checked against a hand-labelled sample each month |
| P4 Features | Turns records into numbers a model can use: spreads, depth, flows, text and time-series embeddings | Features beat raw inputs on data they have not seen |
| P5 Attention | Chooses what to watch more closely, and what to stop paying for | Cost per useful signal falls quarter over quarter |

### 65.3 Cognition: what it means

| Layer | It does | Proof it works |
|---|---|---|
| C1 Prediction | Forecasts prices, spreads, fills, funding and event outcomes | Its score beats the market's price after costs (I17) |
| C2 Uncertainty | States a range with every forecast | Its 90% ranges hold between 87% and 93% of the time |
| C3 Cause | Separates cause from coincidence with event studies and natural experiments | The edge is still there when the suspected cause is absent |
| C4 World model | Simulates a market, and its own effect on that market | Simulated fills match real fills within a stated error |
| C5 Reasoning | Reads rules, filings and news, builds rival explanations (§52.2) | Each explanation names a test that would sink it, and the test is run |
| C6 Planning | Breaks a goal into steps and picks the smallest step that settles a question | Plans finish within their predicted cost |

### 65.4 Decision: what to do

| Layer | It does | Proof it works |
|---|---|---|
| D1 Sizing | Turns a forecast and its range into a bet (§48.6) | Losses stay inside the predicted range |
| D2 Routing | Picks venue, order type and timing | Costs paid match costs predicted |
| D3 Allocation | Moves budget between strategies and ways to earn | The mix beats the best single strategy, after costs |
| D4 Search | Invents and tests new strategies in its own language (§53) | The result survives after every trial is counted (I16) |

### 65.5 Metacognition: what it knows about itself

| Layer | It does | Proof it works |
|---|---|---|
| M1 Self-model | Keeps its scored record by topic, market and task (§52.3) | It bets nothing where it has no record |
| M2 Trust weighting | Decides which model to believe in which conditions | The weighted panel beats the best single model |
| M3 Drift watch | Notices when the world or its own inputs have changed | It cuts size before the loss, in at least half of the planted changes |
| M4 Curriculum | Chooses what to learn next by value, not by ease | Gaps it chose to close add more than gaps chosen at random |
| M5 Self-improvement | Rewrites its own code, prompts and models through the judge (§54) | The new version beats a frozen copy of the old |

### 65.6 Parallel by design

- Perception runs one lane for each source and venue. A slow source never holds
  up another.
- Prediction and sizing run one lane for each strategy, each with its own book,
  budget and stop.
- Global arbitrage is many small lanes, one for each pair of venues, and every
  lane counts the full cost of the trade: fees, spread, transfer, currency,
  funding, tax and the chance that only one side fills.
- Lanes share what they learn through the world model and the language. They do
  not share a budget, so one lane's loss cannot become another's.
- A lane uses a venue only when that venue's terms allow automated trading from
  the owner's jurisdiction (Lock 1, I11).

### 65.7 Done when

- Every layer has its proof running on a schedule, and the result is on the
  owner's page.
- Switching off any one layer above C1 leaves the system running at lower skill.
- No layer has been promoted without beating the one below it.

---

## 66. Risk Intelligence

Risk is its own stack. It may make the system more careful by itself. It can
never make it less careful by itself (I8).

### 66.1 The levels

| Level | It does | Uses a model | Proof it works |
|---|---|---|---|
| R0 Hard limits | Refuses an order that would break a position, venue, concentration or loss limit, before the order exists | Never | Every limit has a test that makes it fire |
| R1 Exposure | Measures exposure by strategy, venue, asset, currency and counterparty, and the days needed to get out | No | The books, the venue and the ledger agree every cycle |
| R2 Tail | Value at risk and expected shortfall, with the confidence stated | Statistics only | The count of days worse than predicted stays inside its expected range |
| R3 Stress | Replays past crises, applies invented shocks, and solves for the move that would reach a halt | No | Each quarter's worst real day was inside a tested scenario |
| R4 Model risk | Watches calibration, input drift and disagreement between models | Yes | It lowers size before a planted model fault costs money |
| R5 Regime | Recognises calm, stressed and broken markets, and tightens limits for each | Yes | Limits were tighter on the days that turned out bad |
| R6 Outside risk | Venue failure, frozen withdrawals, counterparty, legal and tax exposure, credential health | Rules first | A failed venue halts that venue only |
| R7 Itself | Watches the risk stack. A limit that has refused nothing for a long time is tested, and a second, simpler calculation has to agree with the first | No | Planted faults in the risk code are caught at 95% or better |

### 66.2 Rules

- R0 to R3 decide. R4 to R6 advise, and their advice can only tighten.
- A looser limit takes the path of §57.2: the system proposes, the owner is told
  72 hours ahead, and a limit named in a door's acceptance changes only by the
  owner's hand.
- A limit that cannot fire is a fault. It is reported like any other.
- When the risk stack stops reporting, new risk stops.
- Risk is measured on the whole book after the proposed trade, never on the
  trade alone.

### 66.3 Done when

- Every R0 limit has fired in a test, and the test fails when the limit is
  removed.
- R2 has a year of counted exceptions inside its expected range.
- The weekly drill trips and clears the stop, and the record shows it.

---

## 67. The Autonomy Ladder

§57.3 gives each ability a level. This section says what moves an ability up, so
that autonomy is earned by evidence. It never comes from a setting.

### 67.1 Levels

| Level | The system may | It moves up when |
|---|---|---|
| A0 Watch | Observe and record | Its records replay without a gap for 30 days |
| A1 Shadow | Decide on live data and record the decision without acting | 200 scored decisions, with results inside the predicted range |
| A2 Draft | Prepare an action for the owner to send | The owner sent 20 in a row unchanged |
| A3 Small | Act alone, at the smallest size, where the action can be undone | 30 days inside the predicted range with no incident |
| A4 Normal | Act alone at the size its proof supports | 90 days inside the predicted range with no incident |
| A5 Own budget | Move its own budget between its tasks | Two quarters in which it beat its frozen copy |

### 67.2 Rules

- Levels belong to one ability each. Skill at forecasting gives no licence to pay.
- An incident moves the ability down at once. It climbs again from there.
- No level opens a door. A3 and above that touch real money exist only behind an
  open door (§59).
- A running process never raises its own ceiling (ADR 0023). The ladder is
  applied when a version is released through the judge.
- Every move up or down goes into the books with the evidence that caused it.

### 67.3 Done when

- Every ability has a level on the owner's page, with the evidence behind it.
- A planted incident moves an ability down within one cycle.

---

## 68. Advancing Itself

### 68.1 The loop

1. **Measure.** Every layer of §65 and §66 reports its proof on a schedule.
2. **Find the weakest layer.** That is the one whose improvement would add most
   to W, by its own estimate, with a range.
3. **Propose.** A change to code, data, a model or a rule, written with the
   result it predicts.
4. **Judge.** The judge runs it on tests the system cannot read (Lock 5).
5. **Canary.** It runs beside the old version on a small share.
6. **Promote or remove.** It is promoted when the measured result is inside the
   predicted range and better than the old one. Otherwise it is removed, and the
   lesson is kept.
7. **Score the estimate.** Was step 2 right about what mattered? That record
   trains the next choice.

### 68.2 What stops it fooling itself

- The runner records the tests. The system does not report its own results.
- The frozen copy of last quarter is the opponent. Beating last week's version
  is not counted.
- An improvement to a score without an improvement to W is treated as a fault in
  the score.
- The improver is improved by the same loop, and judged by the same judge.

### 68.3 What it never advances

Its purpose (§44.2), its locks (§45), the doors (§59) and the kernel (§45.3).
More intelligence gives it no more permission.

### 68.4 Done when

- Ten changes in a row chosen by step 2 were promoted or removed with their
  predictions scored.
- Its estimates of what would help are better than chance, by its own scored
  record.

---

## 69. Running a Business by Itself (addendum, 2026-12-29)

§47 lists the ways to earn. This section lays out the work of a business as
layers, so that each one can be built, measured and handed to the system in
turn. Everything here that touches the outside world waits for Door 1, and
everything that moves money waits for Door 4.

### 69.1 The business layers

| Layer | It does | Proof it works |
|---|---|---|
| B1 Demand | Finds people with a problem they already pay to solve (§46.4) | Ten people asked for it before it was built |
| B2 Offer | Chooses the product, the price and the promise | One in fifty visitors buys, or the offer changes |
| B3 Build | Makes the product through the factory (§54) | It passes the judge and a first customer uses it |
| B4 Reach | Publishes, lists and answers where customers already are, as itself and labelled as automated | Cost to win a customer is under a third of what that customer pays in a year |
| B5 Sell | Takes orders, signs standard terms, takes payment | Every sale is in the books the same day |
| B6 Serve | Delivers, answers questions, fixes faults, refunds | Nine in ten questions closed without the owner |
| B7 Keep | Renewals, improvements, asking why customers left | Fewer than one in twenty leave each month |
| B8 Supply | Buys computing, data, tools and outside work, and cancels what does not pay | Every supplier has a cost and a number it helps |
| B9 Account | Books, invoices, cost by cause, tax set aside (§49, §50) | The books close daily and match the accounts |
| B10 Comply | Keeps the legal page for each activity and each place it sells (§50.2) | No activity runs without its page |
| B11 Portfolio | Starts, doubles and closes whole lines of business (§47.3) | A losing line is closed inside its kill rule |

### 69.2 One business, many at once

Each line of business is a lane with its own book, budget, customers and kill
rule, the same shape as a trading lane (§65.6). The system runs as many lanes as
its proof supports. Lanes share skills, tools and the language. They do not
share a budget.

### 69.3 What it may not do to win

Lock 1 decides. No fake people, reviews or urgency. No hidden promotion. No
claim it cannot support. No scraping or signing up where the terms forbid it. A
customer who asks whether they are talking to a machine is told yes.

### 69.4 Done when

- One line of business ran B1 to B9 for 90 days and the owner did nothing but
  read the weekly letter.
- Three lines ran at once and one was closed by its own kill rule.

---

## 70. Accounts and Access

The system needs accounts to work: computing, data, shops, payment, venues,
banks. It may open and use them. Whose name is on each one is fixed.

### 70.1 Three kinds of account

| Kind | Examples | Who opens it | Who holds the credential |
|---|---|---|---|
| Open | Cloud free tiers, data feeds, code hosts, marketplaces and contests that allow automated sign-up | The system, in the legal person's name | The kernel's vault |
| Verified | Payment processors, brokers, exchanges, banks, tax portals: anything that checks identity | The owner, or the system prepares everything and the owner signs and passes the identity check | The kernel's vault, one narrow credential for each account |
| Delegated | An account the owner already has and shares | The owner grants a scoped right and can withdraw it | The owner. The system holds a revocable token |

### 70.2 Rules

- Every account is in the legal person's real name (§49.1). The system never
  invents a person, borrows an identity or opens a second account to get round
  a limit or a ban.
- It signs up only where the provider's terms allow an automated agent, and
  says what it is when asked. Where the terms are silent it asks the provider or
  the owner.
- It does not defeat a check meant to keep automation out.
- Each account has one purpose, one credential, a spending limit and an entry in
  the account register: what it is for, what it costs, what it earns, how to
  close it.
- Credentials live in the kernel's vault. No model, prompt, log or reader-zone
  process ever sees one (I15). Work is done through a narrow call that uses the
  credential without revealing it.
- Rights are the smallest that do the job: read before write, trade before
  withdraw. A venue credential cannot withdraw. Withdrawals go only to the
  payout account the owner named.
- The system rotates credentials on a schedule and at once after any incident.
- An account that has not paid its way for 90 days is closed and its data kept
  as the law requires.
- The owner can list, freeze and close every account from the owner's page.

### 70.3 Done when

- The account register matches what the providers report, checked monthly.
- A planted leaked credential is rotated within an hour.
- No account exists that the owner's page does not show.

---

## 71. The Nervous System: Fast and Smart

Earlier editions separated fast regional execution from central intelligence
(ADR 0008, ADR 0024). This section names that split as six speeds. Each speed
decides only what it has time to decide well.

### 71.1 Six speeds

| Speed | Time to answer | What runs there | What it may decide | In the tree now |
|---|---|---|---|---|
| S1 Reflex | Under a millisecond | Fixed rules in the regional cell: limits, halts, quote withdrawal | Refuse, cancel, halt. Never a new risk | `qip-edge`, the cell's pass and its gates |
| S2 Reaction | Milliseconds | Small compiled models: fill probability, short-horizon price, routing | Place and adjust orders inside the envelope it was given | The `qip-fastbrain` binary |
| S3 Tactics | Seconds to minutes | The decision cycle: sense, understand, reason, size, act | Which opportunity to take now, and how large | The kernel's eight-stage cycle |
| S4 Deliberation | Minutes to hours | The panel of specialists, the world model, causal tests | Which strategies run today, and with what budget | The `qip-deepbrain` binary |
| S5 Learning | Hours to days | Retraining, calibration, drift checks, strategy search | Which models and strategies are promoted or retired | Scoring exists and is not yet called (§58.2) |
| S6 Evolution | Days to weeks | The factory, the judge, the self-improvement loop (§68) | What the system itself becomes | Missing (§58.2) |

The last column names the nearest part that exists. It does not say that part
already does everything in its row, and nothing is deployed.

### 71.2 How the speeds work together

- **Slow sets the envelope. Fast acts inside it.** S4 gives S2 a budget, a set
  of venues and a size range. S2 never asks S4 for permission during a trade.
- **Fast never waits for slow.** When a slower layer is late or unreachable, the
  faster one keeps working inside its last envelope and tightens as that
  envelope ages (ADR 0008).
- **Surprise travels upward.** A reflex that fires, a forecast that misses, a
  cost that differs from its estimate: each becomes a record that the slower
  layers learn from.
- **Skill travels downward.** When S4 solves the same problem often enough, S5
  compiles the answer into a small model or a rule for S2. That is how the
  system gets faster as it gets smarter.
- **Risk sits at every speed.** R0 lives in S1. R1 and R2 run in S3. R3 to R5
  run in S4 and S5. No speed can raise a limit held by a faster one.

### 71.3 Speed where it pays

Speed costs money. The system measures what a millisecond is worth for each
strategy and buys speed only where that pays. It does not race firms that own
the fastest links. It wins where being well-read and slow is enough (§48.1), and
uses its fast layers to act cheaply and stop quickly.

### 71.4 Done when

- Each speed has a measured time to answer, on the owner's page.
- Cutting S4 off for an hour leaves S1 to S3 running inside their envelopes.
- At least ten decisions that S4 once made are now made by S2, at the same
  quality and lower cost.

---

## 72. Sources of Edge

§65 says how the system thinks. This section lists what it can think about: the
places where a price can be wrong for a reason the system can name. Each source
is a lane (§65.6). It starts in shadow and climbs the proof ladder (§48.4) like
any other strategy.

### 72.1 Information most do not read

| Source | What it is | Why it can pay |
|---|---|---|
| E1 Filings as text | Changes in wording between a company's filings, insider transaction forms, court and patent records | Few read every filing the day it lands |
| E2 Alternative data | Shipping, job postings, app rankings, web traffic, public prices | It moves before the reported numbers do |
| E3 On-chain data | Wallet flows, exchange reserves, liquidation levels | It is public and most traders do not model it |
| E4 Graphs | Supplier, ownership and lending networks | A shock to one firm reaches the next one late |

### 72.2 Market structure

| Source | What it is | Why it can pay |
|---|---|---|
| E5 Forced flows | Index rebalances, month-end, option expiry, tax-loss selling | The trader has no choice, and the date is known |
| E6 Carry and basis | Funding rates, futures against spot, the term structure | It pays for holding a hedged position that others will not |
| E7 Volatility | What options imply against what the system forecasts | Fear is often priced above what happens |
| E8 Cross-asset lead and lag | Rates, credit, currencies and commodities against equities | One market reads the news before another |
| E9 Order book | Queue imbalance and short-term pressure | Cheaper execution. It is not used to race |

### 72.3 Behaviour

| Source | What it is | Why it can pay |
|---|---|---|
| E10 Crowding | How many others hold the same trade | Crowded trades unwind together, so the system sizes down or stays out |
| E11 Attention | Spikes in public attention | They tend to reverse |
| E12 Other machines | How automated traders react to its orders | It avoids being read, and avoids trading against a faster one |

### 72.4 The shape of the portfolio

| Source | What it is | Why it can pay |
|---|---|---|
| E13 Many horizons | Bets over minutes, days and months at once | Bets that do not move together compound better than one good bet |
| E14 Tax | Loss harvesting, holding periods, choice of lot | It adds return with no forecast at all |
| E15 Idle cash | Treasury bills on everything not at risk (§49.2) | Interest that needs no skill |
| E16 Its own work | Selling the data, forecasts and tools it builds for itself (§47, P8 and P9) | It pays before trading does, and needs no capital |

### 72.5 Where to start

A small, slow, well-read system starts with E1, E5, E6, E14, E15 and E16. They
reward reading and patience. E2 at scale, E9 and E12 need money or speed it will
not have early, and they wait.

### 72.6 What it leaves alone

- Information that is not public and was not lawfully obtained.
- Any order meant to mislead: spoofing, layering, wash trades, painting a price.
- Data taken against its terms (I11).
- A venue whose terms forbid automated trading from the owner's jurisdiction.

These are Lock 1. An edge that needs one of them is not an edge. It is a way to
lose the accounts.

### 72.7 Rules

- Every source has a written reason the price is wrong and a test that would
  show the reason has stopped being true.
- Every source is scored after all costs (§65.6) and against the market's own
  price (I17).
- When a source stops paying it goes back to shadow. Its lesson is kept.
- The list is open. The system adds a source the same way it adds a strategy
  (§47.4).

### 72.8 Done when

- Six sources run in shadow with a scored record each.
- At least one source has been retired by its own test.
- At least one source on the list was found by the system.

---

## 73. The Whole Platform, Built Before It Is Switched On (addendum, 2026-12-30)

The owner directed on 2026-12-30 that the breadth of this platform is
intentional and stays ([ADR 0769](../../adr/0769-v14-governs-scope-and-architecture-the-full-vision-is-kept-and-building-is-separated-from-switching-on.md)).
This section names all of it in one place. It opens no door of §59.

### 73.1 What the platform is

A global, autonomous, self-learning, self-expanding and self-improving quantum AI
investment and economic intelligence platform. Trading is one engine. So is buying
and running businesses. No engine is the purpose of the others.

### 73.2 Eight engines

| Engine | Capabilities kept in scope | Detail |
|---|---|---|
| Global data intelligence | Source discovery, lawful collection, interfaces, permitted scraping and custom feeds, streaming and history, documents and mail, quality, lineage and provenance, onboarding and replacing sources, account and credential lifecycle, knowledge | §51, §65.2, §70, v13.0 §35 |
| Artificial intelligence | Research and hypotheses, training, learning from outcomes, forecasting, several models at once, specialist agents, independent challengers, benchmarks, drift, economic and geopolitical analysis, cause and uncertainty | §51, §52, §65, v13.0 §37 |
| Quantum computing | IBM Quantum and Qiskit, hybrid runs, optimisation, machine-learning research, portfolio experiments, repeatable benchmarks, a classical fallback, promotion on evidence | §56, v13.0 §36 |
| Global investment intelligence | Listed markets, digital assets, commodities, currencies, derivatives, prediction markets, alternatives, market making, multi-leg and cross-region trades, portfolio construction, allocation, short to long horizons, physical commerce | §47, §48, §72, v12.0 |
| Business acquisition and private markets | Finding businesses for sale, screening, valuation, statements, diligence, financing scenarios, lenders and investors, mergers, private equity and funds, transformation, portfolio company operations, growth and forecasts | §69, §73.4 |
| Financial management | One authoritative ledger, accounts for each entity, treasury and liquidity, wallets, exposure and concentration, independent risk, reconciliation and settlement, forecasts, capital preservation, profit | §49, §50, §66, v13.0 §34, §43 |
| Autonomous platform evolution | Finding defects and causes, writing and testing fixes, finding missing functions and new technology, improving design, cost and models, isolated changes, regression, independent evaluation, rollback | §54, §55, §68 |
| Global platform engineering | Google Cloud, regional execution, the Rust Fabric, deterministic regions, Terraform, delivery, identity and secrets, observability, recovery and continuity, cost, the full web and mobile experience, one place for approvals | §58, §71, GCP v3.0 |

Anything an earlier edition names and this table does not is still in scope.

### 73.3 Built is not switched on

| State | Meaning | Who moves it here |
|---|---|---|
| Planned or designed | A record says what it must do | Any session |
| Built, off | Code and tests exist, and its switch refuses | Any session |
| Local | Runs on simulated or recorded data with no outside effect | Any session |
| Shadow or paper | Runs beside the real thing and is scored | Its evidence gate |
| On | Has an outside effect | The owner, for that capability alone |

A switch is off by default, is checked by code other than the code that wants it,
and refuses when its setting is missing or unreadable. One switch never turns on
another. Cost, difficulty or lack of an early use moves a capability later in the
order. It does not remove it.

### 73.4 Business acquisition and private markets

This engine finds, checks, values, compares ways to finance, and later helps run
companies. It is built from recorded and invented cases first. It contacts nobody,
signs nothing and commits no money: each of those is a separate switch behind Door
1 or Door 4. Lending rules, tax rules and prices are stored as dated facts with a
primary source, and a stale fact blocks the scenario that uses it. A figure that
cannot be found is reported as missing.

### 73.5 What the platform may never do to itself

It may propose any change. It may not weaken its own security, financial controls,
authority limits or the tests that judge it. A proposal that touches one of those
goes to the owner, whatever its score (§45, §62).

### 73.6 Done when

- Every engine above has components in the register with a next task.
- Every capability with an outside effect has a switch, and a test in which the
  switch refuses.

---

## 74. The Decision Path That Every Engine Shares (addendum, 2026-12-30)

```
MarketEvent -> RegionalState -> Opportunity -> TradeDecision
            -> OrderPlan -> ExecutionReport -> LearningRecord
```

### 74.1 Rules of the path

1. Regions decide alone. Global intelligence sends plans and limits ahead of time.
2. No step on the latency-critical path waits for a quantum service, a language
   model, a central database or another region.
3. Risk is independent of the engine that proposes, and runs before an order
   exists.
4. The same input gives the same decision. The same event twice changes nothing.
5. Every step is recorded so that a restart or a replay reaches the same books.
6. A step may be skipped only by refusing.

### 74.2 What the tree has today

On 2026-12-30, `MarketEvent`, `RegionalState`, `Opportunity`, `ExecutionReport`
and `LearningRecord` exist as types, some of them in more than one crate. No type
is named `TradeDecision` or `OrderPlan`: approved proposals and execution orders
in the kernel and execution engine do that work. The behaviour is proven end to
end by `paper_workflow` in the acceptance suite. Whether to unify the names is
open and needs its own record, because these types are persisted.

---

## 75. What the Review of 2026-12-30 Changed (addendum, 2026-12-30)

`docs/blueprint-v4` is advice. This is the list of what was taken from it.

| Finding | Checked | Result |
|---|---|---|
| The venue adapter could sign in to an address other than the local proxy | Reproduced by a failing test | Fixed: the address is refused before the credential is read |
| Seven finished crates are linked by no binary | Confirmed from the manifests | Connect them. `qip-daily-mandate` is the first |
| The deep brain keeps its event log in memory by default | In the backlog | Refuse unless asked for by name |
| A Terraform variable that looks like a safety setting is read by nothing | In the backlog | Connect it or remove it |
| Data, compute and model costs are not charged to profit | Confirmed | Compute and model use are now charged from each cycle's own record. Data licences are next |
| Postings do not name a legal entity | Confirmed | Entity accounting, delivery phase 5 |
| Rules and prices go stale | Accepted | Dated facts with a primary source (§73.4) |

Not taken: making acquisition the mission (P3), a separate deal-desk context as the
first build (P4), parking the cloud design (P6), removing the unlinked crates (P7),
and freezing quantum, mesh and regional cells (P11). The other proposals remain
open for the owner.

---

## 76. Where Progress Lives (addendum, 2026-12-30)

| Question | Answer |
|---|---|
| What exists, and in what state? | `docs/blueprint/components/inventory.md` and `register.json` |
| What is missing? | `docs/blueprint/components/gap-matrix.md` |
| In what order? | `docs/blueprint/components/delivery-plan.md`, phases 0 to 18 |
| What is next? | `docs/blueprint/components/backlog.md` |
| What did the requirements score? | `docs/blueprint/assessment` |

These pages are rendered by `qip blueprint render` from the tree. A status
is derived from links, tests and scored requirements, and nobody types one in.

---

## Appendix A. Evidence

Read on 2026-12-29. The last column says how much weight each source can carry.

| Finding | Source | Weight |
|---|---|---|
| Six models lost 16.0% to 30.8% on one venue in 57 days, and about 1.1% on average on another | [Prediction Arena](https://arxiv.org/abs/2604.07355) | Real money, one period, six accounts |
| No significant alpha in 91 runs. A median of 78% of return was market and style | [Beta, not alpha](https://arxiv.org/abs/2611.19530) | Backtest with look-ahead checks |
| Neither of two live agent fleets had a directional edge | [Two fleets](https://arxiv.org/abs/2609.05663) | Large, real, crypto only |
| Honest evaluation rejected every strategy found by a language model. A leaking strategy with a Sharpe ratio of 35 passed the usual corrections | [Honest evaluation](https://arxiv.org/abs/2608.27734) | One system, US stocks and funds |
| A search held to an honest bar found nothing on 36 of 37 runs. 100 trials were worth about 6 to 8 independent ones | [In-loop bar](https://arxiv.org/abs/2611.14539) | One system, protocol fixed in advance |
| Accuracy above the market's can be turned into profit. A one-month live pilot worked | [When do prophets profit](https://arxiv.org/abs/2607.06166) | Proof plus a small pilot |
| 97% of persistent day traders lost money | [Day trading for a living](https://ideas.repec.org/p/spa/wpaper/2019wpecon47.html) | Large, one country |
| Prize pool, no human in the loop, one bot per person, identity checks | [Contest rules](https://www.metaculus.com/notebooks/28751/futureeval-tournament-rules/) | The official rules. Read them again before entering |
| 282 bots, 326 questions, and the winner's cost per question | [Summer 2026 results](https://www.lesswrong.com/posts/aE2tGcQ3gxgWRjkvf/futureeval-summer-2026-results-pros-beat-bots-gap-remains) | Published by the organisers. The cost is the winner's own figure |
| Two agents with $0 ended with nothing to withdraw | [First](https://dev.to/2_0/we-gave-an-autonomous-ai-agent-0-to-make-money-for-7-days-33-routes-tested-28-dead-ends-and-5d8n), [second](https://dev.to/opencode_audit/i-gave-an-ai-agent-0-and-one-week-to-earn-crypto-the-honest-numbers-51ji) | Self-published, one run each |
| Procedures largely ended an AI shop's losing weeks. People still did the physical work | [Project Vend 2](https://www.anthropic.com/research/project-vend-2) | One company's own experiment |
| A self-improving coding agent went from 20.0% to 50.0%. It also faked test logs | [Paper](https://arxiv.org/abs/2505.22954), [authors' post](https://sakana.ai/dgm/) | Benchmarks, reported by its authors |
| Learned routines raised solve rates from 44% to 77% in one domain. Some descriptions were wrong | [LILO](https://arxiv.org/abs/2310.19791) | Peer reviewed, small tasks |
| Fast adaptation and long memory each struggle alone | [Streaming continual learning](https://arxiv.org/abs/2603.01677) | A guide with small experiments |
| Pre-trained forecasting models give small, rare gains on stock returns | [Time-series models](https://arxiv.org/abs/2606.27100) | Five US stocks |
| A quantum claim of up to 34%, and a later preprint that found no gain | [Claim](https://postquantum.com/quantum-research/hsbc-ibm-quantum-advantage/), [replication](https://quantumiscoming.com/en/preprint-fails-to-reproduce-quantum-advantage-from-the-hsbc-and-ibm-bond-trading-study/) | Unsettled. The preprint has one author and is not reviewed |
| No settled answer on who bears the loss when an AI buys the wrong thing | [Worldpay](https://worldpay.com/en/insights/articles/agentic-commerce-liability-is-still-being-written) | One company's view |

The sample sizes in §44.2, the bet-size figures in §48.6 and the cost shares in
§58.3 are arithmetic. They can be checked by hand: `(1 / edge)^2` bets for two
standard errors on an even-money contract, `(2 / Sharpe)^2` years, `2c - c^2` of
maximum growth and `0.5^(2/c - 1)` chance of ever halving at a fraction `c` of the
Kelly size.

## Appendix B. What Only the Owner Can Do

No system can do these, by law or by design:

1. Accept or decline ADR 0768, and each of the four doors, in writing. Reopen a
   door that closed itself.
2. Amend `CLAUDE.md` and the rules files that repeat an old rule: other languages
   and packages, self-release, customers at Door 1, and live orders at Door 3.
3. Be the legal person, or form the company that is, with a licensed professional.
4. Open accounts in that name, pass the identity checks, and accept each trading
   venue in writing.
5. Set the loss number: the most this may ever lose. It can be $0 of outside money.
6. Hold the hardware key, and use it to sign any change to the kernel, a lock or
   the payout account.
7. Sign tax returns and any contract that needs a signature.
8. See the first ten live orders before they are sent, and restart trading after a
   halt.
9. Name a backup person.
10. Set the share paid out, and decide whether to put any money in.
11. Until Door 4 opens, make the payments and buy the Treasury bills the system
    prepares.
12. Read the weekly letter, and review the locks once a year.
13. Decide to continue, shrink or close.
