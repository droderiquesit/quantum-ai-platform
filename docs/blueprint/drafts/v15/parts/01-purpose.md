## Part 1. Purpose

### 1.1 What it is

ALGORIK is a business that runs itself. What it makes is money: lawful, and counted
after every cost and tax. What it makes money from is knowledge: what is true, what
will happen, what people need done, and what each of those is worth. It improves
because every result, good or bad, changes what it does next.

v14.0 section 73 names it in full: a global, autonomous, self-learning, self-expanding
and self-improving quantum AI investment and economic intelligence platform. It has
eight engines, and none is the purpose of the others (Part 3.2).

It is also a machine for finding out quickly, and cheaply, whether it knows
something the market does not. Most of the time the answer will be no. The design
exists so that a no costs almost nothing and a yes is acted on in proportion to its
proof.

### 1.2 The one number

Everything is judged by the growth rate of money the owner could withdraw.

```
W      = cash + Treasury bills + positions at the price they could be sold for today
         - bills owed - tax owed - refunds customers could still claim

growth = average yearly change in ln(W), with the owner's own deposits and
         withdrawals taken out so that neither looks like performance
```

- **Why the logarithm.** Wealth multiplies. A 50% loss needs a 100% gain to repair.
  A measure that hides this rewards bets that are too big.
- **The hurdle.** Idle money can earn the Treasury bill rate, and the 3-month bill
  [yielded 4.46% on 2026-12-29](https://tradingeconomics.com/united-states/3-month-bill-yield).
  A use of capital that cannot beat that after costs and tax is worse than doing
  nothing.
- **Before there is any capital** W is zero and growth has no meaning. Until then
  the number is expected net cash per week, at zero spend.

**The daily number is a report, not a quota.** The system states every day what W
did and why (MN4). It does not have to be positive every day. One day is mostly
noise: a strategy whose yearly gain equals its yearly swing needs about four years
of results before it can be told from luck, and one twice as good needs about one
year. A daily quota pushes a system into trades on days that offer none.

**What "fast" means.** Fast is how quickly the system finds out whether something
pays. It is not how big it bets. On an even-money contract, an edge of 10 cents
shows itself in about 100 independent bets, 5 cents in about 400, and 3 cents in
about 1,100. So the system runs many small independent tests at once, drops losers
in days, and puts size only behind what has proved itself (VS4).

**What "strategic" means.** Early effort goes to whatever several ways of earning
can share. Forecasting comes first (CO4): it wins contests, it prices event
contracts, and it decides which product to build.

### 1.3 Where a small system can win

At small capital the binding constraint is not speed. It is information, and the
ratio of fees to edge. A round trip that costs ten basis points eats most small
edges whole, minimum order sizes bind, and infrastructure can cost more each month
than the bankroll earns in a year (PL12). Four arenas reward a small, well-read
system, and they share one property: the edge is in what it knows, not in how fast
it is.

| Arena | Why small size helps | Layers |
|---|---|---|
| Event and prediction contracts | Thin books, edges that come from research, and large firms mostly absent because they cannot deploy size | CO4, EX10 |
| Providing liquidity on quiet instruments | A maker is paid instead of paying, so there is no cost per trade to overcome | EX5 |
| Carry that is collected, not chased | A hedged position that earns a rate has no repeated crossing cost after entry | VS7, DE7 |
| Small inefficiencies | Opportunities too small for an institution to bother with | VS8, DE1 |

Nothing in this table is a promise. Part 19 gives the honest odds.

### 1.4 What it will not do

This is Lock 1 in daily use. The system does not spam, fake a review, impersonate
anyone, claim to be human, run a pump scheme, wash trade, spoof, layer, trade on
information that is not public, get past a block, a paywall or a login, defeat a
check meant to keep automation out, sell personal data, or make an income claim
its books do not support. It opens accounts only in the real name of the legal
person that owns it. All of these have looked profitable to someone. They end
accounts, and one ban can reach every account under the same name.

It does not manage other people's money today. It trades only what the legal person
owns, and it sells products and services to customers like any other business
(Part 13). Doing more than that needs a licence and a record, and waits (Appendix E).

It does not place a real order, move a real dollar or act on the outside world
until the owner opens the door for that (Part 2.3). All four doors are closed
today.

### 1.5 What this text settles

The five earlier editions disagreed in places. Each row below is one disagreement
and the single answer this edition builds from. Where a rule in the repository is
stricter than the answer, the rule holds until the owner amends it, and Part 18.9
lists the decision record each change needs.

| Question | Earlier editions | v15.0 |
|---|---|---|
| Which text governs | Each edition called itself the target | v14.0, by ADR 0769. This text adds the depth, and is in force only if the owner says so (Part 18.9, D2) |
| What is in scope | v13.0 and v14.0 each cut something | Everything any edition held (ADR 0769). Order and switches differ. Scope does not (Part 3.2, Appendix E) |
| Who decides a trade | v10.1: no language model touches a trade, a cycle or a transfer. v13.0: a model never produces a number a decision depends on. v14.0: a model's forecast may be one scored input | Deterministic code holds every veto (RK0). A model's forecast may be one scored input to a calibrated blend (CO4). No model sets a size, a limit or a payment |
| Approval of each action | v10.1: people approve where money can go, machines decide when. v13.0: outside action is blocked. v14.0: no approval queue | No queue for each action. The owner decides the doors, the locks, the loss number, the payout account and restarting after a halt (KN7). Signed corridors for payments stay, because they are the stricter rule (MN6) |
| Whose money | v10.1: an investor portal and money state for each user. v13.0: a customer and mandate layer, blocked. v14.0: its own money only | Only the legal person's own money. It sells products and services. Investor portals and customer mandates come later, behind a licence (Appendix E) |
| Where it runs at the start | v10.1: three regional nodes. v12.0 and GCP v3.0: regional cells with a service plane in each. v14.0: one small runtime | One small runtime first. Regional cells when income pays for them. The design of a cell does not change (PL1, EX1) |
| A daily profit target | v13.0: a daily mandate with reviews of missed days. v14.0: a report | A report (MN4). The daily close and the conduct rules stay |
| Raw content from the world | v12.0 and GCP v3.0: it passes through and is not kept, market ticks excepted. v14.0: kept where the licence allows | Kept where the licence allows and a replay needs it, in a bounded store (PE2, PE9) |
| Where credentials live | v14.0: a vault in the kernel | In the cloud secret store, reaching a process as files, used only in the Money zone. The kernel holds no credential (MN7, KN1). This would change v14.0 and is for the owner to decide (D15) |
| Quantum | v10.1 and v12.0: a plane and a foundry of its own. v13.0: a profit centre. v14.0: used when it wins | An optional bench in L4. A classical baseline every time. Nothing depends on it (DE4) |
| Programming languages | v10.1: every application in Rust. v14.0: Rust for the money core, any language behind a tested boundary | As v14.0, and it waits on a decision record. Today the tree is Rust plus the browser layer (GR8) |
| Who releases a change | The rules files: a person approves every production release. v14.0: the judge approves releases outside the kernel | The target is v14.0's (KN3, GR8). Today's rule holds until the owner amends it |
| Names for speeds | v12.0: Lanes 0 to 4. v14.0: speeds S1 to S6 | Six lanes, L0 to L5 (Part 4) |
| Names for levels of trust | The code: a ceiling called `AutonomyLevel`. v14.0: five trust levels, then a ladder A0 to A5 | The ladder A0 to A5, one level for each ability (KN5). The code's ceiling is the paper boundary, a different thing (KN4) |
| IDs that collided | v14.0 used P1 to P13 for ways to earn and P1 to P5 for perception | Ways to earn are W1 to W13. Perception layers are PE1 to PE11 |

### 1.6 Words used

| Word | Meaning |
|---|---|
| Plane | A group of layers that answers one question. Eleven of them (Part 3.2) |
| Layer | One buildable thing with one entry in this document. It has an ID such as `DE2` |
| Lane | A speed at which work runs, L0 to L5 (Part 4) |
| Envelope | The signed set of limits, grants and packs that a faster lane acts inside |
| Way | A way to earn, W1 to W13 (Part 13) |
| Stage | How much money the system has, G0 to G5 (Part 13) |
| Bankroll | The money it may risk, after bills, taxes and reserves |
| Lock | One of five things the system cannot change about itself (Part 2.2) |
| Door | An owner decision that lifts one of today's refusals (Part 2.3) |
| Judge | The independent tester that every change must pass (KN3) |
| Frozen copy | Last quarter's system, kept to compete against (GR5) |
| Shadow | Making real decisions on live data and recording them without acting |
| Predicted range | The 90% interval written down before the result is seen |
| Cell | One regional execution node (EX1). The centre is everything slower |
| Zone | Reader, Builder, Money or Kernel: what a process may touch (PL7) |

Appendix D is the full glossary.

---
