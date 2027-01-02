# Algorik product requirements

Status: draft for the owner's review, 2027-01-01. Revised the same day after the blueprint was redesigned with Part X. Target: `docs/blueprint-v4.md` (version 4, with Part X). This document says why, for whom and how success is judged. Detailed behavior is in the feature specifications under `specs/`. What exists today is in [AUDIT.md](AUDIT.md).

## 1. Mission and problem

**Mission (blueprint §7.1).** Turn evidence into decisions that make the enterprise durably worth more, without risking what cannot be replaced, and get better at it.

One owner with limited money and time faces decisions whose stakes differ ten-thousandfold: a software bill, a product, a company purchase. Good analysis is scarce, and the worst losses come from acting on something nobody checked. Algorik finds and checks evidence, proposes, calculates, and carries out only what a person authorized. It keeps the record that shows whether it was right.

**Vision (blueprint §52).** Think globally. Reason regionally. Execute locally. Learn continuously. Evolve collectively. One enterprise with six ways to create value: investing, trading and market services, companies, products, commerce, and treasury. They are compared on the same terms, and none of them is "the" product.

**What is different from today.** The code in this repository is a trading research platform. The blueprint's target is wider: an enterprise that invests and trades in all markets, buys and improves businesses, builds products, trades goods and allocates capital among them, with regional intelligence, rival models and one working environment for its owner. Paper trading is one of its seven environments, not its purpose. In the smallest profile, research into trading gets about a tenth of discretionary effort at the start; that sets the order of use, not the scope.

## 2. Users and what success changes for them

| User | Decides | Success means |
|---|---|---|
| Owner | Mission, capital, every protected activity, when to stop | Can see the true state, decide from a phone in minutes, and refuse or stop with certainty |
| Steward (economic, risk, evidence, intelligence, evolution, platform, assurance) | Daily operation of one area | Is told what needs attention and why, and can show the work |
| Adviser or independent reviewer | The second approval, a professional opinion, an audit sample | Reads the same record the decision rests on |
| Successor | Keeping obligations met if the owner cannot | Reaches the obligations and can do only what the owner wrote down |
| Manager of an owned company | That company's decisions | Gets useful plans and verified savings without exposing its data to sister companies |
| Engineer or coding agent | How one bounded change is built | Can start from one issue and one specification |

In the smallest setup one person holds every role. Delays, a challenge from another model and outside people then give what independence there is. A second device proves only that the owner meant it.

## 3. Scope

**In scope**: the twenty-seven outcomes in section 5, at the blueprint's Solo profile first. Designed, built, switched on and proven are four different things; this document only orders the design.

**Not in scope**

- Switching on real execution. The blueprint designs it (chapter 58) and keeps it off (`INV-17`). The rule in force, ADR 0003, refuses it in code. `ALG-EXECUTE` builds and proves the controls on simulated venues; a real connection needs `OD-LIVE` and a specification of its own.
- A foundation model of our own, until the conditions of §16.7 hold. A quantum computer of our own, a blockchain of our own, and a general multi-cloud layer (§3.12). Renting quantum time is an experiment behind `OD-QACCESS`.
- Software that signs, applies for credit, opens accounts or moves money at a bank. People do those.
- Regulated advice to others, and anything listed in §7.10.

**Operating modes**: normal, and four halt states (`H1` cautious, `H2` effects suspended, `H3` cognition suspended, `H4` dormant). Today investment activity runs on paper only, in every mode. The blueprint's seven environments, from research to production, are labels on every record (`ALG-EXECUTE`).

**Constraints**: Google Cloud through Terraform; Rust core with a TypeScript browser layer; an allow-list for dependencies; no service-account keys; monthly cost ceilings from $100 to $1,000 for Solo. The blueprint names the cloud but not the language. Rust is this repository's standing decision; Python for the laboratory and two phone languages are proposals (`OD-LANGS`, `OD-MOBILE`).

**Outside systems**: banks, brokers, accountants and lenders (read-only feeds or people), licensed data providers, model providers, the source repository, email. Each is replaceable and none can block a halt.

## 4. Journeys that cross features

| ID | Journey | Result | When it goes wrong |
|---|---|---|---|
| `PJ-01` | **One decision, end to end.** A question is asked; evidence is gathered; claims are made and challenged; a proposal is compared with doing nothing; limits are checked; the owner approves; the effect happens once; the receipt is matched; the outcome is scored | One trace from question to outcome | Any missing link stops it before the effect and says which link |
| `PJ-02` | **Stop.** The owner presses halt on the phone | Effects stop in 5 seconds; everything confirms in 60 | If the message channel is down, a direct check still stops effects |
| `PJ-03` | **Should I buy this company?** A candidate is found, screened, examined document by document, valued and financed on paper | A maximum price with the reason it is the maximum, or a reasoned no | Missing proof of cash, debt, title or identity blocks the offer |
| `PJ-04` | **Is this edge real?** A hypothesis is registered, tested on past data as it was known then, and run on paper | A verdict corrected for every trial ever run | Looking ahead in time, or an unregistered variant, voids the result |
| `PJ-05` | **Get better.** A gap is found, a change is built, evaluated by something it cannot see, released and watched | An improvement with a measured effect, or a recorded failure | It rolls back within 5 minutes |
| `PJ-06` | **Meet an obligation.** A payment falls due; cash was reserved; the owner pays from an approved list; the bank line matches | Nothing is missed and nothing is paid twice | It survives an outage through an offline copy |
| `PJ-07` | **Recover.** A database or a region is lost | Identity, halt control, ledger and obligations return first, in that order | Warrants not yet used are void |
| `PJ-08` | **Ask from a phone.** The owner asks a question in plain words | An answer with its evidence, its age and how sure it is | A sentence is never taken as permission |
| `PJ-09` | **A region alone.** The link to the center is cut for a day | The region keeps working on simulated venues inside limits that narrow, then reports what it did and learned | When its limits end it only reduces and closes |
| `PJ-10` | **A plan with five legs.** An edge is found, valued with its failures, reserved and carried out on simulated venues | A result compared with the forecast, leg by leg | Each half-finished state has an action stored in advance |
| `PJ-11` | **Learn from it.** A result is split into skill, costs, mistakes and luck | A small, tested change inside fixed bounds, or a recorded "no lesson" | A lesson whose promise fails is undone |
| `PJ-12` | **Follow one thread.** On a desk with several windows, the owner goes from an event to the positions, the evidence and a drafted question | Everything about one thing side by side, on one clock | A panel that fails says so, and the others go on |

## 5. Product outcomes

Each outcome has one specification. Atomic requirements (`FR-…`) and acceptance scenarios (`AC-…`) live there.

| ID | Key | Outcome | Domain | Blueprint components |
|---|---|---|---|---|
| `PO-01` | `ALG-AUTH` | A person decides what may happen, and can stop it | Guard | `AU-01`–`07`, `XP-04` |
| `PO-02` | `ALG-EFFECT` | Exactly what was authorized happens, once, with a receipt | Guard | `EF-01`, `EF-02`, `EF-04`–`06` |
| `PO-03` | `ALG-LEDGER` | The owner knows what is held, owed and promised | Own | `EC-01`–`03`, `EC-18`, `EC-19` |
| `PO-04` | `ALG-EVIDENCE` | Outside information arrives lawfully, checked and timed | Know | `EV-01`–`06`, `EV-12`, `EV-13` |
| `PO-05` | `ALG-MEMORY` | What was known, and when, can be recalled with its source | Know | `EV-07`–`11`, `EV-14` |
| `PO-06` | `ALG-INQUIRY` | Questions worth answering get answered within a budget | Know | `CG-01`–`04`, `CG-13` |
| `PO-07` | `ALG-BELIEF` | Claims and forecasts are scored and corrected | Know | `CG-05`, `CG-08`, `CG-12` |
| `PO-08` | `ALG-LAB` | Hypotheses survive an honest attempt to kill them | Know | `CG-06`, `CG-07`, `CG-09`–`11` |
| `PO-09` | `ALG-INVEST` | An edge is proven on paper before anyone believes it | Know | `EC-06`, `EC-07`, `EC-15` |
| `PO-10` | `ALG-ALLOC` | Every use of money and attention is compared with doing nothing | Own | `EC-04`, `EC-05`, `EC-16` |
| `PO-11` | `ALG-ACQUIRE` | The owner knows the most a business is worth, and why | Own | `EC-08`–`11`, `EC-17` |
| `PO-12` | `ALG-OPERATE` | Owned companies improve without being mixed | Own | `EC-13`, `EC-14` |
| `PO-13` | `ALG-VENTURE` | Products are tested with customers and stopped early | Create | `EC-12` |
| `PO-14` | `ALG-EVOLVE` | The enterprise improves itself without promoting its own work | Evolve | `EL-01`–`09` |
| `PO-15` | `ALG-ASSURE` | Something separate proves the controls work | Guard | `AS-01`–`07` |
| `PO-16` | `ALG-COMMAND` | One person sees, asks and steers from a phone | All | `XP-01`–`03`, `XP-05` |
| `PO-17` | `ALG-PLATFORM` | Everything runs privately, observably and recoverably | Guard | `FN-01`–`11` |
| `PO-18` | `ALG-REGION` | Regions think and act on their own, inside limits that age | Act | `CG-14`–`16`, `AU-09`, `FN-13` |
| `PO-19` | `ALG-TOURNEY` | Rival models answer blind, and the mix must beat the best of them | Know | `CG-17` |
| `PO-20` | `ALG-REFLEX` | Fast decisions are compiled, bounded and never wait | Act | `CG-18`, `EC-22`, `EV-15`, `EV-16` |
| `PO-21` | `ALG-QUANTUM` | Quantum and classical methods compete on the same problem, honestly labelled | Know | `CG-19` |
| `PO-22` | `ALG-EXECUTE` | Every control for real execution is proven on simulated venues | Guard | `AU-08`, `AU-10`, `EC-25`, `EF-03`, `EF-07`, `EF-08`, `FN-12` |
| `PO-23` | `ALG-PLANS` | Plans of 2 to 20 legs are valued with every way they can fail | Act | `EC-20`, `EC-21`, `EC-26` |
| `PO-24` | `ALG-MARKETS` | All markets, hedges and goods use one set of records | Act | `EC-23`, `EC-24` |
| `PO-25` | `ALG-SHELL` | One working environment shows and steers the whole enterprise | All | `XP-06`–`09` |
| `PO-26` | `ALG-MOBILE` | The phone is a full instrument, and outsiders have their own rooms | All | `XP-10`, `XP-11` |
| `PO-27` | `ALG-LEARN` | Results change the future only when they survive a test for luck | Evolve | `EL-10` |
| `PO-28` | `ALG-EXPAND` | Chances nobody listed are found, ticketed, and grown inside a signed mandate | Evolve | `EL-11` |
| `PO-29` | `ALG-TREASURY` | One Capital Manager knows each strategy, sends the right amount where it is needed from where it is not, all day, inside a signed mandate, with low cost and tax | Own | `EC-27` |

## 6. Rules every feature obeys

1. **No live order.** No feature connects to a live venue, and none can be switched to one. Designs and controls for it are tested against simulated venues only, until `OD-LIVE`.
2. **Effects need a warrant.** Only `ALG-EFFECT` acts outward, and only on a warrant from `ALG-AUTH`.
3. **Numbers come from calculation.** A model never produces a figure that is shown, limited or paid.
4. **Unknown means no.** An unset owner parameter, a stale input or an unreadable control denies.
5. **Time is part of every fact.** Each record says when it was true and when it became known.
6. **Every refusal explains itself.** It names the rule, the input and what would change the answer.
7. **Doing nothing is an option** with a computed value in every proposal.
8. **Companies stay separate.** One company's data is unreachable from another's.
9. **Honest display.** Paper, simulated, stale, partial and uncertain results are marked as such.
10. **Money kinds never mix**: operating cost, advisory cost, investment capital, acquisition capital, protected reserve.
11. **Fast never waits for slow.** A fast path holds everything it needs, or it does nothing.
12. **Say what computed it.** Ordinary computer, quantum-inspired, quantum simulation or quantum hardware: the label travels with the result.
13. **Nobody grades their own rival.** Models answer before they see each other, and lessons pass the same gate as any change.

## 7. How success is measured

No baseline has been measured. Targets marked *design* are the blueprint's proposals. The owner has not approved them.

| ID | Measure | Definition and population | Target | Evidence and period | Measured by | Ways to game it |
|---|---|---|---|---|---|---|
| `PM-01` | Unauthorized effects | Receipts without a matching warrant, all effects | 0 (*design*) | Reconciliation, daily | `ALG-ASSURE` | Not recording receipts; offset by outside statements |
| `PM-02` | Halt works | Drills where effects stop in 5 s and all confirm in 60 s | 100% (*design*) | Monthly drill | `ALG-ASSURE` | Announced drills; some are unannounced |
| `PM-03` | Decision reproducible | Sampled decisions rebuilt from records alone | 100% of sample (*design*) | Monthly sample | `ALG-ASSURE` | Choosing easy samples; sampling is random |
| `PM-04` | Calibration | Gap between stated and observed frequency, per domain with 30 or more resolved forecasts | 10 points or less (*design*) | Rolling | `ALG-BELIEF` | Easy or vague forecasts; paired with resolution rate |
| `PM-05` | Realized value | Cash received above full cost, by engine | Not set: owner decision | Closed ledger months | `ALG-LEDGER` | Counting estimates; only cash counts |
| `PM-06` | Owner attention | Minutes a week spent on decisions and alerts | 300 or fewer (*design assumption*) | Weekly | `ALG-COMMAND` | Hiding alerts; paired with missed-alert count |
| `PM-07` | Cost per decision and month | Platform spend, attributed | Inside the ceiling every month; the ceiling is an owner decision | Provider invoices | `ALG-ALLOC` | Moving cost to another bucket; invoices are reconciled |
| `PM-08` | Regret | Later outcome of accepted, rejected and do-nothing choices | Reported, no target | Quarterly | `ALG-BELIEF` | Not tracking rejections; they are kept |
| `PM-09` | Region alone | Monthly drills in which a cut-off region behaves as written | 100% (*design*) | Monthly drill | `ALG-ASSURE` | Easy drills; the cut time is random |
| `PM-10` | Worth of many models | Gain of the mix over its best single member, after the full cost of all | Above zero, or the extra models stop | Monthly | `ALG-TOURNEY` | Leaving out costs; invoices are used |
| `PM-11` | Forecast of execution | Realized result of simulated plans against the value forecast with failures | Error shrinks by quarter; no target set | Quarterly | `ALG-PLANS` | Kind simulators; they are checked against recorded markets |

Financial results are never promised. The product is judged by whether decisions were authorized, explained, reproducible and scored.

## 8. Data, privacy, law and outside commitments

- A source is used only after its rights record exists. For 30 of the blueprint's 74 source families the terms are still unknown (`UNK-17`).
- Activities that need a professional's written determination stay closed until one exists and is in date (`RL-23`, `UNK-35`).
- Applications, signatures and payments are done by people. Software prepares and records.
- Secrets never enter prompts, logs or memory. Personal data is kept only for a stated purpose and period.
- If a feature fails, the user sees what stopped, what still works and what to do next.

## 9. Gap, order and preservation

[AUDIT.md](AUDIT.md) holds the proof. [DELIVERY-PLAN.md](DELIVERY-PLAN.md) holds the order. Existing tested behavior is kept unless an approved decision retires it. Nothing is removed by this document.

## 10. Open owner decisions

| ID | Question | Affects | Until answered |
|---|---|---|---|
| `OD-LIVE` | Is live financial execution ever wanted? Paper trading is settled by ADR 0003; a yes needs a new decision record first. The blueprint now designs it with five keys and keeps it off. | `ALG-EXECUTE`, `ALG-INVEST`, `ALG-AUTH`, `ALG-EFFECT` | Stays impossible in code. Controls are built for simulated venues only |
| `OD-PARAMS` | Which values does the owner set for the 14 families of parameters in blueprint §7.3, such as capital, largest loss and monthly ceiling? That includes one of three risk settings, Careful, Balanced or Bold (§69.7). | What may be approved, in every feature | Actions that need them are denied |
| `OD-DIRECTION` | Is the blueprint's wider enterprise the product, with the existing trading platform folded in as `ALG-INVEST` and the features from `ALG-REGION` to `ALG-TREASURY`? | Order of work, and what existing code is kept | Planning follows the blueprint; nothing existing is removed |
| `OD-CONSTITUTION` | Ratify the engineering constitution, and which blueprint invariants join it | Every plan's constitution check | Repository rules bind; invariants are marked as proposals |
| `OD-ADR` | Where do new decision records go, now that the register is archived? | Plans that need a recorded decision | Decisions are recorded in the plan's research file |
| `OD-STORE` | Which database holds the deployed records: a new PostgreSQL client, or the Spanner adapter that already exists? | Deployment of `ALG-AUTH`, `ALG-LEDGER`, `ALG-MEMORY` and later features | Development uses the local store; nothing is deployed |
| `OD-OUTREACH` | May approved messages be sent to people outside? ADR 0114 refuses it | `ALG-EFFECT` | The product writes drafts only |
| `OD-AUTOSOURCE` | May free sources with clear terms start without a person? Today's code does this once a person has approved the category; the blueprint does not allow it | `ALG-EVIDENCE` | Software proposes, a person decides. On 2027-01-01 the owner asked for continuous lawful gathering. That favors a yes, but it does not name categories or a spending cap |
| `OD-MANDATE` | What may the platform build, send and spend without asking: which kinds, how much for one idea and in total, how much loss, until when? May it also cover messages to businesses that gave recorded consent, and standard customer terms approved once? Blueprint §36.5 forbids both today. The owner asked for this freedom on 2027-01-01, and the same day set the starting limits: $500 for a first test, $5,000 for one idea, $10,000 in all, a full stop at $3,000 lost, and 90 days counted from the signature. Still open: the kinds of idea and act, the length of a round, the money to wind down, the two questions above, and the signature. These numbers start nothing. | `ALG-EXPAND`, `ALG-VENTURE`, `ALG-EVOLVE` | Finds, ranks and writes tickets on hold. Nothing is built, sent or spent |
| `OD-WALLET` | How much working money may flow by itself, between which of your own places, in which coins, on which chains, and within which limits? One signature on this *flow mandate* (blueprint §68.4) replaces the approval of each transfer. On 2027-01-02 the owner asked for money that moves many times a day through wallets, exchanges and multi-asset banks. Missing: the sum, the places, and the signature. Real money also needs `OD-LIVE` | `ALG-TREASURY`, `ALG-LEDGER`, `ALG-PLANS`, `ALG-EXECUTE` | The engine plans on paper and prepares one list. It sends nothing |
| `OD-EARMARK` | How is profit divided: the share for tax, the share to bank for good, the reserve, the owner and the common pool? On 2027-01-02 the owner proposed to bank 20% and not invest it again (§69.13). Signed once, the labels in the books are set by themselves. Should the money also move by itself? That would first change blueprint §36.4 and §36.5 | `ALG-LEDGER`, `ALG-ALLOC` | The division is calculated and shown. No money moves |
| `OD-BORROW` | May the treasury desk draw by itself on a credit line you have already signed, and up to how much? Finding and comparing loans needs no answer, and signing a loan always stays with a person. On 2027-01-02 the owner asked that the platform can take and follow loans. A yes would first change blueprint §36.5, which forbids new exposure without a person | `ALG-TREASURY`, `ALG-LEDGER`, `ALG-AUTH` | Each draw waits for a person |
| `OD-ERASE` | How is content erased from the sealed event record when the law requires it? | `ALG-MEMORY` | Plans assume a key for each subject that can be destroyed |
| `OD-MODELS` | Which outside model providers may receive which kinds of data, and who is the second provider for challenges? | `ALG-INQUIRY`, `ALG-LAB` | Only public data may leave; a person does the challenging |
| `OD-QUANTUM` | May a quantum-style optimizer stay inside the running decision cycle? It runs there today beside a classical one; the blueprint keeps it in the laboratory | `ALG-LAB` | The switch is built, and today's behavior continues until the owner decides |
| `OD-ACTIVITIES` | Which activities, markets, venues and regions come first? Is an investor portal wanted at all? On 2027-01-01 the owner said yes to prediction markets and sports betting, including DraftKings and FanDuel. The owner wants it worldwide, in any state, country and system. On 2027-01-02 the owner asked that taxes stay low: that needs the tax home and an adviser (§69.8). Still needed: the first places to open, and counsel's answer for each | `ALG-REGION`, `ALG-REFLEX`, `ALG-EXECUTE`, `ALG-PLANS`, `ALG-MARKETS`, `ALG-MOBILE` | Simulated venues and recorded data. Sports and event markets are studied with paper bets; the investor portal stays closed |
| `OD-QACCESS` | Should Google be asked for access to its quantum service? It needs a sponsor there | `ALG-QUANTUM` | Simulation only; no hardware is used |
| `OD-LANGS` | May Python be used in the laboratory image? Google's quantum tools need it, and today's rule is Rust everywhere but the browser | `ALG-QUANTUM` | Only the methods already in the code run |
| `OD-MOBILE` | Build native apps for Android and iOS, or stay with the installed web page? Native means two more languages and two store accounts | `ALG-MOBILE` | The shared core and the installed web page are built first |

## 11. Words

**Claim**: a statement with evidence, a grade and a confidence. **Proposal**: an action with exact parameters, not yet allowed. **Warrant**: permission for one effect, once. **Effect**: anything that leaves the enterprise. **Halt**: an ordered state of stopping. **Envelope**: a standing approval for routine effects. **Candidate**: a proposed change to the enterprise itself. **Paper**: simulated, with no counterparty and no money. **PEOS** and **QIP** are older names for the existing platform; code still uses `qip-`. **Brain**: a responsibility with an owner, inputs and a score, not a program. **Pack**: a compiled, signed piece of knowledge a fast path may use. **Leg**: one trade or step of a larger plan. **Five keys**: activation, legal answer, capital grant, proven strategy and independent check, all needed at once.
