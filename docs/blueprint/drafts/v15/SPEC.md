# SPEC: Master Blueprint v15.0, The Build Edition

Shared by every writer. Read all of it before you write a line.

## 1. What we are making

One document, `ALGORIK | Master Blueprint v15.0, The Build Edition`. It consolidates five
earlier documents into one edition that many parallel sessions can build from:

| Edition | File | What it is best at |
|---|---|---|
| v10.1 | `docs/architecture/algorik-blueprint-v10.1-source.md` | The deepest engineering detail: data model, execution paths, netting, risk gate, small-capital feasibility, cost model, empirical questions |
| v12.0 | `docs/blueprint/source/algorik-master-blueprint-v12.0.txt` | The federation of brains, time lanes, typed contracts between brains, failure model |
| GCP v3.0 | `docs/blueprint/source/algorik-gcp-platform-blueprint-v3.0.txt` | Where and how it runs: regions, fabric, storage, CI/CD, security, resilience |
| v13.0 | `docs/blueprint/source/algorik-master-blueprint-v13.0.md` | Money engine, worldwide ingestion, quantum for profit, frontier AI, release assurance |
| v14.0 | `docs/blueprint/source/algorik-master-blueprint-v14.0.md` | Real-money target, five locks, four doors, earning before trading, self-building; addendum §65 to §72 on layers |

`docs/blueprint/drafts/v15/OUTLINES.txt` lists every section of all five with
its line number. Use it to jump (`sed -n 'A,Bp' file`). The v12.0 and GCP texts are `pdftotext`
output: wide, with page-header lines you can ignore.

The owner asked for "a polished final blueprint I can build" that "details all layers very
deep". **Depth means this:** a builder who reads one layer's entry knows what to build, in what
order, how to prove it works, what it must never do, and what already exists in the tree.

You are writing one Part of that document, or half of one. Other writers are writing the other
Parts at the same time. The orchestrator writes the framing Parts (1 to 4, 17 to 19, appendices)
and assembles.

## 2. Rules for content. These are not negotiable

1. **Target, not state.** The body describes the system as designed, in the present tense. Only
   the "In the tree" row and "Build steps" talk about what exists. No copy is running. Never
   write that something runs in production, is live, or has earned money.
2. **This document opens no fence.** The repository is paper-trading only. Terraform refuses a
   live ceiling, the composition roots refuse one (`AutonomyLevel::deployable`), and `qip-edge`'s
   `Cell` has no live constructor. A layer that would place a real order, move real money, or act
   on the outside world says which door it waits on (Door 1 Earn, Door 2 Books and taxes, Door 3
   Trade, Door 4 Move money) and what it does until then (shadow, draft, simulator). Never
   describe how to get round a fence, a limit, a check, or a provider's terms.
3. **Lock 1 holds everywhere: lawful and honest.** No fake people, reviews or urgency. No market
   manipulation (spoofing, layering, wash trades, painting a price). No non-public information. No
   scraping or sign-up against a provider's terms. No defeating a check meant to keep automation
   out. Accounts only in the legal person's real name. Do not soften these, and do not write a
   tactic that needs one of them.
4. **Deterministic code holds every veto.** A pre-trade check never goes to a model (I2). A
   model's output never sets a size, a limit or a payment by itself (I3). No model or goal widens
   a limit (I8). Learned risk layers may only tighten.
5. **Evidence for tree claims.** A path or a type goes into "In the tree" only if you ran a
   command that showed it exists (`ls`, `git grep -n`). Cite paths and symbol names, never line
   numbers. If you did not find it, say `missing`. Use `git grep`, not `grep -r` (the build
   directory is huge and `grep -r` hangs).
6. **Banned phrases.** A repository test refuses a short list of boasts anywhere under `docs/`,
   even negated or quoted, so they are not repeated here. Read them in
   `no_document_promises_something_the_platform_does_not_do`, in the `documentation` suite.
7. **No new outside facts without a link.** Do not invent statistics, prices, dates or vendor
   capabilities. If you need outside evidence, reuse a link from v14.0 Appendix A. A threshold
   with no source is a starting value chosen by judgement; the front matter says so once, so you
   need not flag each one.
8. **Nothing private.** No secrets, hostnames, project ids, account ids, personal names or e-mail
   addresses. The repository is public.
9. **No model identifiers.** Do not name specific commercial AI models or versions. Write "a
   large rented model" or "a small open-weight model".
10. **Links.** A link checker reads every line of the file, code blocks included. Do not write
    `](` anywhere except in a real Markdown link to `http...`. Do not link to repository files;
    write their paths in backticks instead.
11. **Do not edit the repository.** Write only inside
    `docs/blueprint/drafts/v15/`. Do not run `cargo` (builds are slow and
    another process may be using the target directory). Reading and `git grep` are enough.

## 3. Vocabulary. Use these names and no others

### 3.1 Planes and ID prefixes

| Part | Prefix | Plane | It answers |
|---|---|---|---|
| 5 | KN | Kernel and control | What can never change, and who may change what |
| 6 | PE | Perception | What is out there |
| 7 | CO | Cognition | What it means and what will happen |
| 8 | VS | Valuation and strategy | What it is worth and what could be done |
| 9 | DE | Decision | What to do, and how much |
| 10 | EX | Execution | Doing it at a venue |
| 11 | RK | Risk | What could go wrong, and stopping it |
| 12 | MN | Money | Where every dollar is, and whose |
| 13 | BZ | Business | Earning by useful work |
| 14 | GR | Growth | How the system gets better at all of the above |
| 15 | PL | Platform: runtime and data (PL1 to PL6) | Where it runs and what it is made of |
| 16 | PL | Platform: operating it (PL7 to PL12) | How it is kept safe, seen, released and paid for |

A layer is cited by its ID alone: `PE4`, `RK0`. Never cite an earlier edition's section number in
body text. Earlier sections appear only in a layer's "Sources" row.

### 3.2 Time lanes

| Lane | Name | Time to answer | What runs there |
|---|---|---|---|
| L0 | Reflex | about 10 microseconds to 10 milliseconds | Feed decode, book update, features, small local models, hard limits, order and quote generation. No remote dependency |
| L1 | Coordinated | about 1 millisecond to seconds | Messages between cells, reservations, multi-leg coordination, hedge and unwind |
| L2 | Tactical | seconds to minutes | The decision cycle, portfolio and risk refresh, capital placement, treasury moves |
| L3 | Cognitive | minutes to days | Discovery, evidence, world models, reasoning, simulation, training, strategy search |
| L4 | Research | minutes to days, asynchronous | Quantum and other experimental compute. Advisory. Never blocks anything |
| L5 | Evolution | days to weeks | The factory, the judge, the self-advancement loop: what the system itself becomes |

Rule of lanes: slow lanes set an **envelope**; fast lanes act inside it and never wait.

### 3.3 Other fixed names

- **Locks 1 to 5:** 1 Lawful and honest. 2 Loss floor. 3 Owner's switch. 4 True books. 5 Tested
  change.
- **Doors 1 to 4:** 1 Earn (act outside, receive money). 2 Books and taxes (real income in the
  ledger). 3 Trade (real orders, one venue at a time). 4 Move money (pay and transfer by itself).
  All four are closed today.
- **Autonomy levels, one per ability:** A0 Watch, A1 Shadow, A2 Draft, A3 Small, A4 Normal, A5 Own
  budget.
- **Stages (how much money it has):** G0 to G5.
- **Ways to earn:** W1 to W13 (earlier editions called these P1 to P13; do not use P).
  W1 systematic positions, W2 market making, W3 arbitrage, basis and carry, W4 treasury and idle
  cash, W5 event and prediction contracts, W6 creating and running markets, W7 physical goods, W8
  research and data products, W9 software and tools, W10 contests, bounties and grants, W11
  services, W12 long-term holdings, W13 building, buying and selling assets.
- **Sources of edge:** E1 to E16 (v14.0 section 72).
- **Zones:** Reader, Builder, Money, Kernel. What reads the outside world cannot pay, and what
  pays cannot read it (I15).
- **Invariants:** I1 to I18 as in v14.0 section 62. Cite by number.
- **Shadow:** making real decisions on live data and recording them without acting.
- **Predicted range:** the 90% interval written down before the result is seen.
- **Judge:** the independent tester every change must pass. **Frozen copy:** last quarter's
  system, kept to compete against.
- **Cell:** one regional execution node. **Centre:** everything slower than a cell.
- **Envelope:** the whole signed set a faster lane acts inside. Its parts keep their names below.

### 3.4 Contracts (typed records that cross a plane boundary)

Use these names when one of them fits. They come from v12.0 section 27.

`EvidencePacket`, `BeliefState`, `ModelPack`, `StrategyPack`, `CapitalGrant`, `RiskEnvelope`,
`OpportunityToken`, `LedgerEvent`, `Episode`, `MarketEvent`, `MarketStatePack`, `ReplayManifest`,
`MicrostructureDelta`, `WorldModelState`, `ModelDisagreement`, `SymbolicDerivation`,
`AmbientSignal`, `AttentionEvent`, `GoalSpec`, `InterventionPlan`, `ActionIntent`,
`EffectAttribution`, `GapSignal`, `CurriculumItem`, `BrainSpec`, `ToolSpec`, `KnowledgeDelta`,
`FabricEnvelope`, `StreamPolicy`, `ControlPackAnnouncement`, `MirrorCheckpoint`.

If the tree already has a type for the thing, use the tree's real name and say where it is. If
you need a contract that is in neither list, name it, mark it `// new`, and list it in your
report.

### 3.5 Decisions already made for v15.0. Do not reopen them

1. **Purpose.** One number: the growth rate of money the owner could withdraw (W), after every
   cost and tax. The daily number is a report, not a quota.
2. **Who decides.** Deterministic code holds every veto. Models advise. A model's forecast may be
   one scored input to a calibrated blend.
3. **Whose money.** The system trades only the legal person's own money. It sells products and
   services to customers. It does not manage other people's money; any design for that in an
   earlier edition (investor portal, customer mandates) is out of scope and you leave it out.
4. **Approvals.** No approval queue for each action. The owner decides doors, locks, the loss
   number, the payout account and restarting after a halt. Where two editions give different
   rules for moving money, keep the stricter one.
5. **Runtime.** It starts as one small runtime. The regional-cell design is the shape it grows
   into when income pays for it. Describe both: the lean start first, then the scaled shape.
6. **Quantum.** An optional bench in L4. A classical baseline is computed every time. It is used
   only where a measured benefit is shown against that baseline.
7. **Kernel scope.** The kernel holds the lock policy, the single write path to the books, the
   door state, the payment rules and the judge's private tests. It does **not** hold credentials:
   those live in the cloud secret store, reach a process as files, and are used only inside the
   Money zone. (This corrects v14.0 section 70, which put a vault in the kernel.)
8. **Small samples.** A proof that needs many observations says how many ("Measurable from").
   Until then the layer stays advisory or in shadow. It is neither waved through nor blocked
   forever.

If you find a conflict between editions that this list does not settle, take the more
conservative reading, write it that way, and list the conflict in your report.

## 4. Your Part: structure

Your file is `docs/blueprint/drafts/v15/parts/<file named in your brief>`.
It has exactly this shape (N is your Part number, XX your prefix):

```
## Part N. <Plane name> (XX)

<One paragraph, 3 to 6 sentences: what this plane is for and what goes wrong without it.>

### N.1 Layers

| ID | Layer | It does | Lane | In the tree |
|---|---|---|---|---|
| XX1 | ... | one line | L3 | built and tested |

### N.2 How they connect

<A text diagram in a code block, at most 16 lines, showing the flow between this plane's
layers and the neighbouring planes by ID.>

### N.3 What the register says

<The table printed by tools/reg.py for your domains, then one or two sentences reading it.
Say "measured 2026-12-29".>

### N.4 Done when

<3 to 6 bullets: plane-level conditions that can be checked.>

### XX1 · <Layer name>
...one entry per layer, in ID order, each in the template of section 5...
```

The writer of Part 13 (BZ) has extra sections named in the brief.

**Split planes.** Some planes are written by two writers. Your brief says which half you have.
- The **first-half** writer writes the Part header (the intro, N.1 to N.4) for the **whole**
  plane, then the entries for its own layers. In N.1 list every layer of the plane; for a layer
  you do not write, fill ID, Layer, It does and Lane from the catalogue and the sources.
- The **second-half** writer writes **only** layer entries, starting directly with the first
  `### XXn ·` heading. No Part heading, no N.1 to N.4.
- Everyone: in the N.1 table write the status word you found for your own layers. The
  orchestrator's script overwrites that column from each layer's "In the tree" row, so it only
  has to be right there.

## 5. The layer template

Every layer uses exactly these blocks, in this order, with these bold labels. Aim for 40 to 55
lines per layer, and never more than 60: the whole document has a size budget. Depth comes from
density, not length. One exact sentence beats three loose ones. Go deeper on the layers that
carry money or safety; stay shorter on thin ones. Never pad.

```
### XXn · <Layer name>

| | |
|---|---|
| Lane | <L0..L5; more than one if the layer spans lanes, with what runs where> |
| Takes | <inputs: contract or record names, and the layer IDs they come from> |
| Gives | <outputs: contract or record names, and the layer IDs that use them> |
| Waits on | <a door, an owner decision, or another layer; or "Nothing"> |
| Sources | <earlier edition sections you consolidated, e.g. v10.1 §18; v12.0 §14> |
| In the tree | <status word>. <crate paths and 1 to 3 real symbol names you verified> |
| Register | <register domains that already track this, e.g. R12-CAPITAL> |

**Why it exists.** <One short paragraph: the failure this layer prevents, or what it adds. If the
failure already happened in this repository or is documented in a source, say so.>

**How it works.**
1. <Numbered mechanism, 5 to 10 steps. Concrete: name the algorithm, the data structure, the
   formula, the order of operations. A builder must be able to start from this.>

**Contract.**
<A Rust sketch of the 1 to 3 key types or functions, at most 14 lines, then 2 to 5 bullets of
invariants. Real names where the tree has them (comment `// exists: crate::path`), `// new`
otherwise.>

**State and bounds.** <What it holds, how large it may grow, how long it keeps it. Every working
set has a cap.>

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| ... | ... | <layer ID> |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| ... | <a number or a mutation> | <"Now", or a sample size, or a time span> |

**Build steps.**
- [x] <something that exists, verified>
- [ ] <the next smallest piece; each step fits one working session and ends in a test>
```

The "Sources" row has a fixed form, because a script builds the crosswalk appendix from it. Use
only these edition labels: `v10.1`, `v12.0`, `GCP v3.0`, `v13.0`, `v14.0`. Write top-level section
numbers only, like this: `v10.1 §18, §25; v12.0 §14; GCP v3.0 §7; v14.0 §48`. List a section
only if you read it and used it.

Status words for "In the tree", exactly one of: `built and tested` (code and tests exist and a
binary or the kernel links it), `built, not wired` (code and tests exist, nothing links it),
`partial` (some of it exists), `missing` (nothing found).

Conventions for the Rust sketch, taken from the repository's rules: money is `Decimal`, never
`f64` (statistics may be `f64`); `BTreeMap`/`BTreeSet` wherever order reaches output; fallible
functions return `Result<T>` with `qip_core::error::Error`; no `unwrap()`; no `std::env` outside
`backend/crates/apps`; libraries do no I/O; every call that leaves the process has a timeout.

### A worked example (the Part 9 writer should verify and improve it, not copy it blindly)

```
### DE1 · Feasibility gate

| | |
|---|---|
| Lane | L0 in the cell for each order; L2 at the centre for venue review |
| Takes | A proposed order or one leg of an `OpportunityToken`, the size from DE2, venue rules from EX7 |
| Gives | Accept, or a refusal that names one gate. Refusals go to RK6 and GR5 |
| Waits on | Nothing. It behaves the same in shadow and with real money |
| Sources | v10.1 §18; v12.0 §14, §16 |
| In the tree | built and tested. `backend/crates/libs/qip-contracts/src/feasibility.rs` (`EDGE_GATES`, `DESK_GATES`, `is_withdrawal_echo`); venue review in `backend/crates/runtime/qip-kernel/src/venue_review.rs` (`assess`) |
| Register | R12-CAPITAL, R12-EXEC |

**Why it exists.** At small capital the binding constraint is not speed and not signal. It is
whether a trade can execute at all, and whether its edge survives the fixed costs. Without this
gate the system spends its best forecasts on orders a venue rejects, or on trades whose fee is
larger than their edge.

**How it works.**
1. It runs before the profitability check, because it is cheaper and removes most candidates.
2. It checks, in order: minimum quantity, minimum notional, lot size, tick size, depth at the
   intended size, fee floor, gas or network floor, venue constraints, and whether the centre has
   withdrawn the venue.
3. The first check that fails refuses the order and names its gate. Nothing is rounded or
   clamped unless the venue's own rule says to round.
4. Every refusal is counted by venue and gate. One function writes the window of refusals.
5. The centre reviews that window. A venue that accounts for most refusals is withdrawn, and
   returns only when the evidence ages out.
6. A multi-leg trade passes only when every leg passes at its own venue.

**Contract.**
```rust
// exists: qip_contracts::feasibility
pub const EDGE_GATES: [&str; 9];
pub fn is_withdrawal_echo(gate: &str, venue: &str, withdrawn: &BTreeSet<String>) -> bool;
// new
pub struct FeasibilityVerdict { pub refused_by: Option<&'static str>, pub size: Decimal }
```
- A gate name is a constant, never a formatted string, so the metric's label set stays bounded.
- Exactly one function adds to the refusal window a venue is withdrawn on.
- A withdrawn venue is never a candidate for a second withdrawal.

**State and bounds.** One rule table per venue, refreshed by EX7. One refusal window at the
centre, capped by count and by age.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Venue rules are older than their freshness limit | Refuses every order at that venue | RK6 |
| The refusal window has two writers | A test fails the build | KN3 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Every gate fires | A fixture breaches each gate and is refused under that gate's name; deleting the check fails the test | Now |
| Refusals were right | Refused orders, scored counterfactually by CO6, did no better than accepted ones after costs | 200 refusals |

**Build steps.**
- [x] Gate constants and the withdrawal-echo rule
- [x] Refusal counting and venue review
- [ ] Withdrawal-economics check at the centre
- [ ] Counterfactual scoring of refusals
```

## 6. Style

- Plain English. Short sentences. Active voice. Present tense for the design.
- The voice of v14.0: read its sections 44 to 46 before you write, and match it.
- Define a term once and keep using the same word. No synonyms for variety.
- No hype: not "superintelligence", "revolutionary", "world-class", "cutting-edge".
- Numbers carry units. Money is in US dollars.
- Tables for lists of like things. Numbered lists for mechanisms. Bullets for invariants. No
  nested bullets.
- Wrap prose at about 96 columns. A table row stays on one line.
- Refer to layers, lanes and invariants by ID.
- Write "the owner" for the person who owns the system. Never a name.

## 7. Tools

Run from `/home/user/quantum-ai-platform`.

- `python3 docs/blueprint/drafts/v15/tools/reg.py R12-DATA R12-TICK` prints
  the register table for those domains. Paste its output into your N.3.
- `docs/blueprint/drafts/v15/tools/wired.sh qip-prediction qip-twin` says
  whether each crate exists, how many source and test files it has, and which binary or kernel
  links it. "linked by: NOTHING" means `built, not wired`.
- `git grep -n 'pub struct \|pub enum \|pub trait \|pub fn ' -- backend/crates/<group>/<crate>/src`
  lists a crate's public surface. Read enough of a crate to state truthfully what it does.
- The 66 crates are under `backend/crates/{agents,apps,edge,libs,quant,runtime,services,tests}`.
- The repository's rules are in `CLAUDE.md` and `.claude/rules/`. Read the ones your brief names.

## 8. What to hand back

Your final message is a short report, not the Part itself:

1. The file you wrote and its line count.
2. Each layer ID with its "In the tree" status word.
3. Every conflict between editions you met and how you settled it.
4. Every contract name you introduced that is not in section 3.4.
5. Anything you could not verify, or a source section that was too thin to build from.

Before you finish, check your own file: every layer has all eight blocks; no banned phrase; no
`](` outside an `http` link; every layer ID you cite exists in the catalogue below.

## 9. The catalogue: every layer in v15.0

| ID | Layer |
|---|---|
| KN1 | The five locks and the policy store |
| KN2 | The books gateway: one append-only write path |
| KN3 | The judge and the trial ledger |
| KN4 | Doors, ceilings and the paper boundary |
| KN5 | The autonomy ladder |
| KN6 | The owner's switch, continuity and safe mode |
| KN7 | Identity and decision authority |
| PE1 | Source discovery and scouting |
| PE2 | Lawful acquisition and licence decisions |
| PE3 | Fetch, parse and normalise |
| PE4 | Two-time records and the point-in-time store |
| PE5 | Data quality and poisoning defence |
| PE6 | Entity resolution and ontology |
| PE7 | Evidence, provenance and truth |
| PE8 | Market feeds, sequencing and order-book reconstruction |
| PE9 | Tick lake and deterministic replay |
| PE10 | Features and learned representations |
| PE11 | Attention and active acquisition |
| CO1 | World-model federation |
| CO2 | Memory |
| CO3 | Belief state and uncertainty |
| CO4 | Forecasting |
| CO5 | Causal inference |
| CO6 | Counterfactual learning |
| CO7 | Hypothesis generation |
| CO8 | Reasoning and the specialist panel |
| CO9 | Simulation, twins and adversaries |
| CO10 | Ambient model mesh |
| CO11 | Causal agency and intervention planning |
| CO12 | The cognitive loop and planning |
| VS1 | Valuation engines |
| VS2 | Asset and market coverage |
| VS3 | Strategy language and grammar |
| VS4 | Strategy lifecycle and the proof ladder |
| VS5 | Model and strategy foundry |
| VS6 | Model portfolio, gateway and cost router |
| VS7 | Sources of edge |
| VS8 | Opportunity fusion |
| DE1 | Feasibility gate |
| DE2 | Sizing |
| DE3 | Portfolio construction and optimisation |
| DE4 | Quantum-assisted optimisation and its entry test |
| DE5 | Capital bank, grants and envelopes |
| DE6 | Allocation across strategies and ways |
| DE7 | Path selection and routing |
| EX1 | The regional cell |
| EX2 | Strategy execution at scale |
| EX3 | Intent netting |
| EX4 | Order lifecycle and quoting |
| EX5 | Market making and market creation |
| EX6 | Reflex mesh and multi-leg arbitrage |
| EX7 | Venue adapters and onboarding |
| EX8 | Reconciliation, dispersion and settlement |
| EX9 | Position lifecycle and divestment |
| EX10 | Event and prediction markets |
| RK0 | Hard limits and the unified risk gate |
| RK1 | Exposure and hierarchical aggregation |
| RK2 | Tail risk |
| RK3 | Stress and scenarios |
| RK4 | Model and data risk |
| RK5 | Regime |
| RK6 | Outside risk |
| RK7 | Watching the risk stack |
| RK8 | Halts, the kill switch and degradation |
| MN1 | Ledger and state of truth |
| MN2 | Real and simulated money kept apart |
| MN3 | Cost-to-edge accounting |
| MN4 | Profit attribution and kill rules |
| MN5 | Treasury and the money order |
| MN6 | Wallet, corridors and payments |
| MN7 | Accounts, access and credentials |
| MN8 | Tax and the accounting close |
| MN9 | Company, law and conduct |
| BZ1 | Demand |
| BZ2 | Offer |
| BZ3 | Build |
| BZ4 | Reach |
| BZ5 | Sell |
| BZ6 | Serve |
| BZ7 | Keep |
| BZ8 | Supply |
| BZ9 | Account |
| BZ10 | Comply |
| BZ11 | Portfolio of businesses |
| BZ12 | Buying businesses |
| GR1 | Self-model |
| GR2 | Trust weighting and meta-learning |
| GR3 | Drift watch |
| GR4 | Curriculum and active learning |
| GR5 | Continuous learning and evaluation |
| GR6 | Intelligence expansion engine |
| GR7 | Own weights and distillation |
| GR8 | The factory: building itself |
| GR9 | Healing itself |
| GR10 | The self-advancement loop |
| PL1 | Runtime topology: lean start to regional cells |
| PL2 | Binaries and composition roots |
| PL3 | Event and control fabric |
| PL4 | Canonical data model and contracts |
| PL5 | Storage and retention |
| PL6 | Network, regions and failure domains |
| PL7 | Security, zones and trust |
| PL8 | Observability and SRE |
| PL9 | CI/CD, supply chain and release assurance |
| PL10 | Reliability, disaster recovery and game days |
| PL11 | Experience: owner's page, console and explanation |
| PL12 | Cost, capacity and FinOps |

Boundaries between neighbours, so two writers do not write the same thing:

- RK8 is about trading halts and how decision capability degrades. PL10 is about platform
  failure domains, backups, recovery and drills.
- MN3 charges each cost to what caused it and puts it in the profit and loss. PL12 is the
  infrastructure cost model, budgets and capacity.
- KN3 is the judge as an authority (what it holds, why it cannot be edited). GR8 is the factory
  that submits changes to it. VS4 is the proof ladder a strategy climbs.
- PE8 and PE9 are market data. PE1 to PE7 are world data. PE10 turns both into features.
- CO9 simulates markets. DE3 optimises portfolios. EX1 runs them at a venue.
- MN7 is accounts and credentials. KN7 is who may ask for what.
- GR5 trains and evaluates models. VS5 is the foundry that packages them into `ModelPack` and
  `StrategyPack`. GR7 compiles slow answers into fast ones.
- BZ9 and BZ10 are the business's use of MN8, MN9: keep them short and point to MN.
