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
