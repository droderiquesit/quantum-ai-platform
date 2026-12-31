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
