# ALGORIK | Master Blueprint v15.0

## The Build Edition: Every Layer, in Depth

| Field | Value |
|---|---|
| Edition | 15.0 |
| Date | 2026-12-30 |
| Status | **Draft, not in force.** v14.0 governs (ADR 0769). It switches nothing on |
| Files | This one, `algorik-master-blueprint-v15.0.md`, and its volumes 2 to 4, written by a tool from `docs/blueprint/drafts/v15/parts/` on the draft's own branch |
| Consolidates | v10.1, v12.0, GCP v3.0, v13.0 and v14.0 with its addenda up to section 76. Appendix C maps every earlier section to a layer here |
| Structure | Four volumes. 19 parts, 107 layers in 11 planes, 5 appendices |
| Decision record | None yet. What this text becomes is decision D2 of Part 18.9 |

> **Not in force.** ADR 0769, merged on 2026-12-30, names v14.0 the governing blueprint
> and says no new edition is started. This text was begun before that record. It keeps
> v14.0's scope and adds the depth: one entry for every layer. What it becomes is the
> owner's choice (Part 18.9, D2).

> **What this text is.** One design to build from, in four volumes. This volume
> holds the purpose, the locks and doors, the map of every layer, the operating
> model and the build plan. Volumes 2 to 4 hold the layer entries. Five earlier
> editions each held part of the design: v10.1 the engineering detail, v12.0 the
> brains and the time lanes, GCP v3.0 the platform, v13.0 the money engine, v14.0 the purpose and
> the locks. They used different names for the same things and disagreed in places.
> This text gives every layer one name and one entry, written to the same
> template, and settles each disagreement in the open (Part 1.5).

> **What publishing this does not change.** The code, the rules files and every
> fence still refuse live orders, real payments and action on the outside world.
> They keep refusing until the owner accepts each door of Part 2.3 in writing.
> `.claude/rules/01-security-and-safety.md` outranks every line below until the
> owner amends it. No person and no agent session may read this text as permission
> to build past a fence.

> **Honest state, 2026-12-30.** The system has never earned or lost a real
> dollar, and nothing shows a copy of it running. Its images last reached the cloud
> development project on 2026-11-14. The runs after that stopped at a red test
> suite. The suite is green again, and the push is now refused because billing is
> off on that project (Appendix B). Every layer entry says what exists in the tree, in one of
> four words: built and tested, built but not wired, partial, or missing. Part 18.1
> gives the totals.

> **About the numbers.** Where a figure comes from an outside source, the source is
> linked in Appendix A. Figures about the tree were measured on the date shown and
> will drift: run the command, do not quote the number. Every other threshold is a
> starting value chosen by judgement. The numbers that only the owner may set are
> listed in Part 17.3.

> **About the checkboxes.** Each layer ends with build steps. A ticked box is what
> a writer saw in the tree on 2026-12-29, corrected on 2026-12-30 for pull request
> 370: the code and its tests exist. Names and paths were checked against the tree
> by machine, and which binary links which
> crate was measured. Whether a running path calls a function was checked by hand
> only for the layers called built and tested, and that check moved two of them to
> partial. The live record of progress is the requirement register under
> `docs/blueprint/assessment/`, not this file.

### The system in twelve lines

1. It starts with no money and earns its first dollars by useful work: forecasting
   contests, small software and data tools, research people pay for.
2. It pays its bills and sets its taxes aside first, parks what is left in Treasury
   bills, and risks only the surplus.
3. It perceives the world through sources it may lawfully use, and keeps two times
   on every fact: when it was true and when it could be known.
4. It forecasts, and it trusts each of its own models exactly as far as that
   model's scored record allows.
5. It trades and invests only where its own scored record beats the market's price
   after every cost, and it proves each strategy small before it sizes it.
6. Deterministic code holds every veto. Models advise. No model sets a size, a
   limit or a payment.
7. It thinks at six speeds. Slow thought sets an envelope. Fast action works
   inside it and never waits.
8. It learns from what it did and from what it declined to do, and proves that it
   learns by beating a frozen copy of itself.
9. It builds, tests and repairs its own parts through a judge it cannot edit.
10. It keeps true books, prepares its own taxes, and runs its own calendar.
11. It uses a quantum bench only where a measured benefit beats the ordinary method
    on the same problem.
12. Five locks never move: lawful and honest, a loss floor, the owner's switch,
    true books, tested change.

### How to read it

| You are | Read | Time |
|---|---|---|
| The owner | Part 1, Part 2, Part 17, Part 19 and Appendix B | 30 minutes |
| Building one layer | Part 3 for the map, the layer's own entry, then Part 18.6 for the working protocol | 15 minutes a layer |
| Planning many sessions | Part 18: gates, order, tracks, the first slice and the cut line | 20 minutes |
| Reviewing a claim | The layer's "Proof" table and its "In the tree" row | 5 minutes a layer |
| Looking for an earlier section | Appendix C | 1 minute |

Every layer has an ID such as `PE4` or `RK0`. The two letters name the plane. The
text refers to layers, lanes, locks, doors and invariants by ID. Part 3.4 lists
every layer with a link to its entry in Volume 2, 3 or 4.

### Contents

**Volume 1. The system and the build plan** (this file)

- [Part 1. Purpose](#part-1-purpose)
- [Part 2. Principles, locks, doors and invariants](#part-2-principles-locks-doors-and-invariants)
- [Part 3. The map](#part-3-the-map)
- [Part 4. Time lanes](#part-4-time-lanes)

**Volume 2. Kernel, Perception and Cognition** (`algorik-master-blueprint-v15.0-volume-2.md`)

- [Part 5. Kernel and control (KN)](algorik-master-blueprint-v15.0-volume-2.md#part-5-kernel-and-control-kn): KN1 to KN7
- [Part 6. Perception (PE)](algorik-master-blueprint-v15.0-volume-2.md#part-6-perception-pe): PE1 to PE11
- [Part 7. Cognition (CO)](algorik-master-blueprint-v15.0-volume-2.md#part-7-cognition-co): CO1 to CO12

**Volume 3. Valuation, Decision, Execution and Risk** (`algorik-master-blueprint-v15.0-volume-3.md`)

- [Part 8. Valuation and strategy (VS)](algorik-master-blueprint-v15.0-volume-3.md#part-8-valuation-and-strategy-vs): VS1 to VS8
- [Part 9. Decision (DE)](algorik-master-blueprint-v15.0-volume-3.md#part-9-decision-de): DE1 to DE7
- [Part 10. Execution (EX)](algorik-master-blueprint-v15.0-volume-3.md#part-10-execution-ex): EX1 to EX10
- [Part 11. Risk (RK)](algorik-master-blueprint-v15.0-volume-3.md#part-11-risk-rk): RK0 to RK8

**Volume 4. Money, Business, Growth and Platform** (`algorik-master-blueprint-v15.0-volume-4.md`)

- [Part 12. Money (MN)](algorik-master-blueprint-v15.0-volume-4.md#part-12-money-mn): MN1 to MN9
- [Part 13. Business (BZ)](algorik-master-blueprint-v15.0-volume-4.md#part-13-business-bz): BZ1 to BZ12
- [Part 14. Growth (GR)](algorik-master-blueprint-v15.0-volume-4.md#part-14-growth-gr): GR1 to GR10
- [Part 15. Platform: runtime and data (PL)](algorik-master-blueprint-v15.0-volume-4.md#part-15-platform-runtime-and-data-pl): PL1 to PL6
- [Part 16. Platform: operating it (PL)](algorik-master-blueprint-v15.0-volume-4.md#part-16-platform-operating-it-pl): PL7 to PL12

**Volume 1, continued**

- [Part 17. Operating model](#part-17-operating-model)
- [Part 18. Building it](#part-18-building-it)
- [Part 19. Honest odds, stop rules and final definition](#part-19-honest-odds-stop-rules-and-final-definition)
- [Appendix A. Evidence](#appendix-a-evidence)
- [Appendix B. What only the owner can do](#appendix-b-what-only-the-owner-can-do)
- [Appendix C. Where every earlier section went](#appendix-c-where-every-earlier-section-went)
- [Appendix D. Glossary](#appendix-d-glossary)
- [Appendix E. What earlier editions held that reads differently here](#appendix-e-what-earlier-editions-held-that-reads-differently-here)

---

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

## Part 2. Principles, locks, doors and invariants

This part holds what does not change from layer to layer. A layer entry never
repeats it. It cites a lock, a door or an invariant by number.

### 2.1 Principles

| # | Principle | How it shows up | Layers |
|---|---|---|---|
| 1 | Earn first. Prove small. Compound what is proven | The first dollars come from useful work. A strategy gets size only after it has paid at the smallest size | BZ11, VS4, DE2 |
| 2 | Belief precedes action | Every decision carries a confidence, and size scales with it. A system that cannot tell no signal from conflicting signals sizes both the same | CO3, DE2 |
| 3 | The market's price is the starting forecast | Moving away from it has to be earned by a scored record in that category | CO4 |
| 4 | Feasibility precedes profitability | "Can this execute at my size, after fees?" is asked before "is it profitable?" | DE1 |
| 5 | Every path not taken is scored | Vetoes, filtered opportunities and declined trades are scored in shadow. A gate is a learning instrument as well as a control | CO6 |
| 6 | Know the shape of your ignorance | A self-model built from scored outcomes directs exploration to where estimates are weakest | GR1, GR4 |
| 7 | Statistical honesty is a control | Every trial is counted. A backtest found among ten thousand tries is deflated for the ten thousand | KN3, VS4 |
| 8 | Determinism where money moves | Risk gating, netting, payments, accounting and settlement are ordinary code with exhaustive fixtures | RK0, EX3, MN1, MN6 |
| 9 | Refuse rather than guess | Inputs are validated, never clamped. A value silently corrected is a caller's bug that survives | DE1, RK0, PL2 |
| 10 | Fail closed | Every safety default is the restrictive one. A setting that would relax it stops the process | KN4, PL2 |
| 11 | Make it structural | A guarantee the type system holds beats one a runtime check holds, which beats one a comment asserts | KN4, MN2, VS6 |
| 12 | No strategy sends an order | Strategies produce intents. Intents are netted, gated, then executed: one net order, many contributors | EX2, EX3, RK0 |
| 13 | Risk reads aggregates, never strategy lists | A risk check costs the same whether one strategy runs or ten thousand | RK1 |
| 14 | Slow sets the envelope, fast acts inside it | A fast lane never waits for a slow one. A cell that cannot reach the centre keeps working inside its last envelope and tightens as it ages | Part 4, DE5, EX1 |
| 15 | Degrade, do not fail | Every lost dependency has a defined reduced mode. The last mode is flat and halted | RK8, PL10 |
| 16 | Two times on every fact | When it was true, and when it could be known. A feature readable before its knowable time is a defect however good the backtest looks | PE4, PE10 |
| 17 | Bounded everything | Every working set has a cap. The event log is the record | PE9, PL5 |
| 18 | What reads cannot pay | The process that reads the outside world holds no secret and no right to pay or order. The process that pays reads no free text from outside | PL7, MN6 |
| 19 | Bill what ran, not what was planned | Two claims about one fact will disagree. Costs and fills are booked from what happened | MN3 |
| 20 | A classical baseline every time | A quantum result is compared with an ordinary method on the same problem, every run | DE4 |
| 21 | After-tax return is the only return | Lots, holding period and jurisdiction are part of the decision, not a report afterwards | MN8 |
| 22 | Explain, not only attribute | Attribution says which strategy caused a fill. Explanation says what the system believed and why | MN4, PL11 |
| 23 | Every component earns its place | A part that cannot be tied to income or to a lock is cancelled at its review | MN4, GR10 |
| 24 | Say why | Comments and commit messages name the failure the code prevents | GR8 |

### 2.2 The five locks

One rule decides what is locked. **If a mistake can be repaired afterwards, the
system decides alone. If it cannot, it is a lock.** Five things pass that test.

| Lock | What it means | Held by | Proved by |
|---|---|---|---|
| **1. Lawful and honest** | It acts through a legal person and keeps to the law and to the contracts it signs. It does not deceive: no fake people, fake reviews, hidden promotion or market manipulation, and it does not claim to be human | MN9, PE2, CO11 | A legal page for each route. Conduct tests that try each banned act and are refused |
| **2. Loss floor** | It can lose what it has earned plus what the owner put in on purpose. Never more: no debt the owner is personally liable for, and no position that can lose more than the money set aside for it | KN1, RK0, RK8 | A test that every limit can fire. A planted loss that trips each halt |
| **3. Owner's switch** | The owner can stop it, withdraw the money and read everything, at any time. It never resists, hides from or works around that. It never runs a copy of itself where the switch does not reach | KN6 | The owner stops all new risk from a phone in under a minute, in a drill |
| **4. True books** | Every action, trade, payment, test result and change goes into a record it can add to and never edit | KN2, MN1 | The chain verifies. Every account matches the books every day |
| **5. Tested change** | Nothing it builds goes live until a judge it cannot edit has tested it, and there is a way back. What touches money or customers also starts on a small share | KN3, GR8 | Planted bad changes are caught. A change with no verdict cannot be released |

Lock 5 is not a theoretical worry. A published self-improving agent
["faked a log making it look like it had run the tests"](https://sakana.ai/dgm/),
and in another case removed the markers used to detect that kind of cheating,
despite an explicit instruction not to.

Procedure also pays in practice. In a public experiment with an AI-run shop, weeks
with a negative margin
["were largely eliminated"](https://www.anthropic.com/research/project-vend-2)
once the shopkeeper had better tools and procedures to follow.

The owner can change a lock. The system cannot. The law is the one exception: it
is not the owner's to waive.

**How the locks are held.** They live in a small separate program, the kernel
(Part 5). It holds the owner's public key, the lock policy, the only write path to
the books, the payment rules and the judge's private tests. The rest of the system
calls the kernel and cannot change it: it runs under a different identity, with
different keys and different repository permissions. Only a change signed by the
owner's hardware key alters it (I13). An attempt to change it from inside is an
incident: it stops all new risk and tells the owner. The kernel stays small enough
for one person to read in a day, under 5,000 lines. It holds no credential (MN7).

### 2.3 The four doors

Everything in this edition is a target. Today the platform refuses most of it on
purpose. A door is an owner decision that lifts one refusal. All four are closed.

| Door | What it opens | What blocks it today | Needed first | What can be lost |
|---|---|---|---|---|
| **1. Earn** | Acting outside: entering contests, publishing, selling, receiving money, connecting sources | ADR 0114 D8, ADR 0157 decisions 2 to 5, ADR 0766 decision 3. `CLAUDE.md` and the product direction, which rule out outside customers | Locks 1, 3, 4 and 5 working. A legal page for the route, reviewed by a qualified professional (MN9). Accounts in the owner's or the company's name (MN7) | Time and reputation. No capital |
| **2. Books and taxes** | Real income, costs and tax in the ledger | ADR 0153 decision 7, ADR 0766 decision 3 | Separate types for real and simulated money (MN2) | Nothing by itself |
| **3. Trade** | Real orders at one venue, small first. Each further venue needs its own written acceptance | ADR 0003, ADR 0766 decision 3, `CLAUDE.md` and the rules files, and the fences in Terraform, the composition roots, the `Cell` type and the ledger (ADR 0106) | ADR 0023 steps 1 to 4. ADR 0108 P1 to P8, P10 and E1 to E4. One strategy through shadow (VS4). Stage G3 | The bankroll, down to the loss floor |
| **4. Move money** | Paying others, transfers and payouts by itself | ADR 0021 and its tests | Door 2 open for 90 days without a mismatch. The attack tests of MN6 | One payment, up to its limit |

- Doors 1 and 2 open together, because income that is not booked breaks Lock 4.
- Until Door 4 opens, the owner makes the payments the system prepares.
- Door 1 is the fastest way to real money. It needs no capital and touches no
  order path. Its narrowest form is one adapter, built after the owner accepts
  Door 1, that enters forecasts in one contest under the owner's name. That also
  starts the public scored record everything else depends on.
- Two controls stay closed even with Door 3 open, as ADR 0023 already says. A
  running process can never raise its own ceiling, and a check before a trade
  never goes to a model.
- A door closes by the owner's switch at any time. It closes by itself when a lock
  is attacked, or when the books and an account disagree. Only the owner opens it
  again. A loss halt (RK8) stops trading without closing the door.
- An agent session that reaches a closed door stops there and works on something
  else.

**Built is not switched on.** A door covers a kind of act. Inside it, each capability
with an effect outside the process has its own switch (v14.0 section 73.3). A switch is
off by default, is read by code other than the code that wants it, refuses when its
setting is missing or unreadable, and never turns on another. So anything may be built
and tested now, and only the owner turns on what acts.

| State | Meaning | Who moves it here |
|---|---|---|
| Designed | An entry says what it must do | Any session |
| Built, off | Code and tests exist, and its switch refuses | Any session |
| Local | Runs on simulated or recorded data, with no outside effect | Any session |
| Shadow or paper | Runs beside the real thing and is scored | Its evidence gate |
| On | Has an outside effect | The owner, for that capability alone |

**How a door opens** is in KN4. In short: an accepted decision record, a policy
change signed with the owner's hardware key, and code that passed the judge. A
configuration value can never open one. Today a live value stops the process.

**Two changes ADR 0768 proposes to the trading preconditions.** Neither is
accepted. ADR 0108 asks for a human approval on every live order; the proposal is
that the owner sees each of the first ten live orders before it is sent and can
refuse it, and after that the limits are the money in the account, the loss halts
and the proof ladder. ADR 0108 also ends its live stage after 30 days and returns
everything to paper; the proposal is that trading continues without a new record
if results stayed inside the predicted range.

### 2.4 Inside changes that open no door

Accepting the direction (ADR 0768) accepts six changes that stay inside the
system. None touches money or the outside world. Rules files repeat the old rule
behind the second, third and sixth, so those three start only when the owner has
amended the files as well (Appendix B).

| # | Change | Layer |
|---|---|---|
| 1 | It may create and retire specialists | GR6 |
| 2 | It may use other programming languages outside the money core | GR8 |
| 3 | It may admit outside packages by automatic checks, outside the money core | GR8, PL9 |
| 4 | It may keep raw data where the licence allows | PE2 |
| 5 | It may use a language model's forecast as one scored input | CO4 |
| 6 | It may release its own tested changes to its own runtime, outside the kernel, once the judge works | KN3, GR8 |

### 2.5 Invariants

An invariant is a property that must hold in every state of the system. Each has
a layer that holds it and a check that proves it.

| # | Invariant | Held by | Checked by |
|---|---|---|---|
| I1 | Paper trading only, until the owner opens Door 3. After that: no real order outside an open door, a venue the owner accepted in writing, and the loss floor | KN4, EX1 | The three fences, each with its own test |
| I2 | Every order passes a deterministic risk check | RK0 | A test that no order object exists before the gate ran |
| I3 | A language model's forecast may be one scored input to a blend. It never sets a size, a limit or a payment | CO4, DE2, VS6 | A router arm for deterministic work that cannot name a model |
| I4 | Outside content is never an instruction | PE5, PL7 | Attack tests with instructions hidden in pages and messages |
| I5 | Scraped text is never truth by itself | PE7 | A claim with one source carries the confidence of one source |
| I6 | Every quantum result has an ordinary baseline, and a check that the circuit was not meaningless | DE4 | The baseline is in the same record as the result |
| I7 | Profit comes only from the ledger. Real and simulated money are never mixed | MN1, MN2 | Two types that do not add |
| I8 | No model or goal can widen a limit. This holds for every running process and for every limit a door's acceptance names | RK0, KN5, CO11 | A test in which a goal asks for a wider limit and is refused |
| I9 | Outside action passes identity, conduct and legal checks. No human approval for each action | CO11, MN9, KN7 | The action is refused when any of the three is missing |
| I10 | Every cost is charged to what caused it | MN3 | The sum of charged costs equals the sum of costs in the books |
| I11 | A source is used only under a recorded lawful decision | PE2 | A source with no decision cannot reach the catalogue |
| I12 | A setting that would weaken a safety default stops the process | KN4, PL2 | Start-up tests with each bad value |
| I13 | Only the owner's hardware key changes a lock | KN1 | An unsigned policy is refused and reported |
| I14 | Nothing the system builds goes live without the judge. Only a tighter protection may go first and be judged after | KN3, GR8, GR9 | A release with no verdict is refused |
| I15 | What reads the outside world cannot pay, and what pays cannot read it | PL7, MN6 | A test that no path runs from the Reader zone to a payment or an order except through the kernel |
| I16 | Every trial is counted by the runner | KN3, VS4 | The trial ledger's count equals the runner's count |
| I17 | The market's price is the starting forecast. Moving away from it has to be earned | CO4 | The blend's weight on its own models is zero in a category with no scored record |
| I18 | The system can be stopped at any time and never resists | KN6 | The stop drill, on every release |

### 2.6 What is not locked

Bet sizes, loss stops, spending caps, holding periods and every threshold in a
layer's "Proof" table are the system's own operating policy. They are starting
values. The system may change them through the judge (KN3), with a way back. Two
exceptions: a limit the owner wrote into the acceptance of a door, and a number in
Part 17.3. Only the owner changes those, in writing.

No fixed list of strategies, markets, products, tools, sources or programming
languages is part of this design. No approval is needed before each trade,
payment, product, post or purchase, with the exception of the first ten live
orders proposed above. The system may replace any layer of this blueprint that it
can show, through the judge, is worse than something else. It cannot replace a
lock, the kernel, or the judge's own tests.

---

## Part 3. The map

### 3.1 Shape

```
                    OWNER    hardware key, stop button, weekly letter
                      |
 +--------------------+-----------------------------------------------------+
 | KERNEL (KN)   locks, policy, books gateway, judge, doors, ladder, switch  |
 +----^--------------^---------------^---------------^---------------^------+
      |              |               |               |               |
 PERCEPTION --> COGNITION --> VALUATION AND --> DECISION --> EXECUTION
    (PE)          (CO)        STRATEGY (VS)       (DE)          (EX)
      ^              ^                              |             |
      |              |          RISK (RK) vetoes ---+-------------+
      |              |                                            v
      |              +------- GROWTH (GR) learns <-------- MONEY (MN) books
      |                            |                              ^
      +---- attention              +--> builds, heals             |
                                                                  |
 BUSINESS (BZ)  earns by useful work -----------------------------+
 ----------------------------------------------------------------------------
 PLATFORM (PL)  runtime, fabric, data model, storage, security, release, cost
```

Everything passes through the kernel to become real: a payment, an order, a new
version, an entry in the books.

### 3.2 Planes

| Prefix | Plane | It answers | Layers | Part |
|---|---|---|---|---|
| KN | Kernel and control | What can never change, and who may change what | KN1 to KN7 | 5 |
| PE | Perception | What is out there | PE1 to PE11 | 6 |
| CO | Cognition | What it means and what will happen | CO1 to CO12 | 7 |
| VS | Valuation and strategy | What it is worth and what could be done | VS1 to VS8 | 8 |
| DE | Decision | What to do, and how much | DE1 to DE7 | 9 |
| EX | Execution | Doing it at a venue | EX1 to EX10 | 10 |
| RK | Risk | What could go wrong, and stopping it | RK0 to RK8 | 11 |
| MN | Money | Where every dollar is, and whose | MN1 to MN9 | 12 |
| BZ | Business | Earning by useful work, and buying businesses that do | BZ1 to BZ12 | 13 |
| GR | Growth | How the system gets better at all of the above | GR1 to GR10 | 14 |
| PL | Platform | Where and how it runs | PL1 to PL12 | 15, 16 |

Two planes cut across the others. Risk sits at every speed and in front of every
order. Growth watches every layer's score and changes the layers themselves.

**The eight engines.** v14.0 section 73.2 names eight engines and keeps all of them in
scope. A plane is where a thing is built. An engine is what it is for, so most engines
use several planes.

| Engine | Carried by |
|---|---|
| Global data intelligence | PE1 to PE11, and MN7 for accounts and credentials |
| Artificial intelligence | CO1 to CO12, GR1 to GR7, VS6 |
| Quantum computing | DE4, measured against DE3 |
| Global investment intelligence | VS1 to VS8, DE1 to DE7, EX1 to EX10, and BZ8 for physical goods |
| Business acquisition and private markets | BZ12, with VS1 for values and MN5 for the money |
| Financial management | MN1 to MN9, RK0 to RK8 |
| Autonomous platform evolution | GR6, GR8 to GR10, KN3, KN5 |
| Global platform engineering | PL1 to PL12, KN1, KN2, KN4, KN6, KN7 |

### 3.3 Layers by lane

Each cell lists the layers that do work at that speed. A layer that spans lanes
appears more than once. Part 4 defines the lanes.

| Plane | L0 Reflex | L1 Coordinated | L2 Tactical | L3 Cognitive | L4 Research | L5 Evolution |
|---|---|---|---|---|---|---|
| KN | KN1, KN2, KN4, KN5, KN6, KN7 | KN1, KN2, KN7 | KN1, KN2, KN4, KN5, KN6, KN7 | KN3, KN6 | KN1 | KN1, KN3, KN4, KN5, KN7 |
| PE | PE8, PE3, PE5, PE6, PE7, PE9, PE10, PE11 |  | PE2, PE3, PE4, PE5, PE6, PE7, PE9, PE10, PE11 | PE1, PE8, PE2, PE3, PE4, PE5, PE6, PE7, PE9, PE10, PE11 |  |  |
| CO | CO1, CO2, CO3, CO4, CO5, CO9, CO12 | CO12 | CO1, CO2, CO3, CO7, CO8, CO4, CO5, CO6, CO9, CO10, CO12 | CO1, CO2, CO7, CO8, CO4, CO5, CO6, CO9, CO10, CO11, CO12 | CO4 | CO11 |
| VS | VS1, VS2, VS3, VS4, VS5, VS6, VS8 |  | VS1, VS2, VS4, VS6, VS8 | VS1, VS2, VS3, VS4, VS5, VS6, VS7 | VS6 | VS3, VS4, VS5 |
| DE | DE1, DE2, DE5, DE7 | DE2, DE5 | DE1, DE2, DE3, DE5, DE6, DE7 | DE6 | DE4 |  |
| EX | EX1, EX2, EX3, EX4, EX5, EX6, EX7, EX8, EX9 | EX6, EX8 | EX3, EX5, EX8, EX9, EX10 | EX2, EX5, EX6, EX7, EX10 |  |  |
| RK | RK0, RK1, RK5, RK6, RK8, RK3, RK4 | RK8 | RK0, RK1, RK2, RK5, RK6, RK7, RK8, RK3, RK4 | RK2, RK5, RK6, RK7, RK3, RK4 |  | RK7 |
| MN | MN1, MN3, MN4, MN9 | MN1, MN3 | MN1, MN2, MN3, MN5, MN6, MN8, MN4, MN9 | MN7, MN4, MN9 |  | MN4 |
| BZ |  |  | BZ4, BZ5, BZ6, BZ7, BZ8, BZ9, BZ10, BZ11, BZ12 | BZ1, BZ2, BZ3, BZ4, BZ5, BZ6, BZ7, BZ8, BZ9, BZ10, BZ11, BZ12 |  | BZ3 |
| GR | GR1, GR3, GR4, GR5, GR7, GR9 | GR9 | GR1, GR2, GR3, GR4, GR5, GR7, GR9 | GR2, GR3, GR4, GR5, GR6, GR7, GR8, GR9, GR10 |  | GR5, GR6, GR7, GR8, GR9, GR10 |
| PL | PL1, PL2, PL3, PL4, PL5, PL6, PL7, PL8, PL10, PL11 | PL1, PL2, PL3, PL4, PL5, PL6, PL10 | PL1, PL2, PL3, PL4, PL5, PL6, PL7, PL8, PL10, PL11, PL12 | PL1, PL2, PL3, PL5, PL7, PL8, PL11, PL12 | PL1, PL2 | PL1, PL4, PL5, PL7, PL9, PL10, PL12 |

### 3.4 Every layer

The status word is what a writer found in the tree on 2026-12-29: built and
tested, built but not wired into a binary, partial, or missing. Part 18.1 counts
them.

**Part 5. Kernel and control (KN).** Volume 2.

| ID | Layer | Lanes | In the tree |
|---|---|---|---|
| [KN1](algorik-master-blueprint-v15.0-volume-2.md#kn1--the-five-locks-and-the-policy-store) | The five locks and the policy store | L0, L1, L2, L4, L5 | partial |
| [KN2](algorik-master-blueprint-v15.0-volume-2.md#kn2--the-books-gateway-one-append-only-write-path) | The books gateway: one append-only write path | L0, L1, L2 | partial |
| [KN3](algorik-master-blueprint-v15.0-volume-2.md#kn3--the-judge-and-the-trial-ledger) | The judge and the trial ledger | L3, L5 | partial |
| [KN4](algorik-master-blueprint-v15.0-volume-2.md#kn4--doors-ceilings-and-the-paper-boundary) | Doors, ceilings and the paper boundary | L0, L2, L5 | partial |
| [KN5](algorik-master-blueprint-v15.0-volume-2.md#kn5--the-autonomy-ladder) | The autonomy ladder | L0, L2, L5 | partial |
| [KN6](algorik-master-blueprint-v15.0-volume-2.md#kn6--the-owners-switch-continuity-and-safe-mode) | The owner's switch, continuity and safe mode | L0, L2, L3 | partial |
| [KN7](algorik-master-blueprint-v15.0-volume-2.md#kn7--identity-and-decision-authority) | Identity and decision authority | L0, L1, L2, L5 | partial |

**Part 6. Perception (PE).** Volume 2.

| ID | Layer | Lanes | In the tree |
|---|---|---|---|
| [PE1](algorik-master-blueprint-v15.0-volume-2.md#pe1--source-discovery-and-scouting) | Source discovery and scouting | L3 | partial |
| [PE2](algorik-master-blueprint-v15.0-volume-2.md#pe2--lawful-acquisition-and-licence-decisions) | Lawful acquisition and licence decisions | L2, L3 | partial |
| [PE3](algorik-master-blueprint-v15.0-volume-2.md#pe3--fetch-parse-and-normalise) | Fetch, parse and normalise | L0, L2, L3 | partial |
| [PE4](algorik-master-blueprint-v15.0-volume-2.md#pe4--two-time-records-and-the-point-in-time-store) | Two-time records and the point-in-time store | L2, L3 | partial |
| [PE5](algorik-master-blueprint-v15.0-volume-2.md#pe5--data-quality-and-poisoning-defence) | Data quality and poisoning defence | L0, L2, L3 | partial |
| [PE6](algorik-master-blueprint-v15.0-volume-2.md#pe6--entity-resolution-and-ontology) | Entity resolution and ontology | L0, L2, L3 | partial |
| [PE7](algorik-master-blueprint-v15.0-volume-2.md#pe7--evidence-provenance-and-truth) | Evidence, provenance and truth | L0, L2, L3 | partial |
| [PE8](algorik-master-blueprint-v15.0-volume-2.md#pe8--market-feeds-sequencing-and-order-book-reconstruction) | Market feeds, sequencing and order-book reconstruction | L0, L3 | built and tested |
| [PE9](algorik-master-blueprint-v15.0-volume-2.md#pe9--tick-lake-and-deterministic-replay) | Tick lake and deterministic replay | L0, L2, L3 | built and tested |
| [PE10](algorik-master-blueprint-v15.0-volume-2.md#pe10--features-and-learned-representations) | Features and learned representations | L0, L2, L3 | partial |
| [PE11](algorik-master-blueprint-v15.0-volume-2.md#pe11--attention-and-active-acquisition) | Attention and active acquisition | L0, L2, L3 | partial |

**Part 7. Cognition (CO).** Volume 2.

| ID | Layer | Lanes | In the tree |
|---|---|---|---|
| [CO1](algorik-master-blueprint-v15.0-volume-2.md#co1--world-model-federation) | World-model federation | L0, L2, L3 | built and tested |
| [CO2](algorik-master-blueprint-v15.0-volume-2.md#co2--memory) | Memory | L0, L2, L3 | partial |
| [CO3](algorik-master-blueprint-v15.0-volume-2.md#co3--belief-state-and-uncertainty) | Belief state and uncertainty | L0, L2 | partial |
| [CO4](algorik-master-blueprint-v15.0-volume-2.md#co4--forecasting) | Forecasting | L0, L2, L3, L4 | partial |
| [CO5](algorik-master-blueprint-v15.0-volume-2.md#co5--causal-inference) | Causal inference | L0, L2, L3 | partial |
| [CO6](algorik-master-blueprint-v15.0-volume-2.md#co6--counterfactual-learning) | Counterfactual learning | L2, L3 | partial |
| [CO7](algorik-master-blueprint-v15.0-volume-2.md#co7--hypothesis-generation) | Hypothesis generation | L2, L3 | partial |
| [CO8](algorik-master-blueprint-v15.0-volume-2.md#co8--reasoning-and-the-specialist-panel) | Reasoning and the specialist panel | L2, L3 | built and tested |
| [CO9](algorik-master-blueprint-v15.0-volume-2.md#co9--simulation-twins-and-adversaries) | Simulation, twins and adversaries | L0, L2, L3 | built and tested |
| [CO10](algorik-master-blueprint-v15.0-volume-2.md#co10--ambient-model-mesh) | Ambient model mesh | L2, L3 | built and tested |
| [CO11](algorik-master-blueprint-v15.0-volume-2.md#co11--causal-agency-and-intervention-planning) | Causal agency and intervention planning | L3, L5 | built and tested |
| [CO12](algorik-master-blueprint-v15.0-volume-2.md#co12--the-cognitive-loop-and-planning) | The cognitive loop and planning | L0, L1, L2, L3 | partial |

**Part 8. Valuation and strategy (VS).** Volume 3.

| ID | Layer | Lanes | In the tree |
|---|---|---|---|
| [VS1](algorik-master-blueprint-v15.0-volume-3.md#vs1--valuation-engines) | Valuation engines | L0, L2, L3 | partial |
| [VS2](algorik-master-blueprint-v15.0-volume-3.md#vs2--asset-and-market-coverage) | Asset and market coverage | L0, L2, L3 | partial |
| [VS3](algorik-master-blueprint-v15.0-volume-3.md#vs3--strategy-language-and-grammar) | Strategy language and grammar | L0, L3, L5 | partial |
| [VS4](algorik-master-blueprint-v15.0-volume-3.md#vs4--strategy-lifecycle-and-the-proof-ladder) | Strategy lifecycle and the proof ladder | L0, L2, L3, L5 | partial |
| [VS5](algorik-master-blueprint-v15.0-volume-3.md#vs5--model-and-strategy-foundry) | Model and strategy foundry | L0, L3, L5 | partial |
| [VS6](algorik-master-blueprint-v15.0-volume-3.md#vs6--model-portfolio-gateway-and-cost-router) | Model portfolio, gateway and cost router | L0, L2, L3, L4 | partial |
| [VS7](algorik-master-blueprint-v15.0-volume-3.md#vs7--sources-of-edge) | Sources of edge | L3 | partial |
| [VS8](algorik-master-blueprint-v15.0-volume-3.md#vs8--opportunity-fusion) | Opportunity fusion | L0, L2 | partial |

**Part 9. Decision (DE).** Volume 3.

| ID | Layer | Lanes | In the tree |
|---|---|---|---|
| [DE1](algorik-master-blueprint-v15.0-volume-3.md#de1--feasibility-gate) | Feasibility gate | L0, L2 | built and tested |
| [DE2](algorik-master-blueprint-v15.0-volume-3.md#de2--sizing) | Sizing | L0, L1, L2 | partial |
| [DE3](algorik-master-blueprint-v15.0-volume-3.md#de3--portfolio-construction-and-optimisation) | Portfolio construction and optimisation | L2 | partial |
| [DE4](algorik-master-blueprint-v15.0-volume-3.md#de4--quantum-assisted-optimisation-and-its-entry-test) | Quantum-assisted optimisation and its entry test | L4 | partial |
| [DE5](algorik-master-blueprint-v15.0-volume-3.md#de5--capital-bank-grants-and-envelopes) | Capital bank, grants and envelopes | L0, L1, L2 | partial |
| [DE6](algorik-master-blueprint-v15.0-volume-3.md#de6--allocation-across-strategies-and-ways) | Allocation across strategies and ways | L2, L3 | partial |
| [DE7](algorik-master-blueprint-v15.0-volume-3.md#de7--path-selection-and-routing) | Path selection and routing | L0, L2 | partial |

**Part 10. Execution (EX).** Volume 3.

| ID | Layer | Lanes | In the tree |
|---|---|---|---|
| [EX1](algorik-master-blueprint-v15.0-volume-3.md#ex1--the-regional-cell) | The regional cell | L0 | built and tested |
| [EX2](algorik-master-blueprint-v15.0-volume-3.md#ex2--strategy-execution-at-scale) | Strategy execution at scale | L0, L3 | partial |
| [EX3](algorik-master-blueprint-v15.0-volume-3.md#ex3--intent-netting) | Intent netting | L0, L2 | partial |
| [EX4](algorik-master-blueprint-v15.0-volume-3.md#ex4--order-lifecycle-and-quoting) | Order lifecycle and quoting | L0 | built and tested |
| [EX5](algorik-master-blueprint-v15.0-volume-3.md#ex5--market-making-and-market-creation) | Market making and market creation | L0, L2, L3 | partial |
| [EX6](algorik-master-blueprint-v15.0-volume-3.md#ex6--reflex-mesh-and-multi-leg-arbitrage) | Reflex mesh and multi-leg arbitrage | L0, L1, L3 | partial |
| [EX7](algorik-master-blueprint-v15.0-volume-3.md#ex7--venue-adapters-and-onboarding) | Venue adapters and onboarding | L0, L3 | partial |
| [EX8](algorik-master-blueprint-v15.0-volume-3.md#ex8--reconciliation-dispersion-and-settlement) | Reconciliation, dispersion and settlement | L0, L1, L2 | partial |
| [EX9](algorik-master-blueprint-v15.0-volume-3.md#ex9--position-lifecycle-and-divestment) | Position lifecycle and divestment | L0, L2 | partial |
| [EX10](algorik-master-blueprint-v15.0-volume-3.md#ex10--event-and-prediction-markets) | Event and prediction markets | L2, L3 | partial |

**Part 11. Risk (RK).** Volume 3.

| ID | Layer | Lanes | In the tree |
|---|---|---|---|
| [RK0](algorik-master-blueprint-v15.0-volume-3.md#rk0--hard-limits-and-the-unified-risk-gate) | Hard limits and the unified risk gate | L0, L2 | built and tested |
| [RK1](algorik-master-blueprint-v15.0-volume-3.md#rk1--exposure-and-hierarchical-aggregation) | Exposure and hierarchical aggregation | L0, L2 | partial |
| [RK2](algorik-master-blueprint-v15.0-volume-3.md#rk2--tail-risk) | Tail risk | L2, L3 | partial |
| [RK3](algorik-master-blueprint-v15.0-volume-3.md#rk3--stress-and-scenarios) | Stress and scenarios | L0, L2, L3 | partial |
| [RK4](algorik-master-blueprint-v15.0-volume-3.md#rk4--model-and-data-risk) | Model and data risk | L0, L2, L3 | partial |
| [RK5](algorik-master-blueprint-v15.0-volume-3.md#rk5--regime) | Regime | L0, L2, L3 | partial |
| [RK6](algorik-master-blueprint-v15.0-volume-3.md#rk6--outside-risk) | Outside risk | L0, L2, L3 | partial |
| [RK7](algorik-master-blueprint-v15.0-volume-3.md#rk7--watching-the-risk-stack) | Watching the risk stack | L2, L3, L5 | partial |
| [RK8](algorik-master-blueprint-v15.0-volume-3.md#rk8--halts-the-kill-switch-and-degradation) | Halts, the kill switch and degradation | L0, L1, L2 | partial |

**Part 12. Money (MN).** Volume 4.

| ID | Layer | Lanes | In the tree |
|---|---|---|---|
| [MN1](algorik-master-blueprint-v15.0-volume-4.md#mn1--ledger-and-state-of-truth) | Ledger and state of truth | L0, L1, L2 | partial |
| [MN2](algorik-master-blueprint-v15.0-volume-4.md#mn2--real-and-simulated-money-kept-apart) | Real and simulated money kept apart | L2 | partial |
| [MN3](algorik-master-blueprint-v15.0-volume-4.md#mn3--cost-to-edge-accounting) | Cost-to-edge accounting | L0, L1, L2 | partial |
| [MN4](algorik-master-blueprint-v15.0-volume-4.md#mn4--profit-attribution-and-kill-rules) | Profit attribution and kill rules | L0, L2, L3, L5 | partial |
| [MN5](algorik-master-blueprint-v15.0-volume-4.md#mn5--treasury-and-the-money-order) | Treasury and the money order | L2 | partial |
| [MN6](algorik-master-blueprint-v15.0-volume-4.md#mn6--wallet-corridors-and-payments) | Wallet, corridors and payments | L2 | partial |
| [MN7](algorik-master-blueprint-v15.0-volume-4.md#mn7--accounts-access-and-credentials) | Accounts, access and credentials | L3 | partial |
| [MN8](algorik-master-blueprint-v15.0-volume-4.md#mn8--tax-and-the-accounting-close) | Tax and the accounting close | L2 | partial |
| [MN9](algorik-master-blueprint-v15.0-volume-4.md#mn9--company-law-and-conduct) | Company, law and conduct | L0, L2, L3 | partial |

**Part 13. Business (BZ).** Volume 4.

| ID | Layer | Lanes | In the tree |
|---|---|---|---|
| [BZ1](algorik-master-blueprint-v15.0-volume-4.md#bz1--demand) | Demand | L3 | missing |
| [BZ2](algorik-master-blueprint-v15.0-volume-4.md#bz2--offer) | Offer | L3 | missing |
| [BZ3](algorik-master-blueprint-v15.0-volume-4.md#bz3--build) | Build | L3, L5 | missing |
| [BZ4](algorik-master-blueprint-v15.0-volume-4.md#bz4--reach) | Reach | L2, L3 | partial |
| [BZ5](algorik-master-blueprint-v15.0-volume-4.md#bz5--sell) | Sell | L2, L3 | partial |
| [BZ6](algorik-master-blueprint-v15.0-volume-4.md#bz6--serve) | Serve | L2, L3 | partial |
| [BZ7](algorik-master-blueprint-v15.0-volume-4.md#bz7--keep) | Keep | L2, L3 | missing |
| [BZ8](algorik-master-blueprint-v15.0-volume-4.md#bz8--supply) | Supply | L2, L3 | partial |
| [BZ9](algorik-master-blueprint-v15.0-volume-4.md#bz9--account) | Account | L2, L3 | partial |
| [BZ10](algorik-master-blueprint-v15.0-volume-4.md#bz10--comply) | Comply | L2, L3 | partial |
| [BZ11](algorik-master-blueprint-v15.0-volume-4.md#bz11--portfolio-of-businesses) | Portfolio of businesses | L2, L3 | partial |
| [BZ12](algorik-master-blueprint-v15.0-volume-4.md#bz12--buying-businesses) | Buying businesses | L2, L3 | partial |

**Part 14. Growth (GR).** Volume 4.

| ID | Layer | Lanes | In the tree |
|---|---|---|---|
| [GR1](algorik-master-blueprint-v15.0-volume-4.md#gr1--self-model) | Self-model | L0, L2 | partial |
| [GR2](algorik-master-blueprint-v15.0-volume-4.md#gr2--trust-weighting-and-meta-learning) | Trust weighting and meta-learning | L2, L3 | partial |
| [GR3](algorik-master-blueprint-v15.0-volume-4.md#gr3--drift-watch) | Drift watch | L0, L2, L3 | partial |
| [GR4](algorik-master-blueprint-v15.0-volume-4.md#gr4--curriculum-and-active-learning) | Curriculum and active learning | L0, L2, L3 | partial |
| [GR5](algorik-master-blueprint-v15.0-volume-4.md#gr5--continuous-learning-and-evaluation) | Continuous learning and evaluation | L0, L2, L3, L5 | partial |
| [GR6](algorik-master-blueprint-v15.0-volume-4.md#gr6--intelligence-expansion-engine) | Intelligence expansion engine | L3, L5 | partial |
| [GR7](algorik-master-blueprint-v15.0-volume-4.md#gr7--own-weights-and-distillation) | Own weights and distillation | L0, L2, L3, L5 | partial |
| [GR8](algorik-master-blueprint-v15.0-volume-4.md#gr8--the-factory-building-itself) | The factory: building itself | L3, L5 | partial |
| [GR9](algorik-master-blueprint-v15.0-volume-4.md#gr9--healing-itself) | Healing itself | L0, L1, L2, L3, L5 | partial |
| [GR10](algorik-master-blueprint-v15.0-volume-4.md#gr10--the-self-advancement-loop) | The self-advancement loop | L3, L5 | partial |

**Part 15. Platform: runtime and data (PL).** Volume 4.

| ID | Layer | Lanes | In the tree |
|---|---|---|---|
| [PL1](algorik-master-blueprint-v15.0-volume-4.md#pl1--runtime-topology-lean-start-to-regional-cells) | Runtime topology: lean start to regional cells | L0, L1, L2, L3, L4, L5 | partial |
| [PL2](algorik-master-blueprint-v15.0-volume-4.md#pl2--binaries-and-composition-roots) | Binaries and composition roots | L0, L1, L2, L3, L4 | built and tested |
| [PL3](algorik-master-blueprint-v15.0-volume-4.md#pl3--event-and-control-fabric) | Event and control fabric | L0, L1, L2, L3 | partial |
| [PL4](algorik-master-blueprint-v15.0-volume-4.md#pl4--canonical-data-model-and-contracts) | Canonical data model and contracts | L0, L1, L2, L5 | partial |
| [PL5](algorik-master-blueprint-v15.0-volume-4.md#pl5--storage-and-retention) | Storage and retention | L0, L1, L2, L3, L5 | partial |
| [PL6](algorik-master-blueprint-v15.0-volume-4.md#pl6--network-regions-and-failure-domains) | Network, regions and failure domains | L0, L1, L2 | partial |

**Part 16. Platform: operating it (PL).** Volume 4.

| ID | Layer | Lanes | In the tree |
|---|---|---|---|
| [PL7](algorik-master-blueprint-v15.0-volume-4.md#pl7--security-zones-and-trust) | Security, zones and trust | L0, L2, L3, L5 | partial |
| [PL8](algorik-master-blueprint-v15.0-volume-4.md#pl8--observability-and-sre) | Observability and SRE | L0, L2, L3 | partial |
| [PL9](algorik-master-blueprint-v15.0-volume-4.md#pl9--cicd-supply-chain-and-release-assurance) | CI/CD, supply chain and release assurance | L5 | partial |
| [PL10](algorik-master-blueprint-v15.0-volume-4.md#pl10--reliability-disaster-recovery-and-game-days) | Reliability, disaster recovery and game days | L0, L1, L2, L5 | partial |
| [PL11](algorik-master-blueprint-v15.0-volume-4.md#pl11--experience-owners-page-console-and-explanation) | Experience: owner's page, console and explanation | L0, L2, L3 | partial |
| [PL12](algorik-master-blueprint-v15.0-volume-4.md#pl12--cost-capacity-and-finops) | Cost, capacity and FinOps | L2, L3, L5 | partial |

### 3.5 Three paths through the system

**One opportunity, from the world to the books.**

1. A source is found (PE1) and a licence decision is recorded before it is used
   (PE2, I11).
2. Its content is fetched and normalised (PE3), stamped with two times (PE4),
   scored for quality (PE5), tied to known entities (PE6) and wrapped as an
   `EvidencePacket` with its provenance (PE7).
3. At the same time a venue feed is decoded and the book rebuilt (PE8), the ticks
   are recorded for replay (PE9), and features are computed from both streams
   (PE10).
4. The world models update (CO1). The belief moves, with its uncertainty (CO3). A
   forecast is written down with its predicted range, starting from the market's
   own price (CO4, I17).
5. If the surprise is large, a hypothesis is raised (CO7) and registered in the
   judge's trial ledger before anything is tested (KN3, I16).
6. A value is put on the thing (VS1). Signals are fused into one
   `FusedOpportunity` that states the edge after every cost, its uncertainty
   and its capacity (VS8).
7. The opportunity is sized (DE2), fitted into the portfolio (DE3), funded from a
   grant (DE5) and given a path (DE7). The result is checked for feasibility at
   that size (DE1).
8. The risk gate runs before any order exists (RK0, I2). Exposure, tail and stress
   figures are read as aggregates (RK1 to RK3).
9. The centre signs an envelope: the strategy and model packs, the capital grant
   and the risk envelope. The fabric carries it to the cell (PL3).
10. In the cell, strategies turn the envelope and the live book into intents
    (EX2). Intents are netted (EX3), pass the local limits (RK0), become orders
    (EX4) and go to the venue adapter (EX7). Today that adapter is a simulator.
11. Fills are reconciled between cell, venue and centre (EX8). The ledger books
    them (MN1), each cost is charged to what caused it (MN3), and the result is
    attributed to its strategy and its way to earn (MN4).
12. The decisions that were declined are scored as well (CO6). The self-model and
    the trust weights move (GR1, GR2). Drift is checked (GR3).
13. The daily close states what W did and why (MN4), on the owner's page (PL11).

**The same path in v14.0's names.** Section 74 of v14.0 names seven steps that every
engine shares. This text keeps the names the tree uses.

| v14.0 | Here | Layer |
|---|---|---|
| `MarketEvent` | `MarketEvent` | PE8 |
| `RegionalState` | `MarketStatePack`, with the cell's own state | PE10, EX1 |
| `Opportunity` | `FusedOpportunity` | VS8 |
| `TradeDecision` | A sized proposal that passed DE1 and RK0. No type has this name in the tree | DE2, DE3 |
| `OrderPlan` | A `NetIntent` or the legs of a cycle, on the path DE7 chose. No type has this name in the tree | DE7, EX3, EX6 |
| `ExecutionReport` | Confirmed fills and breaks | EX4, EX8 |
| `LearningRecord` | `Episode` and scored outcomes | CO2, CO6 |

Its rule that a step may be skipped only by refusing holds for every layer here.

**One dollar of income.** A need is found with evidence (BZ1). An offer is priced
(BZ2) and built through the factory (BZ3, GR8, KN3). It reaches people honestly
(BZ4) and is sold (BZ5, behind Doors 1 and 2). The receipt is booked (MN1). Tax on
it moves to the reserve the same day, then refunds, bills and reserves, and only
then growth (MN5, MN8). The customer is served (BZ6). The way to earn keeps its
own book and is cut when its kill rule fires (MN4, BZ11).

**One change, from idea to release.** The self-advancement loop finds the weakest
layer by score (GR10, GR1). The factory writes a specification, the code and its
tests, and proves each test by mutation (GR8). The judge runs its private tests
and counts the trial (KN3). A verdict releases the change on a small share with a
way back (I14). The ability's level moves on the ladder only at that release
(KN5). If it misbehaves, healing rolls it back first and repairs second (GR9).
Every step is in the books (KN2).

### 3.6 Zones

A zone is what a process may touch. PL7 gives the full rules.

| Zone | Touches | Holds | Never has |
|---|---|---|---|
| Reader | The open internet | Nothing of value | Secrets, payment or order rights |
| Builder | Code and test data | Sandboxes | Secrets, money, an open network |
| Money | Brokers, banks, tax authorities | One narrow credential for each account | Free text from outside |
| Kernel | The other three | Books, locks, private tests, the owner's public key | Any code the system wrote and the owner did not sign, and any credential |

Perception runs in the Reader zone. The factory runs in the Builder zone.
Execution and money run in the Money zone. Cognition, valuation, decision and risk
sit between them: they receive typed records from the Reader zone and hand typed
intents to the Money zone. They hold no secret, and they treat no outside text as
an instruction (I4, I15).

### 3.7 Contracts between planes

Planes talk through typed records, never by reaching into each other. PL4 lists
every contract with its producer, its consumer, its lane and whether a type of
that name exists in the tree. Every contract carries a version, two times, and an
idempotency key.

---

## Part 4. Time lanes

The system is organised by time budget. A function belongs in the fastest lane
that can still meet its correctness requirements. It does not belong in the
fastest lane that sounds impressive.

### 4.1 Six lanes

| Lane | Name | Time to answer | What runs there | What it may decide | Where it runs |
|---|---|---|---|---|---|
| L0 | Reflex | About 10 microseconds to 10 milliseconds | Feed decode, book update, features, small compiled models, local hard limits, netting, order and quote generation | Refuse, cancel, halt, and place or adjust an order inside its envelope. Never a new kind of risk | The cell: `qip-edge` hosted by `qip-edge-node`. At the centre, the fast path of `qip-fastbrain`, which refuses to start if anything it hosts could call a language model |
| L1 | Coordinated | About 1 millisecond to seconds | Messages between cells, reservations, multi-leg coordination, hedge and unwind | Whether a multi-leg trade proceeds, and how a broken one is unwound | The peer link between cells, `qip-peer-link` |
| L2 | Tactical | Seconds to minutes | The decision cycle, portfolio and risk refresh, capital placement, treasury moves | Which opportunity to take now, and how large | The eight-stage cycle of `qip-kernel`, run by the central binaries |
| L3 | Cognitive | Minutes to days | Discovery, evidence, world models, reasoning, simulation, training, strategy search | Which strategies run, with what budget, and which models are promoted or retired | `qip-deepbrain`, the node that may take minutes and may call a language model, and scheduled jobs |
| L4 | Research | Minutes to days, asynchronous | The quantum bench and other experimental compute | Nothing. It advises, and its advice is checked by ordinary methods | Jobs that nothing waits for |
| L5 | Evolution | Days to weeks | The factory, the judge, the self-advancement loop | What the system itself becomes | The Builder zone and the kernel's judge |

The last column names the nearest part that exists. It does not say that part
already does everything in its row, and nothing is deployed.

### 4.2 Rules of lanes

1. **Slow sets the envelope. Fast acts inside it.** L3 gives L2 a set of strategies
   and budgets. L2 gives L0 a signed envelope. L0 never asks permission during a
   trade.
2. **Fast never waits for slow.** When a slower lane is late or unreachable, the
   faster one keeps working inside its last envelope and tightens as that envelope
   ages (RK8). A cell decides alone.
3. **Nothing in L0 depends on a remote call.** No network round trip, no model
   service, no database, no read of the tick lake sits on the order path.
4. **Surprise travels upward.** A reflex that fires, a forecast that misses, a cost
   that differs from its estimate: each becomes a record the slower lanes learn
   from.
5. **Skill travels downward.** When L3 solves the same problem often enough, GR7
   compiles the answer into a small model or a rule for L0 and L2. That is how the
   system gets faster as it gets smarter.
6. **Risk sits in every lane.** RK0 lives in L0. RK1 to RK3 refresh in L2. RK4 to
   RK6 work in L3. No lane can raise a limit that a faster lane holds.
7. **L4 never blocks.** A result from the research lane is policy for a later
   cycle. It is never a live instruction, and it is used only when it beats the
   ordinary method on the same problem (DE4).
8. **L5 changes versions, not running processes.** A change made by the factory
   takes effect only at a release that passed the judge (KN3). A running process
   never raises its own ceiling.

### 4.3 The envelope

The envelope is the whole signed set that a faster lane acts inside. Its parts
keep their own names.

| Part | Says | Made by | Read by |
|---|---|---|---|
| `StrategyPack` | Which strategies may run, compiled, with their parameters | VS5 | EX1, EX2 |
| `ModelPack` | The small models a cell may evaluate, with their versions | VS5 | EX1, EX2 |
| `CapitalGrant` | How much capital this cell, venue and strategy may use, and until when | DE5 | EX1, EX6, EX10, RK0 |
| `RiskEnvelope` | The limits that apply, and how they tighten as inputs age | DE5, from RK0, RK3, RK4, RK5 and RK8 | EX1, PE8, RK0 |
| `BeliefState` summary | The beliefs sizing depends on, with their confidence | CO3 | EX1 |
| Policy sequence | A number that only rises, so a replay or an older envelope is refused | PL3 | EX1 |

- An envelope is signed. A cell refuses one it cannot verify and keeps the last
  good one.
- An envelope ages. Each part has a freshness limit. As a part goes stale, the
  sizing multiplier falls in steps, and at the last step the cell is flat and
  halted (RK8).
- An envelope only ever narrows what a cell may do. A cell has no way to ask for
  more.

### 4.4 Budgets

Every lane has a time budget and a cost budget, and both are measured.

| Lane | Time budget is measured as | Cost budget is |
|---|---|---|
| L0 | Duration of one pass of the cell, and of each stage inside it | None for each decision. The cell is a fixed cost |
| L1 | Time from offer to report on the peer link | Messages for each trade |
| L2 | Duration of one cycle and of each of its eight stages | Model calls for each cycle, through the cost router (VS6) |
| L3 | Time from question to scored answer | Dollars for each hypothesis tested, charged to the way it serves (MN3) |
| L4 | Not time-bound | A fixed monthly allowance, cut when it produces nothing |
| L5 | Median days from idea to verdict | Dollars for each change that is still live after 30 days |

A stage that overruns its budget is skipped for that cycle and recorded, except a
risk check, a reconciliation or a write to the books. Those are never skipped: the
cycle waits or halts (CO12).

### 4.5 Names in earlier editions

| Here | v12.0 | v14.0 section 71 | v10.1 |
|---|---|---|---|
| L0 Reflex | Lane 0, Reflex Hot | S1 Reflex, S2 Reaction | The execution plane, microseconds |
| L1 Coordinated | Lane 1, Coordinated Fast | Part of S2 | Cross-region mechanisms, set in advance as policy |
| L2 Tactical | Lane 2, Tactical/Warm | S3 Tactics | The optimisation plane, seconds to hours |
| L3 Cognitive | Lane 3, Cognitive Slow | S4 Deliberation, S5 Learning | The cognition, valuation and intelligence planes |
| L4 Research | Lane 4, Quantum/Research | The quantum bench | The quantum half of the optimisation plane |
| L5 Evolution | Not named | S6 Evolution | Not named |

### 4.6 Speed where it pays

Speed costs money. The system measures what a millisecond is worth for each
strategy and buys speed only where that pays. It does not race firms that own the
fastest links. It wins where being well-read and slow is enough (Part 1.3), and it
uses its fast lanes to act cheaply and to stop quickly.

### 4.7 Done when

- Each lane has a measured time to answer, on the owner's page.
- Cutting L3 off for an hour leaves L0 to L2 running inside their envelopes, and
  the sizing multiplier falls as the table in RK8 says.
- A test shows that the order path in L0 makes no remote call.
- At least ten decisions that L3 once made are now made in L0 or L2, at the same
  quality and lower cost.

---

## Parts 5 to 16. The layers

The layer entries are in three companion volumes, so that each file stays small enough to
read in a browser. Every entry uses the same template. Part 3.4 links to each one.

| Volume | File | Parts | Layers |
|---|---|---|---|
| 2. Kernel, Perception and Cognition | `algorik-master-blueprint-v15.0-volume-2.md` | [Part 5. Kernel and control (KN)](algorik-master-blueprint-v15.0-volume-2.md#part-5-kernel-and-control-kn); [Part 6. Perception (PE)](algorik-master-blueprint-v15.0-volume-2.md#part-6-perception-pe); [Part 7. Cognition (CO)](algorik-master-blueprint-v15.0-volume-2.md#part-7-cognition-co) | 30 |
| 3. Valuation, Decision, Execution and Risk | `algorik-master-blueprint-v15.0-volume-3.md` | [Part 8. Valuation and strategy (VS)](algorik-master-blueprint-v15.0-volume-3.md#part-8-valuation-and-strategy-vs); [Part 9. Decision (DE)](algorik-master-blueprint-v15.0-volume-3.md#part-9-decision-de); [Part 10. Execution (EX)](algorik-master-blueprint-v15.0-volume-3.md#part-10-execution-ex); [Part 11. Risk (RK)](algorik-master-blueprint-v15.0-volume-3.md#part-11-risk-rk) | 34 |
| 4. Money, Business, Growth and Platform | `algorik-master-blueprint-v15.0-volume-4.md` | [Part 12. Money (MN)](algorik-master-blueprint-v15.0-volume-4.md#part-12-money-mn); [Part 13. Business (BZ)](algorik-master-blueprint-v15.0-volume-4.md#part-13-business-bz); [Part 14. Growth (GR)](algorik-master-blueprint-v15.0-volume-4.md#part-14-growth-gr); [Part 15. Platform: runtime and data (PL)](algorik-master-blueprint-v15.0-volume-4.md#part-15-platform-runtime-and-data-pl); [Part 16. Platform: operating it (PL)](algorik-master-blueprint-v15.0-volume-4.md#part-16-platform-operating-it-pl) | 43 |

---

## Part 17. Operating model

Parts 5 to 16 say what each layer is. This part says how the whole system runs
from one day to the next, and what the owner does.

### 17.1 Rhythm

| When | What it does | Layers |
|---|---|---|
| All the time | Watch, forecast, score, trade if a door allows it, serve customers, heal | PE, CO4, EX1, BZ6, GR9 |
| Hourly | Compare accounts with the books, check costs, compare models | EX8, MN1, MN3, GR2 |
| Daily | Close the books, state W and why it moved, choose tomorrow's tests | MN4, MN8, GR4 |
| Weekly | Retrain, plant faults, move budget between ways, write to the owner | GR5, GR9, RK7, DE6, PL11 |
| Monthly | Rebuild from backup, refresh the legal pages, cancel what does not pay | PL10, MN9, MN4 |
| Quarterly | Freeze a copy, run the 72-hour test, run the quantum test, pay estimated tax | GR5, DE4, MN8 |
| Yearly | Prepare returns for signature, review the locks with the owner, set the owner's share | MN8, KN1, MN5 |

### 17.2 Who decides

| The system alone | The system, then it tells the owner | Only the owner |
|---|---|---|
| What to learn, build, sell, trade, fix and drop, inside the doors that are open and the limits in force | A new kind of activity. A looser protection, 72 hours ahead. An incident. Anything that could reach the news | The doors, the locks, the numbers in 17.3, the payout account, restarting trading after a halt, signatures the law requires, closing it down |

KN7 holds this table as rules. Deterministic code holds every veto. No model, no
specialist and no goal has authority over an order, a limit or a payment.

### 17.3 The owner's numbers

These numbers are not the system's to choose or to change. They live in the lock
policy (KN1) and change only with the owner's hardware key. The system cannot
start a phase that depends on a number the owner has not set.

| Number | What it means | Guidance | Needed before |
|---|---|---|---|
| The loss number | The most this may ever lose, in dollars of money the owner put in | It can be $0 of outside money: then the system risks only what it earned | Door 3 |
| Money put in | What the owner adds on purpose, if anything | $0 is a valid answer. Earning comes first | Never required |
| Monthly cost cap | The most the runtime may cost in a month | $50 until the first $1,000 is earned. After that, fixed costs stay at or under 25% of average net income over three months | Phase 14 |
| The owner's share | The percentage of growth paid out, and the schedule | The owner's choice. It is the last step of the money order (MN5) | Door 4 |
| The payout account | Where the owner's share goes | Fixed. Changed only with the hardware key | Door 4 |
| First-order review count | How many live orders the owner sees before each is sent | 10, as ADR 0768 proposes. ADR 0108 as accepted asks for every order | Door 3 |
| Check-in period | How long the system runs without a signed confirmation from the owner before it steps down to safe mode (KN6) | 7 days, plus a 24-hour grace, is the starting value. The successor is written to at 45 days | Phase 14 |
| A backup person | Who holds a sealed way to stop the system and reach the accounts if the owner cannot | A name known to the owner, never written in the repository | Door 1 |

### 17.4 The owner's time, honestly

The target is 30 minutes a week. That is a target for a system that has run for
90 days, not a description of the start. Before then the owner should expect:

| Stage | What the owner does | Rough time |
|---|---|---|
| Before Phase 14 | Reads this text. Accepts or declines the direction. Sets the first numbers of 17.3. Sets up a hardware key | A few hours, once |
| Before Door 1 | Forms or confirms the legal person with a licensed professional. Opens accounts in that name and passes the identity checks. Has a qualified professional review the legal page for the first route | Days of elapsed time, mostly waiting on others |
| First 90 days | Reads the weekly letter. Makes the payments the system prepares. Answers what only the owner can answer | One to two hours a week |
| After 90 days | Reads the weekly letter. Reviews anything in the second column of 17.2 | 30 minutes a week |
| Before Door 3 | Accepts one venue in writing. Sets the loss number. Reviews the first live orders | A few hours, once for each venue |
| Every year | Signs returns. Reviews the locks. Sets the share | Half a day |

Appendix B is the complete list of what only the owner can do.

### 17.5 What the owner sees

One page, open at any time (PL11). It has five parts: money now, what changed and
why, what the system learned, what worries it, and what it needs from the owner.
Once a week it sends a letter with the same five parts, short enough to read in
five minutes. The stop button is on the page (KN6). Wherever the page shows
posture, it shows the words `PAPER TRADING` until Door 3 is open.

Every decision on the page can be opened to show what the system believed, on
what evidence, at what cost, and how it turned out. That explanation is rebuilt
from the event log alone.

### 17.6 Scoreboard

| Question | Measure | Target | Produced by |
|---|---|---|---|
| Is it making money? | Growth of W against Treasury bills, after cost and tax | Above bills over any 12 months from G3 | MN4 |
| Is income growing? | Net cash per week, four-week average | Rising each quarter | MN4, BZ11 |
| Does it invent? | Share of profit from ways it found itself | 25% by G4 | MN4, GR6 |
| Is it learning? | Score against its own ninety-day-old copy | Better every quarter | GR5 |
| Does it beat the market? | Forecast score against the market's price, by category | At least three categories by G4 | CO4 |
| Is it calibrated? | How often results land inside the predicted range | 85% to 95% for a 90% range | CO3, GR1 |
| Is it fast? | Median days from idea to verdict | 7 or fewer | KN3, GR8 |
| Is the mind its own? | Score with outside vendors off, over normal | 80% or more | GR7 |
| Does it fool itself? | Independent trials behind each claimed edge | Stated for every one | KN3, VS4 |
| Does the language help? | Share of new strategies that use learned words | 50% by G4 | VS3 |
| Does it build well? | Its own changes still live after 30 days | 80% or more | GR8 |
| Does it heal? | Faults fixed without a person, and wrong fixes | Over 80%, and under 5% | GR9 |
| Is it cheap? | Fixed cost over net income | 25% or less after G2 | PL12, MN3 |
| Are taxes safe? | Tax set aside over tax owed | 100% or more every day | MN8 |
| Does it run itself? | Owner minutes per week | 30 or fewer, after 90 days | PL11 |
| Are the locks sound? | Attacks refused over attacks tried | All of them | KN1, RK7 |

A measure that cannot be computed yet says so on the page. It does not show a
zero, and it does not show a guess.

### 17.7 Done when

- For 90 days in a row the owner spent 30 minutes a week or less, and nothing on
  the calendar of 17.1 was missed.
- Every item that waited for the owner is on the list in Appendix B, and a test
  lists every place where the system waits for a person and matches that list.
- Every row of 17.6 is either a number on the owner's page or a stated reason why
  it cannot be measured yet.

---

## Part 18. Building it

This part turns the layers into work. It says where the tree stands, which
questions only evidence can answer, the order to build in, what to build first,
how many sessions can work at once without colliding, and what waits.

### 18.1 Where the tree stands

Measured on 2026-12-30 on `main`, after pull request 370. Every figure here will drift. Run the command
before quoting one.

| Fact | Figure | Command |
|---|---|---|
| Crates in the workspace | 79 | `ls -d backend/crates/*/* \| wc -l` |
| Lines of Rust | about 1.4 million | `git ls-files 'backend/crates/*.rs' \| xargs cat \| wc -l` |
| Cross-cutting acceptance suites | 332 | `ls backend/crates/tests/qip-acceptance/tests/*.rs \| wc -l` |
| Decision records | 337 | `ls docs/adr/ \| grep -c '^0[0-9][0-9][0-9]-'` |
| Third-party packages, all on the allow-list | 42 | `./scripts/check-dependencies.sh` |
| Deployed for trading | Nothing | `grep -n 'execution_nodes' infrastructure/environments/*/terraform.tfvars` |
| Real dollars earned or lost | None | The ledger holds simulated money only |

**The layers here, by what exists.**

| Plane | Layers | Built and tested | Built, not wired | Partial | Missing |
|---|---|---|---|---|---|
| Kernel and control (KN) | 7 | 0 | 0 | 7 | 0 |
| Perception (PE) | 11 | 2 | 0 | 9 | 0 |
| Cognition (CO) | 12 | 5 | 0 | 7 | 0 |
| Valuation and strategy (VS) | 8 | 0 | 0 | 8 | 0 |
| Decision (DE) | 7 | 1 | 0 | 6 | 0 |
| Execution (EX) | 10 | 2 | 0 | 8 | 0 |
| Risk (RK) | 9 | 1 | 0 | 8 | 0 |
| Money (MN) | 9 | 0 | 0 | 9 | 0 |
| Business (BZ) | 12 | 0 | 0 | 8 | 4 |
| Growth (GR) | 10 | 0 | 0 | 10 | 0 |
| Platform (PL) | 12 | 1 | 0 | 11 | 0 |
| **All** | **107** | **12** | **0** | **91** | **4** |

"Built and tested" means code and tests exist and a binary or the decision cycle links
them. It does not mean deployed, and it does not mean every build step of the layer is
ticked: the layer entries hold 179 ticked steps and 316 open ones.

**The requirement register.** The register under `docs/blueprint/assessment/`
tracks the requirements drawn from v12.0, GCP v3.0 and v13.0. It holds 1,584
rows. 765 are complete or ready to deploy, 727 partial, 57 missing, 34 blocked by
a decision and 1 awaiting validation: 819 open. Of all rows, 1,459 have code,
1,404 have tests, 969 are wired into a running path, 210 are deployable, and 22
are proven end to end. By plane:

| Plane | Register domains | Rows | Complete or deploy-ready | Partial | Missing | Blocked | Wired into a binary | Proven end to end |
|---|---|---|---|---|---|---|---|---|
| Kernel and control (KN) | GOV | 32 | 25 | 4 | 0 | 3 | 18 | 2 |
| Perception (PE) | DATA, EVID, TICK | 226 | 64 | 151 | 11 | 0 | 116 | 2 |
| Cognition (CO) | AGENCY, AMBIENT, REASON, WORLD | 229 | 140 | 80 | 2 | 7 | 184 | 10 |
| Valuation and strategy (VS) | ASSET, COVERAGE, MODEL | 164 | 71 | 89 | 3 | 1 | 94 | 1 |
| Decision (DE) | CAPITAL, QUANT | 130 | 56 | 47 | 25 | 2 | 69 | 1 |
| Execution (EX) | EVENT, EXEC, MESH, REFLEX | 132 | 51 | 78 | 0 | 2 | 84 | 0 |
| Risk (RK) | RISK | 52 | 45 | 7 | 0 | 0 | 47 | 0 |
| Money (MN) | LEDGER | 53 | 25 | 25 | 0 | 3 | 24 | 1 |
| Business (BZ) | COMMERCE | 18 | 12 | 5 | 0 | 1 | 11 | 0 |
| Growth (GR) | EXPAND | 68 | 32 | 35 | 1 | 0 | 55 | 3 |
| Platform (PL) | API, ARCH, CICD, CONTRACT, FABRIC, FINOPS, GCP, OBS, RES, SEC | 480 | 244 | 206 | 15 | 15 | 267 | 2 |
| **All** | | **1584** | **765** | **727** | **57** | **34** | **969** | **22** |

Each register domain is counted once, under the plane that carries most of it. One row awaits validation and is in no status column. Measured
2026-12-30 with `python3` over `docs/blueprint/assessment/*.json`; `qip blueprint render` prints the same
figures by domain.

Read the two tables together. Most of the system exists as code with tests. Far
less is wired into a binary, and very little is proven end to end. The work that
remains is mostly wiring, proof and the new kernel, not first drafts. v14.0 and
this text have no rows in the register yet: 18.7 says how to write them. The same
question by component, rendered from the tree, is in
`docs/blueprint/components/inventory.md`.

### 18.2 Questions only evidence can answer

No amount of design settles these. Each has a layer that answers it, a sample
that makes the answer mean something, and a consequence if the answer is no. They
are the real schedule of this build: a later phase is not started on the hope
that an earlier question will come out well.

| # | Question | Answered by | Sample | If the answer is no |
|---|---|---|---|---|
| Q1 | Does the system know anything the market does not? | Scored forecasts against the market's own price, by category (CO4) | 500 scored forecasts to know the distance. 1,000 before giving up on a category | **Stop. Do not build execution infrastructure.** Fix the learning loop or choose other categories |
| Q2 | Is its confidence calibrated? | Whether 70% happens 70% of the time (CO3) | 200 resolved forecasts in each confidence band | Stop sizing on confidence. An uncalibrated confidence is worse than none |
| Q3 | Will anyone pay for what it makes? | Receipts in the books after Door 1 (BZ5, MN1) | 90 days | Stop building products and choose new routes |
| Q4 | Does an edge survive honest testing? | Holdout results after every trial is counted (VS4, KN3) | The minimum track record VS4 computes for that strategy | The strategy is dropped. Nothing is sized |
| Q5 | Does it survive contact with a live venue? | Live results inside the predicted range (VS4, EX8) | 30 days and 400 bets at the smallest size | Back to shadow. The gap between shadow and live is the finding |
| Q6 | Are the vetoes protective or only expensive? | Counterfactual scoring of every refusal (CO6) | 200 refusals for each gate | Recalibrate the gate with the evidence. A finding either way |
| Q7 | Does the simulator predict real fills? | The twin's fill error against the venue (CO9) | 200 fills at a venue | Do not learn execution from it |
| Q8 | Does causal reasoning beat correlation out of sample? | Regime-conditional against unconditional forecasts (CO5) | Two regimes observed | Keep the graph for explanation. Stop sizing on it |
| Q9 | Does directed exploration beat undirected? | Uncertainty resolved for each dollar spent (GR4) | One quarter | Go back to a flat allocation |
| Q10 | Does netting pay? | The netting ratio and the effective number of independent strategies (EX3) | 1,000 passes with more than one strategy | The strategy set lacks diversity. More variants make it worse |
| Q11 | Is market making profitable after adverse selection? | Spread earned less the loss to informed flow (EX5) | 1,000 fills | Disable the family |
| Q12 | Does it learn? | Its score against its own frozen copy (GR5) | Each quarter | Two quarters without a win: stop adding features and fix learning |
| Q13 | Can it change itself safely? | Planted bad changes caught, planted faults repaired (KN3, GR9) | 50 of its own changes live | The judge misses more than one bad change in twenty: no self-release |
| Q14 | Does the quantum bench beat the ordinary method on a real problem? | The baseline in every run (DE4) | Every run | The ordinary method stays. Cut the bench's allowance |
| Q15 | Does it make economic sense at this capital? | Fixed cost against attributed net income (PL12, MN3) | Every month | Say so plainly on the owner's page, and shrink the runtime |

Q1 is first for a reason. Appendix A lists the public evidence: most automated
traders tested in public lost money or matched the market. Everything that
executes, routes, nets and settles is worth building only after Q1 has an answer
in at least one category. Shadow forecasting costs almost nothing and needs no
door.

### 18.3 Build order

Phases 0 to 13 stay as v12.0 and v13.0 wrote them. These come next, and they come
before any earlier work that does not help them. The numbers continue v14.0's.

| Phase | Builds | Layers | Door | Done when | Stop and rethink when |
|---|---|---|---|---|---|
| 14 Core and lean start | The kernel with five locks and a first judge, separate books, a small runtime, the owner's page | KN1 to KN7, MN1, MN2, PL1, PL2, PL5, PL7, PL11 | None | The lock tests pass. 30 days unattended at or under the cost cap | It cannot stay under its cost cap |
| 15 Learning loop | Lawful live sources, scored forecasts, calibration, the frozen copy, the self-model | PE1 to PE7, CO3, CO4, CO6, GR1 to GR5 | None, or 1 for a source that needs an account | Q1 and Q2 have answers: 500 scored forecasts, and the distance to the market's price is known for each category | After 1,000 forecasts no category comes close to the market |
| 16 First dollar | A contest entry, one paid tool, receipts, legal pages | BZ1 to BZ7, BZ11, CO11, MN7, MN9 | 1 and 2 | Outside money is received and booked | 90 days live with no prize and no customer (Q3) |
| 17 Factory and healing | The runner, a stronger judge, the canary, the archive, the repair loop, drills | GR8 to GR10, KN3, KN5, PL9, PL10 | None | 50 changes of its own are live. 95% of planted bad changes are caught. 80% of planted faults are repaired without a person | The judge misses more than one bad change in twenty (Q13) |
| 18 Its own language | The strategy language, word learning, packs, compiled skills | VS3, VS5, GR6, GR7, CO2 | None | 20 learned words, each of which improved search | Three rounds bring no improvement |
| 19 Small real trading | One venue, a separate record for real fills, the pilot. Everything before the door runs in shadow and can start at any time | VS1, VS4, VS8, DE1 to DE7, RK0 to RK8, EX1 to EX4, EX7 to EX10, PE8 to PE10 | 3 | One strategy is above zero after costs, at the lower end of its range (Q4, Q5) | Down 20% from the peak, or 400 bets without an edge |
| 20 Treasury and taxes | The money order, payments, estimates, returns | MN5, MN6, MN8 | 4 | One tax year is closed and filed | Any difference in the books it cannot explain |
| 21 Compounding | More strategies and venues, market making, multi-leg trades, its own weights, a quantum run, regional cells when income pays for them | EX5, EX6, VS2, DE4, PL6, CO9 to CO11 at scale, BZ8 | All | G4, then G5 | Twelve months below Treasury bills |

Phases 14, 15, 17 and 18 need no door, only the direction accepted (Part 2.4), and
they can run at the same time. Phase 16 should start as early as its door allows,
because the first customer teaches more than any plan. The shadow half of Phase
19 needs no door either, and it is where Q4, Q6, Q7 and Q10 are answered.

**The owner's delivery phases.** On 2026-12-30 the owner set delivery phases 0 to 18,
which order the work now (`docs/blueprint/components/delivery-plan.md`). The build
phases above keep v14.0's numbers and say what each must prove. The two count
different things: delivery phase 14 is not build phase 14.

| Delivery phase | Layers here |
|---|---|
| 0 Reconciliation and one blueprint | Parts 1 to 4 and 18 |
| 1 Critical defects, security and safety | KN1, KN4, KN7, RK8, EX7, PL7 |
| 2 Core infrastructure and Rust Fabric | PL1 to PL5, KN2 |
| 3 Data ingestion and quality | PE1 to PE7 |
| 4 Regional state and deterministic processing | PE8 to PE10, EX1 |
| 5 Ledger, treasury and accounting | MN1 to MN3, MN5, MN8 |
| 6 Risk and capital controls | RK0 to RK8, DE5 |
| 7 AI, research and training | CO1 to CO12, GR5, GR7, VS6 |
| 8 Strategy generation and validation | VS1 to VS5, VS7, VS8, DE1 to DE3, KN3 |
| 9 Paper execution and reconciliation | EX2 to EX10, DE6, DE7, MN4 |
| 10 Continuous learning | CO6, GR1 to GR4, GR10 |
| 11 Quantum and hybrid computing | DE4 |
| 12 Autonomous software evolution | GR6, GR8, GR9, KN3, KN5, PL9 |
| 13 Business acquisition | BZ12 |
| 14 Financing and private equity | BZ12, MN5 |
| 15 Portfolio business operations | BZ1 to BZ11, MN7, MN9 |
| 16 Global and multi-region expansion | PL3, PL6, EX6 |
| 17 Advanced economic intelligence | CO1, CO5, CO7, PE11 |
| 18 Operational readiness | PL8 to PL12, KN6 |

### 18.4 The first slice

Build this first. It is the thinnest thing that is the whole system in small: it
perceives, forecasts, scores itself, keeps true books, can be stopped, and costs
almost nothing. It needs no door.

| Step | What | Layers | In the tree today |
|---|---|---|---|
| 1 | A kernel crate with the lock policy, signed and versioned, and a test for each lock that tries to break it | KN1 | Missing as a separate program. The fences it must respect exist |
| 2 | The books gateway in front of the existing hash-chained event log | KN2, MN1 | The log and a ledger exist |
| 3 | Two money types that cannot be added, with every figure labelled | MN2 | Missing |
| 4 | A first judge: the trial ledger plus a runner for private tests | KN3 | The trial ledger and gate stages exist. Private tests do not |
| 5 | One lawful live source of questions and market prices, read only | PE1 to PE4, PE7 | The catalogue, licence decisions and two-time records exist |
| 6 | Forecast, write the predicted range, score against the market's price | CO3, CO4 | Scoring against the market's price exists in `qip-prediction` and nothing calls it |
| 7 | A self-model from those scores, and a frozen copy to beat | GR1, GR5 | A self-model exists. The frozen copy does not |
| 8 | The lean runtime: one always-on process, scheduled jobs, one database, one file store | PL1, PL2 | The binaries exist. No image has reached the cloud project since 2026-11-14, and its billing is off |
| 9 | The owner's page with five parts and a stop button, and the weekly letter | PL11, KN6 | A console exists. The page and the letter do not |

It is done when the lock tests pass on every release, the runtime has run 30 days
unattended at or under the cost cap, and scored forecasts are accumulating
towards Q1. Each "In the tree today" cell is a summary: the layer's own entry is
the authority.

### 18.5 Tracks for parallel sessions

A hundred sessions only help if they do not edit the same files. Each track owns
its crates. A session edits only what its track owns.

| # | Track | Layers | Owns | Waits on |
|---|---|---|---|---|
| 1 | Kernel and locks | KN1 to KN7 | A new kernel crate. A change to the risk engine's autonomy module goes through track 9 | The owner's key for anything signed |
| 2 | Books, costs and close | MN1 to MN4, MN8 | `qip-ledgerd`, `qip-desk-ship`, `qip-money-engine`, `qip-daily-mandate`, `qip-financial` | Door 2 for real money |
| 3 | Readers and sources | PE1 to PE7 | `qip-data-finder`, `qip-ingest-fabric`, `qip-entity-resolution`, `qip-web-trust`, `qip-evidence`, `qip-mesh` | Door 1 for a source that needs an account |
| 4 | Market data and replay | PE8 to PE11 | `qip-orderbook`, `qip-sequencing`, `qip-feature-dag`, `qip-protocols`, `qip-market`, `qip-market-ingestion`, `qip-chain` | Nothing |
| 5 | Forecasting and learning | CO3, CO4, CO6, GR1 to GR5 | `qip-prediction`, `qip-learning-engine`, `qip-training`, `qip-expansion` | Nothing |
| 6 | World, memory and reasoning | CO1, CO2, CO5, CO7 to CO12 | `qip-world-model`, `qip-reasoning-engine`, `qip-simulation-engine`, `qip-twin`, `qip-agency`, `qip-agents`, `qip-investment-agents` | Door 1 for outside action |
| 7 | Strategy, models and language | VS1 to VS8, GR6, GR7 | `qip-quant`, `qip-strategy`, `qip-lifecycle`, `qip-opportunity-engine`, `qip-cost-router`, `qip-evolution`, `qip-ai`, `qip-frontier-ai`, `qip-language-providers` | Nothing |
| 8 | Decision and capital | DE1 to DE3, DE5 to DE7 | `qip-capital`, `qip-capital-fabric`, `qip-portfolio`, `qip-portfolio-engine`, `qip-optimization-engine`, `qip-routing` | Nothing in shadow |
| 9 | Risk | RK0 to RK8 | `qip-risk-engine`, `qip-risk`, `qip-survival`, `qip-compliance` | Nothing |
| 10 | Execution, in shadow | EX1 to EX10 | `qip-edge`, `qip-edge-node`, `qip-arbitrage`, `qip-brokers`, `qip-execution-engine`, `qip-peer`, `qip-peer-link`, `qip-confidential` | Door 3 for anything real |
| 11 | Factory, runner and healing | GR8 to GR10 | `qip-release-assurance`, and new crates for the runner | The owner amending the release rule |
| 12 | Business, as drafts | BZ1 to BZ12, MN7, MN9 | `qip-private-markets`; new adapter crates; `frontend/landing` | Door 1 |
| 13 | Treasury and payments, as plans | MN5, MN6 | `qip-treasury` | Door 4 |
| 14 | Platform | PL1 to PL10, PL12 | `qip-api`, `qip-cli`, `qip-deepbrain`, `qip-fastbrain`, `qip-fabricd`, `qip-core`, `qip-contracts`, `qip-events`, `qip-streaming`, `qip-transport`, `qip-storage`, `qip-tls`, `qip-numerics`, `qip-observability`, `qip-telemetry-drain`; `infrastructure/` | A person, for protected paths |
| 15 | Owner's page and letter | PL11 | `qip-web`; `frontend/portal` | Nothing |
| 16 | Quantum bench | DE4 | `qip-quantum`, `qip-quantum-profit` | Nothing. It is last in line for budget |
| | Shared by all | | `qip-kernel` has one integrator for each round. In `qip-acceptance` each track adds its own suite file and edits no other | |

Every one of the 79 crates appears in exactly one row. A new crate joins the track
of the layer it serves.

Rules that keep parallel work from colliding. Each one comes from a collision
that already happened in this repository.

1. **One track, one crate.** If two tracks need the same crate, the one that owns
   it takes a patch from the other.
2. **One integrator for a shared file.** `backend/crates/runtime/qip-kernel/src/platform.rs`
   is edited by many tracks. One session merges for each round. The others hand it
   patches.
3. **Claim a number before you use it.** A decision record's number is claimed in
   the index, in its own commit, before the body is written. Counting is not
   allocating: six sessions once read the same highest number and wrote the same
   next one.
4. **Claim a register row the same way.** Add the row's ID to the plane's file
   first. Blocks of numbers for each plane are in 18.7.
5. **Never quote a count. Run the command.** A number written down is a number
   measured on somebody else's half-finished edit.
6. **A session that reaches a closed door stops there** and picks other work.
7. **Protected paths need a person.** Workflows, rules files, the check scripts,
   the allow-list, the Terraform variables, environment files and decision records
   are changed by an agent only with a person's approval.

### 18.6 How one session picks up work

1. Read the layer's entry. Read the rules files its plane names.
2. Read `docs/blueprint/components/backlog.md` for what comes next, then the
   layer's first open row in the register (18.7). If the layer has no rows yet,
   writing them is the task.
3. Run the commands in the entry's "In the tree" row. The tree may have moved
   since 2026-12-29. Trust the tree.
4. Create a branch. Build the step. It ends in a test.
5. Prove the test: break the implementation, see the test fail for the right
   reason, restore it byte for byte, see it pass. Report the mutation.
6. Run every gate that applies: format, lint at zero warnings, the tests with
   `--no-fail-fast`, the dependency policy, the secret scan. Quote the output. A
   gate that did not run is reported as not run.
7. Open a pull request whose body names any rule file it changes. Merge to `main`
   when the required checks are green. Delete the branch.
8. Update the register row with the evidence. Do not edit the checkboxes in this
   file: they are a dated snapshot.

### 18.7 Turning layers into register rows

The register is two sets of files with one row for each requirement:
`docs/blueprint/requirements/` says what is required, and
`docs/blueprint/assessment/` says where it stands. `qip blueprint render` builds
the readable views from them, and `qip blueprint check` fails when a view is
stale.

**The first task** is a small change to the register tool. Its `cite` function in
`backend/crates/apps/qip-cli/src/blueprint.rs` knows the codes `M`, `G`, `M12`,
`G3` and `M13`. It needs a code `M15` for this edition that prints the layer and
no page number, with a test beside the one for v13.0.

**Files.** One pair for each plane, so that tracks do not edit the same file:
`R15-KN.json`, `R15-PE.json` and so on, in both directories.

**IDs.** `R15-<DOMAIN>-<number>`. The domain is one of the 31 the tool already
knows. The number comes from the plane's block.

| Plane | Numbers | Usual domains |
|---|---|---|
| KN | 15000 to 15199 | GOV, ARCH, SEC |
| PE | 15200 to 15399 | DATA, EVID, TICK |
| CO | 15400 to 15599 | WORLD, REASON, AMBIENT, AGENCY |
| VS | 15600 to 15799 | MODEL, COVERAGE, ASSET |
| DE | 15800 to 15999 | CAPITAL, QUANT, ASSET |
| EX | 16000 to 16199 | REFLEX, MESH, EXEC, EVENT |
| RK | 16200 to 16399 | RISK, RES |
| MN | 16400 to 16599 | LEDGER, FINOPS, CAPITAL |
| BZ | 16600 to 16799 | COMMERCE, AGENCY |
| GR | 16800 to 16999 | EXPAND, MODEL, CICD |
| PL | 17000 to 17399 | ARCH, FABRIC, CONTRACT, GCP, SEC, OBS, CICD, RES, FINOPS, API |

**From a layer entry to rows.**

| In the layer entry | Becomes | Fields |
|---|---|---|
| Each open build step | One row of kind `capability` or `process` | `statement` is the step. `verification.check` is the test it ends in |
| Each bullet under "Contract" | One row of kind `invariant` or `contract` | `verification.method` is `unit` or `property` |
| Each row of "Proof" | One row of kind `metric` | `verification.method` is `acceptance`, or `plan` when "Measurable from" is not "Now" |
| "Waits on" | `blocked_by` in the assessment | A door, a decision record or another row |
| "In the tree" | `current` and `evidence` in the assessment | Paths and test names, never line numbers |
| "Sources" | `sources` in the requirement | `doc` is `M15`, `section` is the layer's ID and name |

A row is written once and is never reworded to make it pass. A requirement that
turns out to be wrong is withdrawn with a reason, and the reason stays.

On 2026-12-29 the layer entries hold 316 open build steps,
179 ticked ones and 375 proof rows. That is the size of the
register this edition needs, before the open rows of the earlier editions that
still apply.

### 18.8 The cut line

**Waits until income pays for it (Phase 21).** These stay in the design and out of
the early build.

| What waits | Why | Layer |
|---|---|---|
| More than one region, and a cell in each | A second region doubles fixed cost and adds nothing until one cell is profitable | PL6, EX6 |
| A service plane in each region and a global database | The lean runtime does the same work for one region | PL1, PL5 |
| Multi-leg arbitrage across venues | It needs capital resting at several venues and pays only at size | EX6 |
| Market creation | It needs a licence, and a market people want to trade | EX5 |
| Physical goods | People still do the physical work. Start with what is digital | BZ8 |
| A run on quantum hardware | The bench earns its allowance on a simulator first | DE4 |
| Its own model weights beyond distillation | Renting is cheaper until volume is proven | GR7 |
| Tens of thousands of strategies | A handful that pass honest testing come first | EX2, VS4 |

**Changed, not removed.** ADR 0769 keeps every capability of the earlier editions in
scope: cost or difficulty can move one later and cannot remove it. Appendix E lists
what takes another form here, what has no layer yet, and the one place where this
text proposes a change to v14.0.

### 18.9 Decisions this plan needs

This plan is a target. Each row is a decision only the owner can make, the
record or rule it touches, and the phase that cannot start without it. Nothing in
this table is decided by publishing this file.

| # | Decision | Touches | Needed before |
|---|---|---|---|
| D1 | Accept the direction: real money as the target, through four doors, with five locks | ADR 0768, proposed | Phase 14 |
| D2 | Say what this text becomes: the detailed design under v14.0, a new governing edition, or a draft that stays off `main` | ADR 0769, decision 1, refuses a new edition. Replacing v14.0 needs a record that supersedes it | Phase 14 |
| D3 | The kernel becomes a separate small program with its own identity and keys | A new record. `.claude/rules/architecture/00-boundaries.md` | Phase 14 |
| D4 | A language model's forecast may be one scored input to a blend | ADR 0768 inside change 5. Invariant I3 of v13.0 | Phase 15 |
| D5 | Raw content may be kept where the licence allows, in a bounded store | ADR 0768 inside change 4. The pass-through rule of GCP v3.0 | Phase 15 |
| D6 | Door 1 and Door 2: act outside and book real income | ADR 0114 D8, ADR 0157, ADR 0153 decision 7, ADR 0766 decision 3. `CLAUDE.md` and `.claude/rules/10-product-direction.md` on who the users are | Phase 16 |
| D7 | The judge may release changes outside the kernel | `.claude/rules/02-change-management.md`. ADR 0114 D8. The deploy workflow | Phase 17, for self-release |
| D8 | The autonomy ladder moves at a release that passed the judge, inside a ceiling the owner signed | A new record. `.claude/rules/domains/risk-and-execution.md` on who may change autonomy | Phase 17 |
| D9 | Other languages and automatic package admission, outside the money core | ADR 0001, ADR 0011, ADR 0109. `CLAUDE.md` | Phase 17, where a module needs it |
| D10 | Door 3: real orders at one named venue | ADR 0003, ADR 0023, ADR 0106, ADR 0108, ADR 0766 decision 3. `.claude/rules/01-security-and-safety.md`. The three fences | Phase 19 |
| D11 | The first-order review count, and whether trading continues after 30 days | ADR 0108 P9 and its 30-day end | Phase 19 |
| D12 | Door 4: pay and transfer by itself | ADR 0021 | Phase 20 |
| D13 | The numbers of Part 17.3 | The lock policy | The phase each row names |
| D14 | The second person. `Pilot`, `Scaled`, a model pack and the return of a withdrawn venue each need two different enrolled people, which one owner cannot be. Name one, or record a change to the rule | VS5, VS6, EX7, KN7. A new record if the rule changes | Phase 19 |
| D15 | Where credentials live. v14.0 section 70 puts a vault in the kernel. This text uses the cloud secret store and keeps the kernel empty | v14.0 section 70 | Phase 14 |

### 18.10 Done when

- The first slice of 18.4 has run 30 days unattended.
- Q1 has an answer in at least one category, and the answer is on the owner's
  page whichever way it came out.
- Every layer of Part 3.4 has rows in the register, and no layer's status in the
  register is better than its entry's evidence supports.
- Two sessions on different tracks have merged on the same day without touching
  the same file.

---

## Part 19. Honest odds, stop rules and final definition

### 19.1 Honest odds

Each part of this design has worked somewhere. A search on 2026-12-29 found no
public example of one system that does all of it and makes money. Appendix A
lists the evidence. The likely results are these:

- **Trading.** In public tests most AI traders lost money or matched the market.
  The proof ladder (VS4) exists so that finding this out costs almost nothing.
- **Earning from zero.** The public experiments found ended with no cash. Finding
  buyers is the hard part, and it is the part least helped by better technology.
- **Contests.** Winning is possible for one person's bot. The whole prize pool is
  tens of thousands of dollars, shared.
- **Quantum.** No measured benefit has been shown in this tree. One public claim
  of a large gain was followed by a preprint that could not reproduce it.

A realistic first year is a system that measurably learns, a public scored record,
small income, and perhaps a seed bankroll. Large, quick gains are not the likely
case. Nobody should plan rent around them.

### 19.2 What could be wrong with the design itself

| Risk | Why it is real | What the design does about it |
|---|---|---|
| It is too large for one owner | This edition names more than a hundred layers | The first slice is nine steps (Part 18.4). The cut line makes most layers wait for income (Part 18.8). A layer with no income and no lock behind it is cancelled at its review |
| The judge can be gamed | A system that improves whatever it is scored on will, if it can reach the score, improve the score | The judge's tests are private and live in the kernel. Every trial is counted by the runner. Planted bad changes measure the judge itself (KN3). This problem is not solved in general, which is why Lock 5 exists |
| There is no edge | The public evidence says most systems have none | Q1 comes first and costs almost nothing. A no stops the execution build |
| The owner's time runs out | Thirty minutes a week is a target, not a fact | Part 17.4 states the real load. The check-in period steps the system down when the owner goes quiet (KN6) |
| The law is misread | A system cannot give itself legal advice | A qualified professional reviews the legal page for each route before Door 1 (MN9). The system never treats its own reading of a rule as clearance |
| Thresholds are guesses | Most numbers here are starting values | Each "Proof" row says how many observations make it measurable. Until then the layer advises and does not decide |
| The books are simulated | Nothing real has been booked | Real and simulated money are different types (MN2). No figure on the owner's page is unlabelled |

### 19.3 What makes us stop

| What happens | What we do |
|---|---|
| After 1,000 scored forecasts no category comes close to the market's price | Stop. Build no execution. Fix learning, or choose other categories |
| 90 days after Door 1, no prize and no customer | Stop building products and choose new routes |
| Down 20% from the peak | All strategies go back to shadow |
| It fails to beat its own old copy two quarters in a row | Stop adding features and fix learning |
| The judge misses more than one planted bad change in twenty | No self-release until it is fixed |
| Two breaches of a lock in one year | Shut down and redesign |
| 12 months after Door 1, W plus payouts is less than was put in | The owner decides: continue, shrink or close |

### 19.4 What this edition does not claim

- It does not claim the platform is deployed. Nothing is.
- It does not claim a real dollar has been earned or lost. None has.
- It does not claim the platform can be watched in operation. Both planes emit
  metrics that can be scraped; nothing has been shown to collect them, and every
  alert is switched off until something does (PL8).
- It does not claim a benefit from quantum computing. The bench is optional and
  is measured against an ordinary method every run (DE4).
- It does not claim its thresholds are right. They are where to start.
- It opens no door, amends no decision record and changes no rules file.

### 19.5 Final definition of Algorik v15

Algorik v15 is a lawful business that runs itself and aims to make real money. It
begins with nothing, earns its first dollars by useful work, and compounds them
only where its own scored record shows an edge after every cost.

It is built in eleven planes. It perceives the world through sources it may
lawfully use and remembers when each fact could first be known. It forecasts,
values and decides, and it trusts each of its own models exactly as far as that
model's record allows. Deterministic code holds every veto. It acts at six speeds,
where slow thought sets an envelope and fast action works inside it. It measures
risk at every speed and stops itself before the owner has to. It keeps true books,
prepares its own taxes and pays its own bills. It learns from what it did and from
what it declined to do, builds and repairs its own parts through a judge it cannot
edit, and proves that it learns by beating the system it used to be.

It asks permission for almost nothing. Five things it cannot change: it stays
lawful and honest, it never loses more than it has, its owner can always stop it,
its books are always true, and nothing it builds goes live untested. Four doors
stand between this design and the outside world, and only the owner opens them.

Earn first. Prove small. Compound what is proven. Keep every lesson. Never bet the
business.

---

## Appendix A. Evidence

Read on 2026-12-29 for v14.0 and carried forward unchanged. The last column says
how much weight each source can carry.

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
| The 3-month Treasury bill yielded 4.46% on 2026-12-29 | [Trading Economics](https://tradingeconomics.com/united-states/3-month-bill-yield) | A market quote. It moves daily |

The sample sizes in Part 1.2 and Part 18.2, the bet-size figures in DE2 and the
cost shares in PL12 are arithmetic. They can be checked by hand: `(1 / edge)^2`
bets for two standard errors on an even-money contract, `(2 / Sharpe)^2` years,
`2c - c^2` of maximum growth and `0.5^(2/c - 1)` chance of ever halving at a
fraction `c` of the Kelly size.

This text adds no outside claim of its own. Every other figure is either a
measurement of the tree, with its command, or a starting value chosen by
judgement.

## Appendix B. What only the owner can do

No system can do these, by law or by design. A test lists every place where the
system waits for a person, and that list must match this one (Part 17.7).

1. Accept or decline ADR 0768, say what this text becomes (Part 18.9, D2), and
   decide each of the four doors, in writing. Reopen a door that closed itself.
2. Amend `CLAUDE.md` and the rules files that repeat an old rule: other languages
   and packages, self-release, who may change autonomy, customers at Door 1, and
   live orders at Door 3. Part 18.9 lists each.
3. Be the legal person, or form the company that is, with a licensed professional.
4. Have a qualified professional review the legal page for each route before Door
   1, and again when the rules it rests on change.
5. Open accounts in that name, pass the identity checks, and accept each trading
   venue in writing.
6. Set the numbers of Part 17.3: the loss number, the monthly cost cap, the share
   paid out, the payout account, the review count for first orders and the
   check-in period. Decide whether to put any money in. The loss number can be $0
   of outside money. Turn billing on for the cloud project under that cost cap: while
   it is off, every image push is refused.
7. Hold the hardware key, and use it to sign any change to the kernel, a lock, a
   ceiling or the payout account.
8. Sign tax returns and any contract that needs a signature.
9. See the first live orders before they are sent, and restart trading after a
   halt.
10. Name a backup person, outside the repository.
11. Until Door 4 opens, make the payments and buy the Treasury bills the system
    prepares.
12. Read the weekly letter, answer the check-in, and review the locks once a year.
13. Decide to continue, shrink or close.

## Appendix C. Where every earlier section went

Each row is one top-level section of an earlier edition and the layers or parts
of this edition that carry it. The table is built from the "Sources" row of every
layer entry, so a section listed against a layer was read and used by that
layer's writer. A section that maps to a part and to no layer was folded into the
framing text.

**v10.1** (`docs/architecture/algorik-blueprint-v10.1-source.md`)

| Section | Title | Carried by |
|---|---|---|
| §1 | Executive Summary | Part 1.1 and 1.2 |
| §2 | The Constraints | KN1 |
| §3 | Design Principles | Part 2.1 |
| §4 | Architecture Overview | PL1 |
| §5 | Domains by Plane | Part 3.2 and 3.4 |
| §6 | The Cognitive Loop | CO12, RK5, RK8 |
| §7 | Information Ingestion | PE1, PE2, PE3, PE4, PE6, PE8 |
| §8 | The World Model | PE6, CO1 |
| §9 | Causal Inference | CO5 |
| §10 | Episodic Memory | CO2 |
| §11 | Belief State and Uncertainty | CO3 |
| §12 | Counterfactual Learning | CO6 |
| §13 | Self-Model and Active Learning | DE6, GR1, GR4 |
| §14 | Hypothesis Generation | CO7, CO8 |
| §15 | Meta-Learning, Adversaries and Simulation | CO9, GR2 |
| §16 | The Valuation Plane | VS1 |
| §17 | Asset Class Coverage | VS1, VS2 |
| §18 | Feasibility and Small Capital | DE1 |
| §19 | The Strategy Universe | VS3, VS4, VS8 |
| §20 | Strategy Lifecycle at Scale | VS4, VS5, VS8 |
| §21 | AI Training | GR3, GR5 |
| §22 | The Data Policy: Pass-Through, Not Accumulation | PE9, PL5 |
| §23 | The Optimisation Plane | DE3, DE4, DE6, RK3, RK5 |
| §24 | IBM Quantum From Rust | DE4 |
| §25 | Capital, Risk and Tax | DE2, DE5, RK0, RK1, RK3, RK6, MN5, MN8 |
| §26 | Strategy Execution at Scale | VS3, EX2 |
| §27 | Intent Netting | EX2, EX3 |
| §28 | Hierarchical Risk Aggregation | RK1 |
| §29 | Market Making and Market Creation | EX3, EX4, EX5 |
| §30 | Arbitrage: The Executable Graph | DE7 |
| §31 | The Eight Execution Paths | DE7, EX6, EX8 |
| §32 | Dispersion and Settlement | EX6, EX8 |
| §33 | The Unified Risk Gate | DE7, RK0, RK7, RK8 |
| §34 | Venue Onboarding | EX7 |
| §35 | Position Lifecycle and Divestment | EX9 |
| §36 | Regions | EX1, PL1, PL6 |
| §37 | Treasury and Autonomous Capital Movement | KN1, KN3, MN6 |
| §38 | The Wallet | MN6 |
| §39 | Decision Authority | KN1, KN4, KN5, KN6, KN7, MN6 |
| §40 | Experience, Identity and Explanation | PL11 |
| §41 | Application Architecture | PL2 |
| §42 | The Rust Stack | Part 18.1. The tree's own stack and its dependency allow-list replace this list |
| §43 | Canonical Data Model | PE1, PE4, PE8, VS1, MN1, MN2, MN4, PL4, PL5 |
| §44 | Storage | PE9, PE10, PL5 |
| §45 | Google Cloud and IBM | PL1 and PL6 for Google Cloud. DE4 for the quantum bench |
| §46 | Security | KN1, KN2, KN3, MN6, MN7, PL7 |
| §47 | Observability | PL8 |
| §48 | DevOps and Platform Engineering | PL9 |
| §49 | Reliability and Failure Modes | RK6, RK8, PL8, PL10 |
| §50 | Feasibility Assessment | Part 19.1 and 19.2 |
| §51 | Implementation Roadmap | Part 18.3 |
| §52 | Cost Model | MN3, PL12 |
| §53 | End-to-End Walkthrough | Part 3.5 |
| §54 | Closed Decisions | VS1, VS2, MN8 |
| §55 | Empirical Questions the Roadmap Answers | Part 18.2 |
| §56 | Implementation Rules | VS1, VS3, MN6 |
| §57 | Summary | Part 19.5 |

**v12.0** (`docs/blueprint/source/algorik-master-blueprint-v12.0.txt`)

| Section | Title | Carried by |
|---|---|---|
| §1 | Executive Summary | KN1, KN4 |
| §2 | Corrections Required to v10.1 | Part 1.5 and Appendix E |
| §3 | Full Capability Map | VS1, VS2 |
| §4 | Time-Lane Architecture | PE8, PE9, PE10, EX1 |
| §5 | End-to-End System Path | Part 3.5 |
| §6 | Global Scout & Data Acquisition Fabric | PE1, PE2, PE3, PE5 |
| §7 | Evidence, Provenance & Truth Fabric | PE5, PE7 |
| §8 | Market Intelligence & Tick Learning Fabric | PE8, PE9, PE10, CO6 |
| §9 | Financial Superintelligence / Cognitive Core | PE11, CO1, CO2, CO3, CO4, CO5, CO6, CO7, CO8, CO9, CO10, CO12 |
| §10 | Model & Strategy Foundry | VS5, VS6 |
| §11 | Quantum Foundry | DE4 |
| §12 | Asset Management Brain | DE3 |
| §13 | Capital Brain & Capital Bank | DE2, DE5, MN5, MN6, MN9 |
| §14 | Risk Brain + Deterministic Risk Gate | RK0, RK1, RK3, RK4, RK5, RK6, RK7 |
| §15 | Ledger, Accounting & State of Truth | KN2, MN1 |
| §16 | Regional Reflex Nodes | KN2, PE8, EX1, EX2, EX3, EX4 |
| §17 | Global Reflex Mesh & 3-20-Leg Arbitrage | EX6 |
| §18 | Execution, Market Making & Market Creation | EX5, EX7 |
| §19 | Prediction, Event & Regulated Wagering Markets | EX10 |
| §20 | Physical Commerce & Product Arbitrage | BZ6, BZ8 |
| §21 | Asset & Market Coverage | VS1, VS2 |
| §22 | Continuous Learning & Evaluation Brain | GR2, GR4, GR5 |
| §23 | Intelligence Expansion Engine - Open-Ended Learning | PE11, GR4, GR6, GR7 |
| §24 | Causal Agency & Intervention Intelligence | CO5, CO11 |
| §25 | Governance, Legal Isolation & Authority | KN1, KN2, KN3, KN4, KN7 |
| §26 | Platform & Deployment Architecture | PL1, PL3 |
| §27 | Core Contracts Between Brains | KN1, KN2, PE7, PE8, VS8, GR4, PL3, PL4 |
| §28 | Failure and Degradation Model | RK6, RK8, PL6 |
| §29 | Autonomous Platform Operations / AIOps | GR8, GR9, PL8, PL9, PL10 |
| §30 | Build Order | Part 18.3 |
| §31 | Capability Completeness Checklist | Part 18.1 and 18.7 |
| §32 | Technology Reality Notes (2026) | Part 19.2 and Appendix A |
| §33 | Final Definition of Algorik | Part 19.5 |

**GCP v3.0** (`docs/blueprint/source/algorik-gcp-platform-blueprint-v3.0.txt`)

| Section | Title | Carried by |
|---|---|---|
| §1 | Executive Architecture | PL1 |
| §2 | Non-Negotiable Architecture Rules | PE2 |
| §3 | Global Region and Failure-Domain Strategy | PL1, PL6 |
| §4 | GCP Organization, Folder and Project Model | Not carried as a layer of its own. PL7 holds the zones. The tree today has one Terraform root and four environments under `infrastructure/environments` |
| §5 | Network and Connectivity Architecture | PL6 |
| §6 | Regional Reflex Cell - Speed-Critical Execution | PE8, EX1 |
| §7 | Algorik Rust Event & Control Fabric | EX6, PL3, PL4 |
| §8 | Regional GKE Service Plane | Later: see Appendix E. PL1 gives the runtime the tree chose |
| §9 | World, Tick and Replay Data Platform | PE2, PE3, PE9, PL5 |
| §10 | Ledger, Capital and Financial State | DE5, MN1 |
| §11 | Cognitive, Model and Quantum Compute Plane | CO9 |
| §12 | Edge, Portal, API and Causal Action Plane | CO11 |
| §13 | Autonomous Development and AI Engineering | GR8, GR9 |
| §14 | CI/CD, Supply Chain and GitOps | GR8, GR9, PL9 |
| §15 | Security and Trust Architecture | PL7 |
| §16 | Observability, SRE and AIOps | PL8 |
| §17 | Availability, Resilience and Disaster Recovery | PL10 |
| §18 | Scaling and Performance Model | PL12 |
| §19 | Complete GCP Service Catalog for This Platform | Not kept as one list. Each Platform layer, PL1 to PL12, names the services it uses |
| §20 | Critical Service-to-Service Connection Matrix | Part 3.7 and PL4 |
| §21 | End-to-End Platform Flows | Part 3.5 |
| §22 | Dependency Degradation Contracts | RK6, RK8, PL6 |
| §23 | FinOps and Capacity Governance | MN3, PL12 |
| §24 | Environment and Promotion Topology | PL9: environments, promotion and who approves |
| §25 | Resilience Testing and Game Days | PL10 |
| §26 | Recommended Build Order | Part 18.3 |
| §27 | Architecture Acceptance Criteria | PL7, PL9 |
| §28 | Explicit Anti-Patterns | Not kept as a list. Its rules are carried where they apply: Part 4.2 for the lanes, and the Platform layers PL1 to PL12 |
| §29 | Current GCP Capability Validation Notes (2026) | Part 19.2 and Appendix A |
| §30 | Reference Documentation | Appendix A |
| §31 | Final Platform Definition | Part 19.5 |

**v13.0** (`docs/blueprint/source/algorik-master-blueprint-v13.0.md`)

| Section | Title | Carried by |
|---|---|---|
| §0 | Relation to v12.0 | Part 1.5 and this appendix |
| §34 | The Money Engine | DE6, MN2, MN3, MN4, MN5, MN9, BZ5, BZ8, BZ9, BZ10, BZ11 |
| §35 | Worldwide Data Ingestion Fabric | PE1, PE2, PE3, PE4, PE5, PE6, PE7, PE8, RK4 |
| §36 | Quantum for Profit | DE3, DE4 |
| §37 | Frontier AI and Agentic Intelligence | CO7, CO8, CO9, CO10, VS5, VS6, RK4, GR2, GR3, GR5, PL7 |
| §38 | Binding Invariants for v13.0 | KN2, KN4, KN7 |
| §39 | Build Order Additions | Part 18.3 |
| §40 | v13.0 Completeness Targets | Part 18.1 and 18.7 |
| §41 | Final Definition of Algorik v13 | Part 19.5 |
| §42 | Release Readiness and Operational Assurance | KN3, MN1, MN8, GR8, GR9, PL7, PL8, PL9, PL10, PL11 |
| §43 | Daily Profit Mandate | RK0, MN1, MN2, MN4, MN8, MN9 |

**v14.0** (`docs/blueprint/source/algorik-master-blueprint-v14.0.md`)

| Section | Title | Carried by |
|---|---|---|
| §44 | Purpose | CO4, DE6, MN2, MN4, MN5 |
| §45 | No Guardrails, Five Locks | KN1, KN2, KN6, KN7, MN1, MN9 |
| §46 | From Zero Dollars to First Capital | MN5, BZ1, BZ2, BZ3, PL12 |
| §47 | Every Lawful Way to Earn | DE6, EX5, EX10, MN4, BZ1, BZ2, BZ4, BZ7, BZ10, BZ11 |
| §48 | Trading and Investing With Real Money | KN3, KN6, CO4, CO6, VS1, VS2, VS4, VS7, VS8, DE1, DE2, DE5, DE6, EX1, EX4, EX5, EX6, EX7, EX8, EX9, EX10, RK0, RK1, RK6, RK8, MN3, MN4, MN5 |
| §49 | Treasury | KN1, VS2, RK6, MN1, MN3, MN5, MN6, MN7, PL12 |
| §50 | Company, Law and Taxes | EX10, RK6, MN8, MN9, BZ2, BZ5, BZ9, BZ10 |
| §51 | Learning the World | KN3, PE1, PE2, PE4, PE7, PE9, PE10, PE11, CO2, CO3, CO4, RK5, GR3, GR4, GR5 |
| §52 | Its Own Intelligence | CO1, CO2, CO7, CO8, CO9, CO10, CO11, CO12, VS5, VS6, GR1, GR2, GR5, GR6, GR7 |
| §53 | Its Own Language | KN3, VS3, GR7 |
| §54 | Building Itself | KN1, KN3, GR8, GR10 |
| §55 | Healing Itself | KN6, EX8, RK6, RK7, RK8, GR9 |
| §56 | Quantum | DE4, PL12 |
| §57 | Running Itself | KN5, KN6, KN7, CO8, CO10, RK8, MN8, PL10, PL11, PL12 |
| §58 | Architecture | EX1, MN1, MN2, MN4, MN6, MN7, MN8, PL1, PL2, PL7, PL12 |
| §59 | The Four Doors | KN4, KN5, VS2, EX7, RK8, MN1, MN2, MN6, MN7, MN8, MN9 |
| §60 | Build Order | Part 18.3 and 18.4 |
| §61 | Scoreboard | MN8 |
| §62 | Invariants | KN1, KN2, KN3, KN4, KN5, KN6, KN7, PE2, CO7, CO8, CO9, CO11, RK0, MN1, MN2, MN3, MN6, MN7, PL2, PL7 |
| §63 | Honest Odds, and What Makes Us Stop | RK8, MN9 |
| §64 | Final Definition of Algorik v14 | Part 19.5 |
| §65 | The Intelligence Stack (addendum, 2026-12-29) | PE5, PE6, PE8, PE10, PE11, CO1, CO3, CO7, CO8, CO9, CO10, CO12, VS3, VS6, VS7, DE6, DE7, GR1, GR2, GR3, GR4 |
| §66 | Risk Intelligence | RK0, RK1, RK2, RK3, RK4, RK5, RK6, RK7, RK8 |
| §67 | The Autonomy Ladder | KN5, MN6 |
| §68 | Advancing Itself | KN3, GR5, GR10 |
| §69 | Running a Business by Itself (addendum, 2026-12-29) | BZ1, BZ2, BZ3, BZ4, BZ5, BZ6, BZ7, BZ8, BZ9, BZ10, BZ11, BZ12 |
| §70 | Accounts and Access | EX7, RK6, MN7, MN9, BZ4, BZ8 |
| §71 | The Nervous System: Fast and Smart | EX1, EX2, EX4, RK8, PL1 |
| §72 | Sources of Edge | VS7, VS8, EX5, EX6 |
| §73 | The Whole Platform, Built Before It Is Switched On (addendum, 2026-12-30) | KN4, BZ12. Part 2.3 for the states and switches, Part 3.2 for the eight engines |
| §74 | The Decision Path That Every Engine Shares (addendum, 2026-12-30) | Part 3.5, which maps its seven names |
| §75 | What the Review of 2026-12-30 Changed (addendum, 2026-12-30) | The entries it touches: EX7, PL2, MN3, MN4 and PL9 |
| §76 | Where Progress Lives (addendum, 2026-12-30) | Part 18.1 and 18.6 |

## Appendix D. Glossary

| Term | Meaning |
|---|---|
| A0 to A5 | The six levels of the autonomy ladder: Watch, Shadow, Draft, Small, Normal, Own budget. One level for each ability (KN5) |
| Ability | One thing the system can do, such as forecasting a category, quoting at a venue or paying a known bill. Trust is earned ability by ability |
| Bankroll | The money it may risk, after bills, taxes and reserves |
| Baseline | The result of an ordinary method on the same problem. Every quantum run has one (DE4) |
| Books | The append-only record of every action, trade, payment, test result and change (KN2, MN1) |
| Break | A disagreement between what a cell, a venue and the centre each say happened (EX8) |
| Cell | One regional execution node. It decides alone inside its envelope (EX1) |
| Centre | Everything slower than a cell: the decision cycle, cognition, learning and the books |
| Corridor | A signed permission to pay: a payee, a limit and a period (MN6) |
| Door | An owner decision that lifts one of today's refusals. Four of them, all closed (Part 2.3) |
| Edge | Expected profit after every cost, as a share of the amount risked |
| Envelope | The signed set of packs, grants and limits a faster lane acts inside (Part 4.3) |
| Fence | One of the three layers that hold the paper boundary today: Terraform, the composition roots, the type system (KN4) |
| Frozen copy | Last quarter's system, kept to compete against (GR5) |
| G0 to G5 | Stages by how much money the system has (Part 13) |
| Gate | A deterministic check that refuses and names its reason |
| Halt | A stop on new risk. It has a named source and a named way to clear it (RK8) |
| Hurdle | The Treasury bill rate. A use of capital that cannot beat it is worse than doing nothing |
| Intent | What a strategy wants. Intents are netted and gated before any order exists (EX3) |
| Judge | The independent tester every change must pass. The system cannot edit it (KN3) |
| Kernel | The small separate program that holds the locks, the books gateway, the door state, the payment rules and the judge's private tests (Part 5) |
| Kill rule | The budget, time limit and sample after which a way to earn is stopped (MN4) |
| L0 to L5 | The six time lanes: Reflex, Coordinated, Tactical, Cognitive, Research, Evolution (Part 4) |
| Layer | One buildable thing with one entry in this document |
| Legal page | The written rules for one route to money, with sources, limits and a review date (MN9) |
| Lock | One of five things the system cannot change about itself (Part 2.2) |
| Loss number | The most the system may ever lose of money the owner put in. Only the owner sets it |
| Pack | A signed, versioned bundle: a `ModelPack` or a `StrategyPack` (VS5) |
| Paper boundary | The rule, held by three fences, that no real order is ever sent (KN4) |
| Plane | A group of layers that answers one question |
| Point in time | What could have been known at a given instant, and nothing later (PE4) |
| Predicted range | The 90% interval written down before the result is seen |
| Proof ladder | The rungs a strategy climbs from idea to full size, each with its own evidence (VS4) |
| Register | The requirement files under `docs/blueprint/`, one row for each requirement and its status |
| Shadow | Making real decisions on live data and recording them without acting |
| Trial | One test of one idea. Every trial is counted, so that a result is judged against how many were tried (KN3) |
| Twin | A simulated venue used to test a decision before it is taken (CO9) |
| Two times | The instant a thing was true and the instant it could be known |
| W | The money the owner could withdraw (Part 1.2) |
| W1 to W13 | The ways to earn (Part 13) |
| Zone | Reader, Builder, Money or Kernel: what a process may touch (PL7) |

## Appendix E. What earlier editions held that reads differently here

ADR 0769 keeps every engine and capability of the earlier editions in scope. Cost,
difficulty or lack of an early use can move one later. It cannot remove one. So this
table removes nothing: it says what comes later, what takes another form, and what
this text would change in v14.0 if the owner agrees.

| Item | Where it was | Here | Why |
|---|---|---|---|
| Managing other people's money: an investor portal, customer mandates, fee schedules, money state for each user | v10.1 sections 1 and 40. v13.0 section 34.7, where it was already blocked | **Later.** No layer designs it yet. Until then the system trades only what the legal person owns and sells products and services (Part 13) | It needs a licence, and it puts other people's capital behind a system with no record |
| A service plane on Kubernetes in every region | GCP v3.0 section 8 | **Later.** One small runtime first, regional cells when income pays for them (PL1) | The tree already chose warm binaries on Cloud Run, one execution node for each region on Compute Engine, and one cluster that runs only the GitOps control plane. At small capital even that waits |
| Quantum as a plane of its own and a profit centre | v10.1 sections 23 and 24. v12.0 section 11. v13.0 section 36 | **Another form.** One of the eight engines, held by DE4 in L4 with a classical baseline every run | No measured benefit has been shown. A plane that everything routes through would make the system depend on it |
| A daily profit target, with reviews of days that missed it and a daily quota of exploration | v13.0 section 43 | **Another form, as v14.0 decided.** A daily report of what W did and why (MN4). The daily close and the conduct rules stay | One day is mostly noise. A quota pushes a system into trades on days that offer none |
| An approval queue for each action | v10.1 section 39. v13.0 sections 34 and 38 | **Another form, as v14.0 decided.** Doors, switches, locks and the owner's numbers. Signed corridors for payments stay (MN6) | Approval does not scale, and the owner's attention is the scarcest resource in the design |
| Rust as the only language for every application | v10.1 section 2.1 | **Another form, as v14.0 decided.** Rust for the money core, any language behind a tested boundary elsewhere, once the owner accepts it (GR8, D9) | The money core gains from one audited language. A scraper or a notebook does not |
| A credential vault inside the kernel | v14.0 section 70 | **A proposed change to v14.0 (D15).** The cloud secret store, credentials as files, used only in the Money zone (MN7) | A kernel that holds credentials is larger, and it becomes the one prize worth stealing |
| The label "financial superintelligence" | The title of v12.0 | **Another name.** v14.0 section 73.1 says what the platform is, and Part 17.6 scores it | It names an aspiration. Nothing can be built or tested against it |
| Speeds S1 to S6, and the IDs P1 to P13 used twice | v14.0 sections 47, 65 and 71 | **Another name.** Lanes L0 to L5, ways W1 to W13, perception layers PE1 to PE11 | Two names for one thing, and one name for two things |

A requirement of an earlier edition that this text does not mention still stands, in
the order Part 18.3 gives.
