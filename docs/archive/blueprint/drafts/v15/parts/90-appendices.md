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

@@CROSSWALK@@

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
