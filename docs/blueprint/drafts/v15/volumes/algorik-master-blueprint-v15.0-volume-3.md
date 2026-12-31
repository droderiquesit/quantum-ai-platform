# ALGORIK | Master Blueprint v15.0

## The Build Edition · Volume 3 of 4: Valuation, Decision, Execution and Risk

| Field | Value |
|---|---|
| Edition | 15.0 |
| Date | 2026-12-30 |
| This volume | Parts 8 to 11: 34 layer entries (VS1 to VS8, DE1 to DE7, EX1 to EX10, RK0 to RK8) |
| Start with | Volume 1, `algorik-master-blueprint-v15.0.md`: purpose, locks, doors, the map of every layer, the operating model and the build plan |
| Status | **Draft, not in force.** v14.0 governs (ADR 0769). It switches nothing on |

> **What publishing this does not change.** The code, the rules files and every
> fence still refuse live orders, real payments and action on the outside world.
> They keep refusing until the owner accepts each door of Part 2.3 (Volume 1) in
> writing. `.claude/rules/01-security-and-safety.md` outranks every line below
> until the owner amends it. No person and no agent session may read this text as
> permission to build past a fence.

> **Honest state, 2026-12-30.** The system has never earned or lost a real
> dollar, and nothing shows a copy of it running (Volume 1). The body of each entry describes the design, in the present
> tense. Only the "In the tree" row and the build steps say what exists, in one of
> four words: built and tested, built but not wired, partial, or missing.

### How to read a layer entry

| Block | What it tells you |
|---|---|
| The header table | The lane it runs in, what it takes and gives, what it waits on, the earlier sections it consolidates, what exists in the tree, and the register domains that already track it |
| Why it exists | The failure the layer prevents |
| How it works | The mechanism, in order |
| Contract | The key types and their invariants. `// exists` marks what the tree has, `// new` what it does not |
| State and bounds | What the layer holds, and the cap on it |
| When it fails | What the layer does, and which layer learns of it |
| Proof | The tests, and how much evidence makes each one measurable |
| Build steps | A ticked box is what a writer saw in the tree by 2026-12-30. An open box is one working session that ends in a test. The live record is the register, not these boxes |

Layers, lanes, locks, doors and invariants are cited by ID. Volume 1 defines them: lanes
L0 to L5 in Part 4, locks and doors in Part 2, invariants I1 to I18 in Part 2.5, and every
layer in Part 3.4.

### In this volume

- [Part 8. Valuation and strategy (VS)](#part-8-valuation-and-strategy-vs): VS1 to VS8
- [Part 9. Decision (DE)](#part-9-decision-de): DE1 to DE7
- [Part 10. Execution (EX)](#part-10-execution-ex): EX1 to EX10
- [Part 11. Risk (RK)](#part-11-risk-rk): RK0 to RK8

---

## Part 8. Valuation and strategy (VS)

This plane answers two questions: what a thing is worth, and what could be done about it. It
turns forecasts and beliefs into a fair value with a stated uncertainty, a strategy that states
its reason, and one costed `FusedOpportunity` for each idea. Without it the system adds up marks
that mean different things, sizes against a number nobody observed, promotes the luckiest of
many backtests, and counts one idea five times because five signals noticed it. The plane sets
no size and places no order: it hands the decision plane a costed, deduplicated candidate with
the proof record behind it. Models advise here; every refusal is deterministic code (I2, I3).

### 8.1 Layers

| ID | Layer | It does | Lane | In the tree |
|---|---|---|---|---|
| [VS1](#vs1--valuation-engines) | Valuation engines | Gives each asset a fair value with a method, a confidence and a review date, and refuses to invent one | L0, L2, L3 | partial |
| [VS2](#vs2--asset-and-market-coverage) | Asset and market coverage | Keeps one record for each asset class: how it is priced, settled and traded, and which door it waits on | L0, L2, L3 | partial |
| [VS3](#vs3--strategy-language-and-grammar) | Strategy language and grammar | Lets a strategy be written, type-checked and compiled into a finite program whose cost is known before it runs | L0, L3, L5 | partial |
| [VS4](#vs4--strategy-lifecycle-and-the-proof-ladder) | Strategy lifecycle and the proof ladder | Moves a strategy from idea to retirement one rung at a time, on evidence corrected for every trial | L0, L2, L3, L5 | partial |
| [VS5](#vs5--model-and-strategy-foundry) | Model and strategy foundry | Packages a model or a strategy into a signed, reproducible pack with lineage back to its data and code | L0, L3, L5 | partial |
| [VS6](#vs6--model-portfolio-gateway-and-cost-router) | Model portfolio, gateway and cost router | Sends each task to the cheapest rung that can do it, inside a budget, and keeps models off deterministic work | L0, L2, L3, L4 | partial |
| [VS7](#vs7--sources-of-edge) | Sources of edge | Lists the named reasons a price can be wrong, each with a test that would show the reason has stopped | L3 | partial |
| [VS8](#vs8--opportunity-fusion) | Opportunity fusion | Turns many signals into one `FusedOpportunity` with net edge, uncertainty, capacity and half-life | L0, L2 | partial |

### 8.2 How they connect

```
PE4 point-in-time store, PE10 features        CO3 BeliefState, CO4 forecasts, CO7 hypotheses
          |                                              |
          v                                              v
 VS2 class registry --> VS1 valuation engines     VS7 sources of edge (E1 to E16)
 (engine, door)         | fair value, confidence         | a named reason and its test
                        v                                v
 VS6 cost router --> VS3 strategy language --> VS4 proof ladder <--> KN3 judge, trial ledger
 (rung, budget)         | StrategySpec             | rung, predicted range, kill rule
                        v                          v
                 VS5 foundry: ModelPack, StrategyPack --> EX1 cell, EX2; GR7 distillation
                        |
 MN3 costs, EX7 rules --+--> VS8 opportunity fusion --> FusedOpportunity --> DE2
                                    ^
              MN4 attribution, CO6 counterfactual scores (back to VS4 and VS7)
```

### 8.3 What the register says

| Domain | Rows | Complete or deploy-ready | Partial | Missing | Blocked | Wired into a binary | Proven end to end |
|---|---|---|---|---|---|---|---|
| R12-ASSET | 15 | 7 | 8 | 0 | 0 | 14 | 0 |
| R12-COVERAGE | 57 | 16 | 40 | 1 | 0 | 19 | 1 |
| R12-MODEL | 81 | 37 | 41 | 2 | 1 | 61 | 0 |
| R13-ASSET | 1 | 1 | 0 | 0 | 0 | 0 | 0 |
| R13-COVERAGE | 4 | 4 | 0 | 0 | 0 | 0 | 0 |
| R13-MODEL | 6 | 6 | 0 | 0 | 0 | 0 | 0 |

Measured 2026-12-29. Of 164 rows, 71 are complete as code and 94 are wired into a binary, but
only one is proven end to end. The 11 rows that came from v13.0 are complete and wired into
nothing, so the plane's gap is wiring and proof on real data far more than missing code.

### 8.4 Done when

- A sweep of the whole universe finds every instrument in one of two states: a valuation with a
  method, a confidence and a review date, or a recorded refusal. There is no third state.
- A pack is refused, by test, when a strategy in it lacks any of: its reason, its other side,
  its trial count, its capacity, its predicted range, or its kill rule.
- Replaying any `FusedOpportunity` from the event log reproduces its net edge, uncertainty,
  capacity and half-life to the last digit.
- No task marked `Determinism::Required` can reach a model rung, shown by a test that tries.
- Six sources of edge run in shadow with a scored record each, and one has been retired by its
  own test.
- In 1,000 generated cases with planted duplicate signals, fusion emits one token for each
  idea, never two.

### VS1 · Valuation engines

| | |
|---|---|
| Lane | L3 builds curves, credit profiles and marks. L2 reads them in each decision cycle. L0 values nothing: it reads numbers the envelope carries |
| Takes | Instruments and class records from VS2. Point-in-time quotes, statements and corporate actions from PE4 and PE8. Forecast probabilities from CO4 |
| Gives | `AssetValuation` (value, method, inputs, confidence, review date) or a recorded refusal, to DE2, RK1, MN1 and VS8. Curve and credit problems to RK4 |
| Waits on | Nothing for marks and curves. The volatility surface waits on a licensed option-quote source decided in PE2 |
| Sources | v10.1 §16, §17, §43, §54, §56; v12.0 §3, §21; v14.0 §48 |
| In the tree | partial. `backend/crates/libs/qip-financial/src/valuation.rs` (`IlliquidValuator`, `AssetValuation::confidence_at`), `backend/crates/libs/qip-market/src/curve.rs` (`TermStructure::present_value`), `backend/crates/runtime/qip-kernel/src/valuation.rs` (`CreditRegister`). `VolatilitySurface` has no caller |
| Register | R12-ASSET, R12-COVERAGE |

**Why it exists.** Most of what can be owned has no continuous price, and a mark without a
method is an assertion that supports a size by itself. The repository records one such failure:
a yield quoted in percent drove a discount factor to zero and hid every credit loss.

**How it works.**
1. VS2's record names one of six engines for each class: term structure, credit, volatility
   surface, illiquid valuation, cashflow and commitments, corporate actions.
2. Curves: one for each currency, monotone cubic between quotes, flat beyond the last quote,
   `D(t) = exp(-z(t) x t)`. Credit: hazard `h = -ln(1 - p1)`, survival `S(t) = exp(-h x t)`,
   expected loss `exposure x (1 - S(t)) x LGD`.
3. An illiquid mark takes the best method its evidence supports. Its confidence halves every
   half-life, 1 day (quoted) to 365 days (cost), counted from when the evidence was observed.
4. An event contract is worth probability times payoff. Fees turn the price into a band, and a
   forecast inside the band has no trade. The forecast used is `market + w x (own - market)`.
5. Money is `Decimal`, statistics are `f64`. In this layer they cross once each, in
   `TermStructure::present_value`, `CreditProfile::expected_loss`, `Platform::sizing_confidence`.
6. It refuses: a mark with no evidence (never a zero), an input knowable after the valuation
   instant, a yield of 100% or more, and a volatility outside the quoted grid.

**Contract.**
```rust
// exists: qip_financial::valuation. Starting confidence 0.99 0.85 0.65 0.60 0.55 0.40 0.20
pub enum ValuationMethod { Quoted, Matrix, Comparables, DiscountedCashflow, Model, LastRound, Cost }
impl AssetValuation { pub fn confidence_at(&self, now: Timestamp) -> Result<f64>; } // c0 * 0.5^(age / half_life)
// exists: qip_market::curve. The f64-to-Decimal crossing for discounting
impl TermStructure { pub fn present_value(&self, amount: Decimal, tenor_years: f64) -> Result<Decimal>; }
// new: one dispatch from the class record to its engine. Today only tests read the engine name
pub fn value(object: &FinancialObject, engine: ValuationEngine, at: Timestamp) -> Result<AssetValuation>;
```
- No constructor invents a mark, and a mark read back from a document passes the same checks.
- A capital call never enters a mark. The commitment book already reserves it as capital (DE5).
- Confidence narrows the position, never the mark. A stale mark supports no size or leverage.

**State and bounds.** One curve for each currency, and one credit profile and at most one mark
for each instrument, each with its refusal. Rebuilt from the catalogue; nothing grows with time.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A mark passes its review date | Refuses to size the position until the mark is refreshed | DE2, RK1 |
| Two benchmarks quote one tenor, or a yield is a unit error | Builds no curve for that currency and reports each claim it could not discount | RK4 |
| Evidence is dated after the platform's own copy of it | Refuses the mark and picks neither instant | PE5 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Refusals fire | Each refusal in step 6 has a fixture, and deleting the check fails its test | Now |
| Decay is exact | A mark holds half its confidence after one half-life, and cannot be read before it was struck | Now |
| Marks are honest | Realised exit prices fall inside the stated 90% range for 87% to 93% of marks | 100 exits per method |

**Build steps.**
- [x] Illiquid marks read by sizing; curves and credit in the kernel; the event-contract band
- [ ] One dispatch function from `ValuationEngine` to its engine, with a fixture for all six
- [ ] A stated 90% range on every mark, scored against exits; then the market-anchored blend
- [ ] Option quotes under a recorded licence, then the first caller of the volatility surface

### VS2 · Asset and market coverage

| | |
|---|---|
| Lane | L3 to change a record. Read once at start-up, then by L2 and L0 as fixed data |
| Takes | The instrument catalogue from PE6, venue rules and calendars from EX7, door state from KN4, the legal page from MN9 |
| Gives | `AssetClassRecord` for each class to VS1 (engine), DE1 (tick and lot floor), EX8 (settlement), MN8 (tax treatment), VS4 (eligible families) |
| Waits on | Nothing to value a class or run it in shadow. A real order in any class waits on the door in the matrix below |
| Sources | v10.1 §17, §54; v12.0 §3, §21; v14.0 §48, §49, §59 |
| In the tree | partial. `backend/crates/runtime/qip-kernel/src/asset_class_registry.rs` (`AssetClassRegistry::shipped`, `AssetClassRegistry::admit`, `ClassSettlement`), tested in `backend/crates/runtime/qip-kernel/tests/asset_classes.rs`. No record carries a door or a stage |
| Register | R12-COVERAGE, R12-ASSET, R13-COVERAGE |

**Why it exists.** "Hundreds of asset classes" is a capability claim until there is a list. The
registry is the gate between a class the design could reach and one the system supports.

**How it works.**
1. One `AssetClassRecord` for each class fixes nine things: valuation engine, settlement, tick
   and lot floor, calendar, margin, corporate actions, tax, eligible families, hedge classes.
2. At start-up `admit` checks every instrument, and one instrument of an unregistered class
   stops the process. A registry is narrowed at any time and widened only by a tested change.
3. A closed market is a known state, not a failure: the calendar tells a holiday from an outage.
4. Registration is not reach. A class is valued and run in shadow at once; an order in it waits
   on its door, for one venue at a time that the owner accepted in writing (KN4).

| Class in the registry | Supported as | Data it needs | Venue kind | Waits on |
|---|---|---|---|---|
| `Cash` | Treasury bills and money market: the hurdle and the reserve | Bill yields, auction dates | Broker account in the legal person's name | Door 4. Until then the owner buys what the system asks for |
| `Prediction` | Event contracts, valued as a probability band | Contract rules, resolution source, book, base rates | Event-contract exchange | Door 3, first, at G3, after the venue's terms and the owner's eligibility are read |
| `Equity`, `Fund` | Liquid stocks and funds held for days to weeks | Prices, corporate actions, filings | Exchange, through a broker | Door 3, at G3 |
| `DigitalAsset` | Spot, perpetual funding and basis. No on-chain order path | Spot, funding rates, confirmations | Centralised exchange | Door 3, at G4, after a legal check |
| `FixedIncome`, `Credit`, `Rates`, `ForeignExchange` | Valued and risk-read; forwards by covered interest parity | Curves, ratings, covenants, spot | Dealer or broker | Door 3, at G4 or later |
| `Derivative`, `StructuredProduct`, `Commodity` | Futures; options once a surface exists. Financially settled only | Futures curves; option quotes, which have no licensed source yet | Derivatives exchange | Door 3, at G4. Real options stay refused until the owner lifts that refusal |
| `PrivateMarket`, `RealAsset` | Marked, reserved and reconciled by statement. Never ordered | Administrator statements, call schedules | Negotiated | Doors 3 and 4, not before G5 |
| `PhysicalProduct` | Unit economics: landed cost, stock, resale. It is W7 | Prices, shipping, customs, marketplace fees | Marketplace | Door 1 to sell, Door 4 to pay (BZ8) |

Every row is simulator-only today. Out of scope by policy: physical delivery that needs storage,
anything that needs a licence the legal person lacks, and any asset no method can mark.

**Contract.**
```rust
// exists: qip_kernel::asset_class_registry::AssetClassRegistry
pub fn shipped() -> Result<Self>;                            // every `AssetClass` variant
pub fn admit(&self, object: &FinancialObject) -> Result<()>; // refuses an unregistered class
pub fn without(self, class: AssetClass) -> Result<Self>;     // narrowing only
// new: what a class may do today. `Door` and `Stage` are KN4's types
pub struct ClassReach { pub class: AssetClass, pub door: Door, pub from: Stage, pub venues: BTreeSet<String> }
```
- A record with no engine or settlement cannot be written. One with no family is refused.
- Reach never exceeds the open doors. No running process adds a record or a venue.

**State and bounds.** Fifteen records, fixed in the build. One `ClassReach` for each class and
one calendar for each venue, changed only when a door or a venue's acceptance changes.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A catalogue carries an instrument of an unregistered class | Start-up stops and names the class and the three things a record needs | PL2 |
| No holiday data is loaded for a market | Counts business days on the calendars it has. It invents no holiday and says the lag is a lower bound | EX8 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| The gate fires for each class | With one record withdrawn, that class's instrument is refused by name; removing `admit` fails the test | Now |
| Reach follows doors | For every class an order is refused under a closed door and admitted under an open one, in a test build | When KN4 holds door state |

**Build steps.**
- [x] Registry of every class, refusal at start-up, narrowing only; settlement read by the cycle
- [ ] `ClassReach` for each class, read by KN4 before any order
- [ ] Holiday sets for the first real venue's market, from a recorded source

### VS3 · Strategy language and grammar

| | |
|---|---|
| Lane | L3 writes, checks and compiles a strategy. L0 runs the compiled plan in the cell. L5 grows the vocabulary |
| Takes | A hypothesis and its reason from CO7. The feature catalogue from PE10. Distilled models from GR7, through VS5 |
| Gives | A checked `StrategySpec` and its compiled plan, with cost, inputs and description length, to VS4 and VS5. The plan runs in EX2 |
| Waits on | Nothing. Writing and compiling a strategy touches no money |
| Sources | v10.1 §19, §26, §56; v14.0 §53, §65 |
| In the tree | partial. `backend/crates/edge/qip-strategy/src` (`ir::Expr`, `compile::StrategyCompiler`, `runtime::StrategyRuntime`, `model::DistilledModel`). No text grammar, no reason on `StrategySpec`, no description length: all missing |
| Register | R12-MODEL, R12-REFLEX |

**Why it exists.** A strategy written as ordinary code has a cost nobody can bound and can call
anything. One written as prose cannot be checked. A small typed language makes a strategy short,
exact and testable by machine, and makes its reason part of its syntax.

**How it works.**
1. A strategy sentence has eight clauses: `strategy`, `because`, `believe`, `edge`, `when`,
   `size`, `exit`, `kill`. `because` names the reason and who is on the other side. A sentence
   without `because` or `kill` does not parse. Knowledge, plan and module sentences share the
   grammar and run in CO1, CO12 and GR8.
2. The parser lowers it to a `StrategySpec`: ordered rules, each a condition, a size, a
   conviction and an optional expected edge in basis points. The first rule that holds fires.
3. Four types: `Exact`, `Statistic`, `Count`, `Flag`. No operator mixes an exact value with a
   statistic. The crossing is written out as `Widen` or `Ratio` and stays visible when compiled.
4. The compiler checks types, that every feature is declared, depth at most 32 and worst-case
   cost at most 512 nodes. It refuses and never trims. It interns children before parents, so
   strategies share nodes, and every reference points backwards: one pass, no allocation.
5. Determinism is structural. `Expr` has no loop, recursion, call, clock or random number. A
   learned function enters only as a `DistilledModel` with its coefficients inline. The same
   feature vector gives the same signal bit for bit; an undefined input gives no signal.
6. Description length is `L = nodes of the fully expanded tree + numeric literals + model
   coefficients`. VS4 raises its bar with `L`, and search prefers the shorter of two equals.
7. A word is a named sub-expression with typed holes. It is adopted only if the library's total
   `L` falls, search on held-out problems improves, it expands back exactly, and a reader given
   only its description predicts what it does. Adoption counts as a trial in KN3. Elsewhere a
   library of learned routines [raised solve rates from 44% to 77%](https://arxiv.org/abs/2310.19791).

**Contract.**
```rust
// exists: qip_strategy::ir, qip_strategy::compile
pub enum Type { Exact, Statistic, Count, Flag }
pub fn compile(&mut self, spec: &StrategySpec) -> Result<CompiledStrategy>; // 512 nodes, depth 32
// new
pub struct Sentence { pub because: String, pub other_side: String, pub spec: StrategySpec,
                      pub kill: Vec<RetirementRule> }
pub fn parse(text: &str, words: &Vocabulary) -> Result<Sentence>;
pub fn description_length(spec: &StrategySpec) -> u32;
```
- `Expr` has no variant that leaves the process. Adding one changes that enum and nothing else.
- `print(parse(text))` expands to the same base terms: no private code between parts.
- A plan over budget fails to compile and is never deployed.

**State and bounds.** One feature catalogue and one shared program for each cell, capped at 512
nodes for each strategy. The vocabulary holds at most 256 words; one unused for 90 days is dropped.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A strategy names a feature the catalogue lacks, or exceeds the budget | Refuses to compile and names the feature or the cost. Heavy computation moves into a feature | CO7, PE10 |
| An input is undefined at run time | Emits no signal. A key the vector does not carry at all is an error, not a silence | EX2, PE5 |
| A word's description does not match what it does | The reader test fails and the word is not adopted | GR8 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Determinism | One vector evaluated twice, and after a wire round trip, gives a bit-identical result on generated inputs | Now |
| Cost bound | No strategy evaluates more nodes than its compiled cost on adversarial inputs; removing the budget check fails the test | Now |
| The language pays | Each adopted word improved held-out search when adopted, and 20 words are in use | 200 compiled strategies |

**Build steps.**
- [x] Typed IR, compiler with refusals and warnings, shared-node program, budgeted runtime
- [x] Distilled linear and tree models with inline coefficients and counted steps
- [ ] `because`, other side and kill rule as required parts of the spec, refused when absent
- [ ] Text grammar: a parser and a printer that round-trip, under a property test
- [ ] `description_length` and the four-part word test, each adoption counted by KN3

### VS4 · Strategy lifecycle and the proof ladder

| | |
|---|---|
| Lane | L3 builds and judges evidence. L2 reviews live results each cycle. L5 retires and replaces. L0 applies the retirement rules it was sent |
| Takes | A compiled strategy from VS3, packs from VS5, the trial count from KN3, fills from EX8, attribution from MN4, scores from CO6 |
| Gives | The rung, the predicted range and the kill rules to VS5, DE5 and DE6. Retirements to EX9. Failures to GR5 |
| Waits on | Door 3 for any rung that holds real money. Until then `Pilot` and `Scaled` are rehearsed on the simulator only |
| Sources | v10.1 §19, §20; v14.0 §48 |
| In the tree | partial. `backend/crates/services/qip-lifecycle/src` (`gates::HoldoutGate`, `ledger::LifecycleLedger`, `trials::TrialBook`, `demotion::DemotionMonitor`), driven from `backend/crates/runtime/qip-kernel/src/central/factory.rs` (`StrategyFactory`). Market-price score at shadow and a one-look holdout: missing |
| Register | R12-MODEL, R12-GOV |

**Why it exists.** The best of 500 edgeless strategies on a year of data shows a Sharpe near 3.

**How it works.**
1. The stages are `qip_contracts::gate::GateStage`. `next` moves one rung. One failed check
   fails a gate: no score lets a good backtest outweigh a leak.

| Rung | What it takes to enter. All checks must hold |
|---|---|
| `Candidate` | Reason, other side and kill rule written (VS3) |
| `Holdout` | Point-in-time series from recorded bars, at least 250 observations, a walk-forward pass, at least 3 purged folds with an embargo, at least 30% of in-sample performance kept, no feature leak, deflated Sharpe probability at least 0.95 |
| `Paper` | Simulated on live data: at least 100 fills with every cost, mean cost within 25% of the assumption, at most 10% of orders unfillable, size within capacity |
| `Shadow` | Entered from `Paper`. No order leaves. It now collects the evidence `Pilot` asks for |
| `Pilot` | At least 200 decisions over 60 days, 98% direction agreement with research, better than the market's price after costs, two named people, two or more kill conditions, a capital envelope that expires within 30 days |
| `Scaled` | 90 days of pilot, at least 100 real fills at the cost shadow predicted, the lower end of the proven edge above zero, size at most half of capacity, a second and separate dual approval |
| `Retired` | Final. The idea returns only as a new candidate with new evidence |

2. The runner counts trials, never the researcher. `TrialBook` charges each run to its family
   in a hash chain, 500 a quarter. The deflated Sharpe ratio uses the lifetime count.
3. Minimum track record, with `SR` per period and `SR0` the best that luck gives:
   `n = 1 + (1 - g3 x SR + (g4 - 1)/4 x SR^2) x (z / (SR - SR0))^2`. At `z = 1.645` an annual
   Sharpe of 1 on normal daily returns needs about 680 days, even with one trial. Before `n`
   the report says "not yet shown".
4. Held-out data is read once for each family. Results are compared with random same-day,
   same-sector picks and with holding the market, by a test that stays valid however often read.
5. Admission records a 95% predicted range around the holdout Sharpe, never widened.
6. Demotion needs no approver. It fires on live Sharpe under 30% of baseline or outside the
   band, volatility doubled or halved (each after 20 observations), a kill condition (loss,
   drawdown, losing days, cost overrun), a model failing review or an expired envelope. Still
   decaying 90 days after leaving capital means retired. Bankroll-wide stops belong to RK8.

**Contract.**
```rust
// exists: qip_contracts::gate, qip_lifecycle::{ledger, trials, demotion}
pub enum GateStage { Candidate, Holdout, Paper, Shadow, Pilot, Scaled, Retired }
pub fn advance(from: GateStage, approval: Option<Approval>, at: Timestamp) -> Result<AuthorisedPromotion>;
pub const fn demote_to(&self, from: GateStage) -> GateStage;      // on DemotionTrigger
// new
pub fn minimum_track_record(d: &DeflatedSharpe, z: f64) -> Result<usize>; // refuses SR <= SR0
```
- No call site can build a promotion that skips a rung or lacks its approval (two names).

**State and bounds.** At most 4,096 live strategies. One verified trial journal for each family.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| The trial journal does not verify | The process does not start; it never restarts the count at zero | KN3 |
| The trial count is unknown, or one person signs twice | Refuses; an unknown count is not zero | KN3, KN7 |
| A strategy is retired while it holds positions | Schedules an unwind; today nothing in the tree moves them | EX9 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| No skipped rung or anonymous promotion | Refused; removing the check fails its test | Now |
| Noise does not pass | 1,000 strategies with no edge produce at most 50 holdout passes | Now, on generated data |
| Automatic demotion | A drill decays a strategy's edge and it returns to `Shadow` with no human action | Now, on the simulator |

**Build steps.**
- [x] Seven stages, five gates, durable trial book, holdout band, automatic demotion and retirement
- [ ] `minimum_track_record`, printed beside every Sharpe ratio the console serves
- [ ] One-look holdout ledger for each family; `qip-numerics` `WalkForward` as a `Holdout` check
- [ ] Market-price and random-pick scores as `Pilot` checks; unwind on retirement (EX9)
- [ ] Decay from `Scaled` to `Shadow`, not `Pilot`; pilot ceiling of 1% a position, 10% in total

### VS5 · Model and strategy foundry

| | |
|---|---|
| Lane | L3 builds and packages. L5 decides what is rebuilt, replaced or retired. L0 only loads a pack it can verify |
| Takes | Datasets from PE4 and PE10, fitted models from GR5, students from GR7, `StrategySpec` from VS3, rung and predicted range from VS4 |
| Gives | `ModelPack` and `StrategyPack` to EX1, EX2, VS6 and KN3, each announced through PL3 by a `ControlPackAnnouncement`. Model cards to RK4. `ActivationRecord` to the event log |
| Waits on | Nothing to build a pack. Publishing one needs two named people and the signing key, which no running process holds |
| Sources | v10.1 §20; v12.0 §10; v13.0 §37; v14.0 §52 |
| In the tree | partial. `backend/crates/libs/qip-contracts/src/policy.rs` (`ModelPack`, `PackProvenance`), `backend/crates/libs/qip-contracts/src/model_activation.rs` (`ActivationRecord`), `backend/crates/libs/qip-contracts/src/strategy_pack.rs`, `backend/crates/libs/qip-ai/src/registry.rs` (`ModelCard`), `backend/crates/apps/qip-cli/src/model_pack.rs`. Nothing writes an `ActivationRecord` yet. `StrategyPack` is defined, unsigned and used by nothing. Rebuild-and-compare: missing |
| Register | R12-MODEL, R13-MODEL, R12-CONTRACT |

**Why it exists.** A model that cannot be traced cannot be explained or withdrawn. Here a pack's
signature was once checked only for being non-empty, so any string loaded.

**How it works.**
1. A campaign builds a dataset from point-in-time records and writes a manifest: rows, time
   range, feature definitions, labels, their horizon and the random seed. Features knowable
   after a row's instant are refused.
2. The classical baseline is fitted and calibrated first. A larger model, or a quantum variant
   (DE4), is kept only if it beats the baseline out of time and across regimes.
3. Five tests run on the exact bytes to be promoted: replay, calibration, classical baseline,
   risk envelope, adversarial. A self-fitted model then wins 3 shadow rounds on new data.
4. A distilled student is attacked separately and must match its teacher: rank correlation at
   least 0.85, decision agreement 0.95, at most 64 cost steps and 64 KiB, no failure on probes.
5. The registry holds one card for each version: class, stage, purpose, owner, features,
   datasets, drift threshold, evaluation expiry, artifact digest and rollback parent. Only
   `Production` allows a decision. A failed re-evaluation retires it and records why.
6. The pack signs its digest, features, calibration, allowed universes, time budget, expiry,
   rollback parent, two publishers, inline model, source commit and data manifest digest. A
   cloud-held key signs; the builder only prints the bytes to sign.
7. A `StrategyPack` lists, for each strategy, its plan digest, hypotheses, universes,
   dependencies, capacity, performance envelope and retirement rules. The design adds its
   reason, other side, trial count and predicted range, and signs it the same way. A cell cut
   off from the centre can then retire a strategy by itself.
8. The builder runs each build twice from the manifest and commit. Different digests mean no
   pack. A cell verifies, records activation, and rolls back to the parent on refusal or drift.

**Contract.**
```rust
// exists: qip_contracts::{policy, model_activation, strategy_pack}
pub fn verify(&self, verifier: &dyn ArtefactVerifier, now: Timestamp) -> Result<()>; // ModelPack
pub fn admit(model: &str, pack: &ModelPack, activation_epoch: u64, activated_at: Timestamp,
             verifier: &dyn ArtefactVerifier) -> Result<ActivationRecord>;
pub type StrategyPack = Validated<StrategyPackFields>;
// new
pub struct BuildManifest { pub source_commit: String, pub data_manifest: String, pub seed: u64 }
pub fn reproduce(manifest: &BuildManifest, claimed_digest: &str) -> Result<()>;
```
- A pack is unsigned until two people publish it, and an expired pack does not load.
- No provenance, no activation record. An abbreviated commit or digest is refused.

**State and bounds.** At most 4,096 model cards with 16 alias moves each. A cell holds the
released pack and its rollback parent. Manifests and activations stay in the log.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| The signature, expiry or publisher check fails | The pack is not loaded; the cell keeps what it may still use, or runs no model | EX1, RK4 |
| A model drifts past its threshold or its evaluation expires | It may not drive a decision; strategies using it drop to `Shadow` | VS4, RK4 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Tamper | Changing any signed field after signing makes `verify` fail | Now |
| Reproduce | Ten rebuilds from one manifest give one digest | When `reproduce` exists |
| Lineage walk | From any activation record a reader reaches the commit, manifest and approval | When a cell writes records |

**Build steps.**
- [x] Signed `ModelPack` with provenance, two-person publish command, activation record type
- [x] Model cards, five promotion tests, shadow rounds, distilled-student bars
- [ ] One `ModelPack` name: rename the kernel's lineage record and any other type that shares it
- [ ] Cell writes an `ActivationRecord` on load; `reproduce` runs before the signing step
- [ ] `StrategyPack` signature class, producer in the foundry, consumer in the cell

### VS6 · Model portfolio, gateway and cost router

| | |
|---|---|
| Lane | L2 and L3 route and call. L4 solvers are a rung that never blocks. L0 calls nothing remote: it runs released models inline |
| Takes | A decision with its value at stake, latency budget, required confidence and determinism. Model cards from VS5, trust from GR2 |
| Gives | A routing with its recorded reason and charge, to CO8 and RK0. Validated text to PE7 and CO7. Spend to MN3 and PL12 |
| Waits on | Nothing to route. Paying a provider waits on Door 4; until then the owner funds the capped account |
| Sources | v12.0 §10; v13.0 §37; v14.0 §52, §65 |
| In the tree | partial. `backend/crates/services/qip-cost-router` (`Router::select`, `Router::determine`, `ReputationBook`, `SpendBook`), used by the kernel. `backend/crates/services/qip-frontier-ai/src/gateway.rs` (`ModelGateway`, `GatewayCall::try_new`) is built, not wired |
| Register | R12-MODEL, R13-MODEL, R12-FINOPS |

**Why it exists.** It prices thought against what it can earn, and keeps models off risk checks.

**How it works.**
1. The ladder has nine rungs, cheapest first: deterministic code, statistical model, tiny model,
   specialist model, agent, agent panel, large model, simulation, solver.
2. A request states its value at stake, latency budget, required confidence and determinism.
   `Required` returns `DeterministicRouting`, a type with no field that can name a model. Only
   that routing can mint the gate a hard-limit evaluation demands.
3. Otherwise the router climbs from the bottom and takes the first rung that is affordable
   (cost at most 5% of value at stake), fast enough and strong enough, in that order.
4. Escalation climbs one rung when the answer's confidence, shrunk toward one half for a small
   record, misses the bar. It carries a top rung and a money ceiling. Past either, it refuses.
5. A model fills a rung on its record in the same asset class, region, regimes and horizon.
6. Models are admitted by role: a domain evaluation, calibration, prompt-injection and leakage
   tests, cost, latency, data terms, pinned version, owner, expiry and rollback.
7. The gateway is the only way out. It takes the cheapest admitted, healthy offer inside the
   latency ceiling, and fails over to the next. An agent or strategy without a spend cap is
   refused. The interface is the same whoever serves the call.
8. Output is validated against a schema. A numeric value in it is rejected, fetched text is
   passed as untrusted data, and no model holds a credential or a send tool.
9. Every choice records its reason, conditions, tokens, latency and cost. A rung whose measured
   value per correct call falls below its cost is retired.

**Contract.**
```rust
// exists: qip_cost_router
pub fn select(&self, context: &DecisionContext) -> Result<Routing>;
pub fn determine(&self, subject: impl Into<String>, conditions: Conditions)
    -> Result<DeterministicRouting>;
pub enum Routing { Deterministic(DeterministicRouting), Judged(JudgedRouting) }
// exists: qip_frontier_ai::gateway
pub fn dispatch(&mut self, call: &GatewayCall, now: Timestamp) -> Result<GatewayResponse>;
// new: the gateway accepts a judged routing and nothing else, and bills what ran
pub fn from_judged(routing: &JudgedRouting, role: ModelRole, caps: &SpendCaps) -> Result<GatewayCall>;
pub struct Billed { pub tokens: u32, pub latency: Duration, pub cost: Decimal }
```
- A pre-trade check never reaches a model (I2). No model output sets size or payment (I3).

**State and bounds.** One reputation and one spend book, keyed by fixed rungs and conditions.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Every admitted provider is down or too slow | Refuses the call; the decision waits or takes its deterministic default | GR9, PL8 |
| A spend cap is reached | Refuses further calls; hard limits and halts are unaffected | MN3, PL12 |
| A model returns a number or breaks its schema | Rejects the whole answer and records a failure against the model | GR2, RK4 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| No model on deterministic work | A `Required` request in every regime and horizon names no model; a test that tries fails to compile or is refused | Now |
| Frugality | A cheaper rung would not have met the bar on a replay of routed decisions | 200 resolved decisions |
| The ladder is earned | Each rung's measured hit rate replaces its assumed one and still rises with cost | 100 resolved calls per rung |

**Build steps.**
- [x] Ladder, determinism split, escalation limits, reputation and spend books
- [x] Gateway with admission, failover, spend caps and refusal of deterministic work, in tests
- [ ] One `Determinism` type: the gateway takes the router's routing and carries every call
- [ ] Bill measured tokens and latency in place of the fixed figure for each rung
- [ ] Replace the assumed resolving power with each rung's scored record

### VS7 · Sources of edge

| | |
|---|---|
| Lane | L3 keeps the list and scores it. Each source runs its own lane at the speed its strategies need |
| Takes | Records from PE4, features from PE10, forecasts from CO4, scored outcomes from CO6 and MN4, trial counts from KN3 |
| Gives | An `EdgeSource` record for each source: reason, other side, test, score. To VS4 as candidates and to VS8 as the tag on every signal |
| Waits on | Door 3 to trade on a source, Door 1 for E16, Doors 3 and 4 for real bills under E15. Until then shadow and simulator |
| Sources | v14.0 §48, §65, §72 |
| In the tree | partial. Inputs for some sources only: `qip_quant::signal::carry`, `backend/crates/edge/qip-edge/src/funding.rs`, `backend/crates/libs/qip-market/src/volatility.rs`, `backend/crates/services/qip-world-model/src/vocabulary.rs` (`AltMetric`), `backend/crates/agents/qip-investment-agents/src/crypto_brain.rs` (`CryptoOnChainAnalyst`), `backend/crates/libs/qip-portfolio/src/lot.rs` (`LotSelection`), `backend/crates/services/qip-capital/src/bank.rs` (`IdleCash`), `backend/crates/libs/qip-contracts/src/gate.rs` (`GateStage`). No source register and no score by source: missing |
| Register | R12-MODEL, R12-COVERAGE |

**Why it exists.** "The model found something" is not a reason a price is wrong. A named source
with a named other side can be tested, can be seen to stop paying, and can be retired. The
evidence against easy edge is strong: across 91 test runs of six models,
["no alpha was significant"](https://arxiv.org/abs/2611.19530).

**How it works.**
1. A source is a record, not code: why the price is wrong, who is on the other side, why they
   keep paying, and the observation that would show the reason has stopped. One missing field
   and it is refused.
2. Each source is a lane with its own book, budget and stop, so one lane's loss stays its own. A
   strategy under VS3 names one source, and its trials are counted against that source by KN3.
3. A source that forecasts starts from the market's own price (I17) and is scored after every
   cost. It climbs the VS4 ladder; when it stops paying it goes back to shadow and its lesson
   stays. E14 to E16 forecast nothing, so each is scored against doing nothing.
4. The list is open. A new source enters as a candidate like any strategy and earns its rung.
5. A small, slow, well-read system starts with E1, E5, E6, E14, E15 and E16, which reward
   reading and patience. E2 at scale, E9 and E12 need money or speed and wait.

| ID | Edge, and the layers that produce and measure it | To capture it, a small system needs | Honest limit at small capital |
|---|---|---|---|
| E1 | Filings as text: changed wording, insider forms, court and patent records. PE3, CO8; CO4 score | A lawful feed, two-time records, a diff of each filing | Few read each on the day, but reading is getting cheaper. Expect slow decay |
| E2 | Alternative data: shipping, job posts, app ranks, web traffic, public prices. PE1, PE10; lift over a base forecast | Licensed or openly permitted data (PE2) and months of history | Good data costs money. Small coverage is weak, and MN3 may show it never pays for itself |
| E3 | On-chain: wallet flows, exchange reserves, liquidation levels. PE3, PE10; event study | A reader of public chain records and address labels | Public to everyone. Labels are uncertain and the edge is likely crowded |
| E4 | Supplier, ownership and lending graphs: a shock reaches the next firm late. PE6, CO5; lagged response | Entity resolution and dated links | Few links, sparse events, slow proof. More durable than a price pattern |
| E5 | Forced flows: index changes, month-end, option expiry, tax-loss selling. PE4, CO4; return in the known window | A calendar as it was known on each date | The dates are public, so others arrive first. Few events a year, so proof is slow |
| E6 | Carry and basis: funding, futures against spot, term structure. VS1, DE7; net carry after both legs | Two legs, margin, a legal check | Pays for holding a risk others refuse. Margin and a one-sided fill can erase it. Real use waits for stage G4 |
| E7 | Volatility implied by options against the system's forecast. VS1, CO4; forecast error and hedged result | Option data and a fitted surface | Selling it loses rarely and heavily (RK2). Real options are refused until the owner lifts it |
| E8 | Lead and lag across rates, credit, currencies, commodities and equities. CO5, PE10; out-of-sample forecast score | Aligned point-in-time series | Unstable across regimes (RK5) and easy to find by chance. The trial count matters most here |
| E9 | Queue imbalance and short-term pressure. PE8, EX4; slippage saved against a plain order | A sequenced book | Cheaper execution only. It is not used to race |
| E10 | Crowding: how many others hold the same trade. RK1, CO9; loss in unwinds avoided | Public positioning data | Others' books are mostly unseen. It only shrinks a size or keeps the system out |
| E11 | Spikes in public attention, which tend to reverse. PE11, PE10; return after a spike | Lawful attention series | Noisy, and a real event looks the same. Expect it to be weak |
| E12 | How other machines react to its orders. EX4, CO9; adverse selection after a fill | Its own order and fill history at volume | A small system has few orders and is slower. A defence, and it waits |
| E13 | Bets over minutes, days and months that do not move together. DE3, DE6; variance against one horizon | At least three scored sources | Adds no edge where none exists. Correlation rises in stress |
| E14 | Tax: loss harvesting, holding periods, choice of lot. MN8, EX9; after-tax against before | A lot-level ledger and the owner's tax rules | Needs no forecast and is durable while the law holds. Small when gains are small |
| E15 | Treasury bills on everything not at risk. MN5; interest after tax | A cash forecast and a redemption calendar | It is the hurdle more than an edge. It scales with capital, so it is small at first |
| E16 | Selling the data, forecasts and tools it builds for itself. BZ2, BZ5; margin per product | A buyer, rights to resell each input, Door 1 | Needs no capital but needs demand, which nothing promises |

**Contract.**
```rust
// exists: qip_contracts::gate::GateStage
// new
pub enum EdgeId { E1, E2, E3, E4, E5, E6, E7, E8, E9, E10, E11, E12, E13, E14, E15, E16 }
pub struct EdgeSource { pub id: EdgeId, pub reason: String, pub other_side: String,
                        pub stops_when: RetirementRule, pub stage: GateStage }
pub fn register(source: EdgeSource) -> Result<SourceHandle>; // refuses a blank field
```
- A source that needs non-public information, a misleading order, data taken against its terms
  or a venue that forbids automation is refused (Lock 1, I11). There is no override.

**State and bounds.** One record and one running score per source; at most 64 sources. Scored
decisions live in the event log.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| The invalidating observation is seen | Returns the source and its strategies to shadow and keeps the lesson | VS4, GR2 |
| Two sources turn out to be one idea | Merges their evidence and counts one, not two | VS8, KN3 |
| A provider's terms change | Stops the lane that reads it before the next read | PE2, VS4 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| No reason, no lane | Removing any one field refuses the source; dropping the check fails the test | Now |
| Six in shadow | Six sources each hold a scored record after all costs | 100 decisions and 60 days each |
| The list learns | One source was retired by its own test, and one was found by the system | 1 year of shadow |

**Build steps.**
- [x] Stage names from candidate to retired (`GateStage`), and a carry ratio over volatility
- [ ] `EdgeSource` record and register, journaled, with the Lock 1 refusals
- [ ] The source tag carried from `StrategySpec` to each signal and each attributed result
- [ ] A dated calendar of forced flows for E5, and its shadow lane
- [ ] One shadow lane for E1, after PE2 records a lawful decision for its feed

### VS8 · Opportunity fusion

| | |
|---|---|
| Lane | L2, once each decision cycle. L0 reads only the token and its expiry |
| Takes | Signals from VS4 strategies, `BeliefState` and forecasts from CO3 and CO4, fair value from VS1, the source tag from VS7, costs from MN3 and venue rules from EX7 |
| Gives | One `FusedOpportunity` for each idea, with its costed estimate, to DE2. For two legs or more, EX6 mints the `OpportunityToken` that carries it between cells. One ranked question to CO7 and CO8 |
| Waits on | Nothing to fuse and record. Door 3 before an order can follow from it |
| Sources | v10.1 §19, §20; v12.0 §27; v14.0 §48, §72 |
| In the tree | partial. `backend/crates/services/qip-opportunity-engine` (`OpportunityEngine::scan`), `backend/crates/libs/qip-contracts/src` (`edge::NetEdge`, `OpportunityToken`), `backend/crates/services/qip-capital/src/capacity.rs` (`CapacityModel`). No fusion of edge estimates, no standard error or half-life on the token: missing |
| Register | R12-MODEL, R12-CONTRACT, R12-MESH |

**Why it exists.** Five signals that noticed one filing are one idea, and counted as five they
are sized as strong agreement. The DISCOVER engine already combines detector confidence as
`1 - product(1 - c)`, which holds only for independent witnesses, and two detectors reading one
price series are not.

**How it works.**
1. Admit a signal only with a source, a subject, a direction, a horizon, an edge in basis points,
   a standard error and a `valid_until`. Anything less may raise a question, never a token.
2. Group by idea: subject or leg set, direction, horizon band and underlying event. A later
   signal on a live idea revises it under a new version; it does not open a second one.
3. Combine member edges `mu` with `S[i][j] = rho[i][j] x se[i] x se[j]`, from jointly scored
   history: `edge = (1' S^-1 mu) / (1' S^-1 1)`, `se^2 = 1 / (1' S^-1 1)`.
4. Under 100 joint observations, with a negative weight or a singular `S`, keep only the member
   with the smallest `se`. Unproven independence adds nothing. Members that disagree in sign
   emit nothing until resolved.
5. Price every deduction into a `NetEdge`: all ten kinds, each with its basis, `require_complete`
   or refuse. Uncertainty travels as `se` for DE2 to apply, so its deduction here is stated as
   zero and not charged twice. The trust weight toward the market price is also DE2's, once.
6. Capacity is the largest size at which net edge, re-priced with square-root impact, still
   clears the margin, shrunk for the error in that estimate. The binding limit is named.
7. Half-life `h` is fitted from scored edge against signal age, `e(age) = e0 x 0.5^(age/h)`.
   Expiry is the earlier of `issued + h` and the earliest member's `valid_until`. Unmeasured
   `h` is recorded as unmeasured and the earliest `valid_until` rules.
8. Refuse a net edge at or below the margin (25 basis points today in the cell). Rank the rest
   by net edge over `se`, times capacity, and tag ideas that would lose together for DE2.

**Contract.**
```rust
// exists: qip_contracts::edge::NetEdge. OpportunityToken is EX6's mesh record, two legs or more
// new
pub struct EdgeEstimate { pub net: NetEdge, pub se_bp: f64, pub capacity: Capacity,
                          pub half_life: Option<Duration> }
pub struct FusedOpportunity { pub idea: IdeaKey, pub version: u64, pub estimate: EdgeEstimate }
pub fn fuse(members: &[Scored], joint: &JointRecord) -> Result<EdgeEstimate>; // pure
```
- Adding a copy of a member leaves `edge` and `se` unchanged.
- The one-leg record never crosses the mesh. No model or clock inside `fuse` (I2, I3).

**State and bounds.** At most 256 open ideas of 32 members each, in `BTreeMap` order. A full
set refuses the lowest-ranked and counts it. Expired ideas leave; the log keeps them.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A deduction cannot be priced, or volume is unknown | Refuses the token and names the missing input; impact is never taken as zero | MN3, PE8 |
| A token outlives its half-life in a queue | Every reader refuses it; only new evidence renews it | DE1, EX1 |
| Realised edge keeps falling short of stated | Raises `se` for those sources and re-fits `h` | GR2, VS7 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| No double count | A duplicated or perfectly correlated member leaves `se` unchanged; assuming independence fails the test | Now |
| Costs complete, replayable | A dropped deduction refuses; a logged token rebuilds to the last digit | Now |
| Stated edge holds | Realised net edge falls inside its predicted range about nine times in ten | 100 fills |

**Build steps.**
- [x] Anomalies grouped by subject, ranked and capped; `NetEdge` refuses a skipped deduction
- [x] Validated `OpportunityToken`; the cell journals one for each committed arbitrage cycle
- [x] `CapacityModel`: capacity with the binding limit named, tested in `qip-capital`
- [ ] `IdeaKey`, versioning and `fuse` with the single-best fallback, under the duplicate test
- [ ] Token schema 2 carrying `se_bp`, capacity and half-life; old readers refuse it
- [ ] Half-life fit from scored decisions, journaled with its sample count

---

## Part 9. Decision (DE)

The decision plane turns a valued opportunity into a bounded instruction: whether it can be done
at all, how much, in which book, with whose capital, and by which path. This is where the growth
rate of withdrawable money is chosen, because a good forecast with a bad size loses money as
surely as a bad forecast does. Without the plane the system spends forecasts on orders a venue
rejects, takes a size from a model's confidence, funds two strategies from the same dollar, or
lets a cell that has lost contact keep spending capital the centre has already issued elsewhere.
Every layer here is deterministic code. A model's output reaches it only as a scored input, and
no layer here can widen a limit that RK0 or KN1 holds.

### 9.1 Layers

| ID | Layer | It does | Lane | In the tree |
|---|---|---|---|---|
| [DE1](#de1--feasibility-gate) | Feasibility gate | Refuses an order the venue cannot take, or whose fixed costs eat its edge, before anything asks whether it should trade | L0, L2 | built and tested |
| [DE2](#de2--sizing) | Sizing | Turns a proven edge into the largest size every cap allows, and refuses any input it cannot trust | L0, L1, L2 | partial |
| [DE3](#de3--portfolio-construction-and-optimisation) | Portfolio construction and optimisation | Builds the book from approved theses under caps, costs and whole lots, with a classical baseline on every instance | L2 | partial |
| [DE4](#de4--quantum-assisted-optimisation-and-its-entry-test) | Quantum-assisted optimisation and its entry test | Runs an optional second solver on a bench and adopts its answer only when it beats the baseline by a measured margin | L4 | partial |
| [DE5](#de5--capital-bank-grants-and-envelopes) | Capital bank, grants and envelopes | Issues bounded, expiring permission to spend capital, and keeps every dollar promised once | L0, L1, L2 | partial |
| [DE6](#de6--allocation-across-strategies-and-ways) | Allocation across strategies and ways | Ranks every use of capital by what it adds to the growth rate of withdrawable money, and takes budget back from what stopped paying | L2, L3 | partial |
| [DE7](#de7--path-selection-and-routing) | Path selection and routing | Chooses the execution path and the venue by total cost, and refuses when no path is feasible | L0, L2 | partial |

### 9.2 How they connect

```
VS8 FusedOpportunity, CO4 forecast, CO3 BeliefState      MN5 bankroll, MN4 attribution
            |                                                     |
            v                                                     v
   DE2 sizing ----------> DE3 construction <------ DE6 allocation across strategies and ways
   (at most how much)     (which book)   ^                        |
                              |          | candidate only         v
                              |        DE4 quantum bench (L4)   DE5 capital bank
                              v                                   | CapitalGrant, RiskEnvelope
   DE7 path and venue --> DE1 feasibility --> RK0 risk gate --> EX1 cell, EX4 orders
            ^                  | refusals                         |
            |                  v                                  v fills and refusals
        EX7 venue rules    GR5 venue review, RK6           MN1 ledger, MN4, CO6
```

### 9.3 What the register says

| Domain | Rows | Complete or deploy-ready | Partial | Missing | Blocked | Wired into a binary | Proven end to end |
|---|---|---|---|---|---|---|---|
| R12-ASSET | 15 | 7 | 8 | 0 | 0 | 14 | 0 |
| R12-CAPITAL | 38 | 12 | 23 | 1 | 2 | 26 | 1 |
| R12-QUANT | 78 | 30 | 24 | 24 | 0 | 43 | 0 |
| R13-CAPITAL | 9 | 9 | 0 | 0 | 0 | 0 | 0 |
| R13-QUANT | 5 | 5 | 0 | 0 | 0 | 0 | 0 |

Measured 2026-12-29. Of 145 rows, 63 are complete as code and 83 are wired into a binary, but
only one is proven end to end. The 14 rows that came from v13.0 are complete and wired into
nothing, so the plane's gap is wiring and proof far more than missing code.

### 9.4 Done when

- A test rebuilds, from the event log alone, the four facts behind any order: the DE1 verdict,
  the DE2 size with every factor named, the DE5 grant it spent, and the DE7 path it took.
- No size in any replay exceeds the smallest of its caps, across 10,000 generated cases, and an
  invalid input is refused in every one of them.
- Every optimiser run in the log has a classical baseline on the same instance. The count of
  runs without one is zero.
- In every replay the capital promised by live grants and reservations never exceeds the capital
  the ledger (MN1) holds.
- An opportunity with no feasible path is refused under a named gate. Deleting any one gate
  fails a test.
- Trading as a whole beats the Treasury bill rate after every cost and tax over the stated
  sample, or DE6 hands its capital back to MN5.

### DE1 · Feasibility gate

| | |
|---|---|
| Lane | L2 at the centre for each desk order and for the venue review (the lean start). L0 in the cell for each intent and each cycle (the scaled shape) |
| Takes | An `Intent` from EX3 or a desk `Order` from EX4, sized by DE2 on the path DE7 chose; venue grids and fee floors from EX7; `FeasibilityConstraints` from the centre |
| Gives | Pass, or one refusal that names one gate. Refusals go to PL8 as a count by venue and gate, to GR5 for the venue review, and to RK6 |
| Waits on | Nothing. It behaves the same in shadow and with real money |
| Sources | v10.1 §18; v14.0 §48 |
| In the tree | built and tested. `backend/crates/libs/qip-contracts/src/feasibility.rs` (`EDGE_GATES`, `is_withdrawal_echo`); `backend/crates/edge/qip-edge/src/feasibility.rs` (`assess`, `assess_cycle_cost`); `backend/crates/runtime/qip-kernel/src/venue_review.rs` (`assess`, `pardon`) |
| Register | R12-RISK |

**Why it exists.** At small capital the binding constraint is not speed and not signal. It is
whether a trade can execute at all, and whether its edge survives the fixed costs. The tree
records two failures this design answers: a cell kept trading a withdrawn venue until its process
restarted, and a reinstated venue was withdrawn again on the next pass from the same evidence.

**How it works.**
1. It runs before the profitability check and before RK0, cheapest rule first. The first rule
   that refuses is the answer, so the count of refusals says which rule binds.
2. Cell order: venue withdrawn by the centre; an invalid policy constraint; minimum quantity;
   lot; tick; minimum notional; depth at the touch. Desk order: minimum quantity, lot, tick for a
   limit order, minimum notional, then the withdrawn-venue check.
3. A cycle's legs are then judged together. Each leg's fixed fee plus gas, over that leg's
   notional, is summed. The cycle is refused whole when the sum reaches its edge fraction.
4. Nothing is rounded, reduced or re-routed. A quietly corrected size is one nobody reasoned about.
5. Every refusal is counted by venue and gate, and one function at the centre keeps the last 256.
   LEARN withdraws a venue that holds three in four of at least ten; cells alone need two cells.
6. A withdrawal is journaled, applied at the desk and shipped to cells on policy slot 11. It only
   subtracts. The venue returns only by a signed reinstatement (two signatures in the tree),
   which marks its old refusals `Pardoned`, so it must earn a fresh cluster to go again.

**Contract.**
```rust
// exists: qip_contracts::feasibility; the desk mirrors four of the nine as DESK_GATES
pub const EDGE_GATES: [&str; 9];
pub fn is_withdrawal_echo(gate: &str, venue: &str, withdrawn: &BTreeSet<String>) -> bool;
// exists: qip_edge::feasibility; Infeasible { gate: &'static str, reason: String }
pub fn assess(model: Option<&VenueModel>, constraints: Option<&FeasibilityConstraints>,
              intent: &Intent, touch_size: Option<Decimal>) -> Result<(), Infeasible>;
```
- A gate name is a `pub const`, never a formatted string, so every refusal series stays bounded.
- Exactly one function, `record_feasibility_refusal`, adds to the window a venue is withdrawn on.
- No payload can add a venue. The centre's own withdrawal, echoed back by a cell, is not evidence.

**State and bounds.** One `VenueModel` for each configured venue; a venue with none is checked
for depth alone and no grid is guessed. One constraints slot in each cell, replaced whole by each
payload. One refusal window: 256 entries, oldest out first. The withdrawn set resumes from the log.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A cell holds a stale withdrawn set and refuses a venue the centre still uses | The centre's own set decides what is an echo, so those refusals count as ordinary evidence | GR5 |
| One cell floods refusals at one venue over an uplink that authenticates nobody | It withdraws nothing without a second cell or a desk refusal, and a full window never evicts evidence to seat an echo | RK6 |
| The withdrawal record cannot be journaled | The venue stays in use for one more cycle and the cycle reports the problem | RK8 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Every rule fires and admits | Each rule has one passing and one refusing fixture, deleting the rule fails its test, and `no_order_reaches_the_venue_adapter_that_the_feasibility_gate_would_have_refused` passes | Now |
| Withdrawal is neither eager nor stuck | Nine refusals withdraw nothing and ten at one venue do; a reinstated venue survives the next LEARN pass | Now |
| Refusals were right | Refused orders, scored counterfactually by CO6, did no better after costs than accepted ones | 200 refusals |

**Build steps.**
- [x] Gate names in one shared contract; cell rules, the cycle cost check and the desk rules
- [x] Counting by venue and gate; venue review; withdrawal on slot 11; reinstatement with pardon
- [ ] Withdrawal economics: refuse a venue at a size when leaving it costs more than the profit
- [ ] Counterfactual scoring of refusals for each gate (CO6)

### DE2 · Sizing

| | |
|---|---|
| Lane | L2, once for each decision. The sizes it sets are part of the envelope L0 and L1 act inside |
| Takes | `FusedOpportunity`, the calibrated forecast and the belief behind it (VS8, CO4, CO3); a narrowing multiplier (CO1); bankroll and reserves (MN5); drawdown from the ledger (MN1); caps from VS4, DE5 and DE6; depth (PE8); scored fills (CO6) |
| Gives | A `SizingDecision`: one size with every factor that shaped it named, to DE3 and DE5. A refusal goes to GR5 |
| Waits on | Door 3 for real money. Until then every size is a shadow or simulator size |
| Sources | v10.1 §25; v12.0 §13; v14.0 §48 |
| In the tree | partial. `backend/crates/services/qip-capital/src/allocation.rs` (`DrawdownSchedule`, `risk_adjusted_edge`); `backend/crates/services/qip-survival/src/survival.rs` (`SurvivalGovernor`); `backend/crates/runtime/qip-kernel/src/sizing_review.rs` (`cap_multiplier`). No growth-optimal sizer exists |
| Register | R12-CAPITAL, R12-RISK |

**Why it exists.** In the standard model, betting twice the growth-optimal size earns nothing,
and forecasts are never exact. So the layer bets a quarter of that size: about 44% of the growth,
with the chance of ever halving the bankroll cut from 50% to under 1%. The tree records the
alternative: a stale return was once sized exactly like a fresh, measured one.

**How it works.**
1. Refuse first. A forecast past its expiry, a probability outside (0, 1), a variance that is not
   positive, a number that is not finite or a cap outside (0, 1] ends sizing with a named error.
2. Shrink toward the market: `used = market + w x (own - market)`. `w` starts at 0 and grows only
   with the scored record (GR2). Net edge `e = |used - price| - fees - spread - impact`, and its
   lower bound is `e_L = e - k x se` with `k = 1`. At or below the margin the size is zero.
   A claim with no scored record keeps `w` at 0, so it is sized at zero (GR1).
3. Growth-optimal share of bankroll: `f* = e_L / (1 - p)` for a contract bought at price `p` that
   pays 1 or 0, `e_L / p` when it is sold, and `mu_L / variance` for a return. Take `0.25 x f*`.
4. Multiply by every contraction in force, each in [0, 1]: drawdown (0.75 at 5% below the peak,
   0.50 at 10%, 0.25 at 15%, 0 at 20%), the confidence governor, disagreement between the world
   models (CO1), degradation (RK8), scored regret.
5. Take the smallest cap: proof stage (VS4: 1% of bankroll at pilot, 5% at scaled), depth, venue,
   DE6 budget, DE5 grant, survival release, and group: bets that lose together count as one bet.
6. Floor to the venue's lot; below the minimum position the size is zero. RK0 still checks the
   order, and a 3% loss in one day halts trading until the owner restarts it (RK8).

**Contract.**
```rust
// new: qip_contracts::sizing. Pure: no clock, no I/O, no model call.
pub struct SizingInput { pub used: f64, pub edge_se: f64, pub price: Decimal, pub costs: Decimal,
    pub bankroll: Decimal, pub drawdown: f64, pub caps: BTreeMap<CapKind, Decimal> }
pub struct SizingDecision { pub growth_optimal: f64, pub contractions: Vec<Contraction>,
    pub binding_cap: Option<CapKind>, pub notional: Decimal }
pub fn size(input: &SizingInput) -> Result<SizingDecision>; // reuses DrawdownSchedule
```
- Nothing raises a size: every factor is in (0, 1] and every cap is a minimum (I8).
- A model supplies `own` and nothing else. It never sees or sets the size (I3).
- Statistics cross into money once, at the weight, and the crossing is stated in the code.

**State and bounds.** The peak of the bankroll, the confidence signals (256 keys at most) and one
cap for each instrument with scored fills. Everything else is recomputed from the log.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| The forecast is stale, uncalibrated or malformed | It refuses to size and substitutes no number | CO4, GR3 |
| Costs were understated, so the edge was never there | Pilot fills are compared with shadow; outside the predicted range the strategy returns to shadow | MN3, VS4 |
| Positions thought independent lose together | The group cap treats them as one bet, and the drawdown step shrinks every later size | RK1, RK8 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| No size exceeds a cap or grows on a contraction | 10,000 generated inputs hold it; removing any one cap or factor fails the test | Now |
| Invalid input is refused, not clamped | A probability of 0 or 1, a negative variance, an expired forecast and a cap of 0 each return an error; a mutation that clamps fails | Now |
| A quarter was the right share | Replayed on the same fills, growth of ln W at the sizes taken is no worse than at half and at double | 200 independent bets |

**Build steps.**
- [x] `DrawdownSchedule`, refused unless monotone, and the lower-bound edge, in `CentralPlane`
- [x] `SurvivalGovernor::size`: reserves withheld first, then the confidence governor's contraction
- [x] A name's cap halved on scored regret (`cap_multiplier`); larger is a record, never a number
- [ ] `size()` as one pure function with the quarter share, journaled, with its property test
- [ ] Proof-stage, depth and group caps as named `CapKind` values

### DE3 · Portfolio construction and optimisation

| | |
|---|---|
| Lane | L2, once for each decision cycle. Never in the cell's pass |
| Takes | Approved theses with calibrated return forecasts (CO3, CO4); the book and prices (MN1, PE8); sizes and caps (DE2); budgets by strategy and horizon (DE6); shared returns for covariance (PE10) |
| Gives | A `Proposal`: legs, the solver runs behind them and every compromise made, to RK0 and DE5; a candidate problem to DE4 |
| Waits on | Door 3 for real money. Until then a proposal is drafted and scored in shadow or against the simulator |
| Sources | v10.1 §23; v12.0 §12; v13.0 §36 |
| In the tree | partial. `backend/crates/services/qip-portfolio-engine/src/construction.rs` (`PortfolioConstructor`, `Mandate`, `GroupCaps`); `backend/crates/services/qip-optimization-engine/src/router.rs` (`ComputeRouter::solve`); `backend/crates/libs/qip-numerics/src/qp.rs`. Shrinkage is written and uncalled; risk parity is a name only; no tail row; no whole lots |
| Register | R12-ASSET, R12-QUANT |

**Why it exists.** Sizes chosen one bet at a time do not make a book: bets share risk and one
budget, and every rebalance costs money. The tree names the failures: a relaxed answer passed off
as the answer holds sixty names against a policy of thirty, and a book that ignores what it
already holds reads every rebalance as free.

**How it works.**
1. Take only approved theses, each with a forecast inside its expiry. It makes no view of its own.
2. Estimate covariance from at least 20 shared returns and shrink it toward a scaled identity,
   because a sample matrix flatters the directions it measured least. Fewer returns: refuse.
3. Pick the method by what is known: mean-variance when the forecasts are calibrated, risk parity
   when none has earned weight, minimum variance when the regime is marked uncertain, and
   tracking when the aim is to return to the long-term holdings policy.
4. Build one problem: a bound for each name (its cap times every DE2 contraction), the budget
   row, group rows (strategy, class, region, horizon), an optional limit on holdings, a
   turnover cost against the book as it stands, and a tail row at the confidence RK0 uses.
5. Solve it classically, every time. Convex: a quadratic program. With a holdings limit:
   exhaustive search up to 22 names, which is provably optimal, and annealing above that.
6. Score every candidate on this same problem, with the rows its own relaxation dropped. The
   classical answer stands unless a verified candidate beats it by the margin (DE4). A tie loses.
7. Check after solving: a breached group cap refuses the proposal, a leg under the minimum
   position is dropped, and a shortfall against the target is recorded, not handed on.
8. Cross from weight to money once: `Decimal` notional and quantity, floored to whole lots, the
   remainder left as cash. Risk and compliance controls must both sign before release.

**Contract.**
```rust
pub enum Objective { MeanVariance, MinimumVariance, RiskParity, TrackTarget } // exists: problem
pub fn solve(&self, problem: &PortfolioProblem) -> Result<RoutingDecision>; // exists: router
// exists: qip_portfolio_engine::construction::PortfolioConstructor (arguments abridged)
pub fn construct_grouped(&self, theses: &[ApprovedThesis], ..) -> Result<ConstructionOutcome>;
```
- The classical baseline is solved on every instance, and its objective is on every decision.
- A proposal is not an order. Nothing here can send one, and nothing turns it into one but EX4.
- No input is corrected: a negative risk aversion or an asymmetric covariance is refused.

**State and bounds.** None of its own. Exhaustive search stops at 22 names; time budget 60 s.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Covariance cannot be estimated | It refuses to build; the book stands as it is and nothing is traded | PE5, PL8 |
| The caps cannot hold together | It refuses the whole proposal instead of breaching one cap | DE6, RK0 |
| The solver does not converge | The run is marked unusable and no proposal is drafted from it | PL8, GR9 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Baseline every time | `the_classical_baseline_is_always_computed` and `a_quantum_answer_that_ties_loses_to_the_classical_baseline` pass | Now |
| Caps hold together | `one_construction_run_respects_strategy_class_region_and_horizon_caps_together` passes; removing one row fails it | Now |
| Construction adds value | The book's growth of ln W after costs beats the same theses held at equal weight | 60 rebalances |

**Build steps.**
- [x] Mean-variance problem with bounds, budget, group rows, holdings limit and turnover cost
- [x] Quadratic program, exhaustive search and annealing; the baseline recorded on every decision
- [ ] Call `shrink_covariance` in DECIDE and journal the intensity; feed group budgets from DE6
- [ ] Risk parity scored as itself (today as minimum variance); the tail row; whole lots

### DE4 · Quantum-assisted optimisation and its entry test

| | |
|---|---|
| Lane | L4. A bench beside the decision, never inside it. Nothing waits for it |
| Takes | A discrete problem and its classical baseline from DE3; the record of earlier runs from the log; a budget in US dollars from MN5 |
| Gives | A verified candidate to DE3, or nothing. A measurement for every run to GR5, and a quarterly verdict to the owner's page (PL11) |
| Waits on | A real device: an account in the legal person's own name and an outbound route. Paid minutes: Door 4 and stage G4. Until then the in-tree simulator, whose answers are labelled as no evidence about hardware |
| Sources | v10.1 §23, §24; v12.0 §11; v13.0 §36; v14.0 §56 |
| In the tree | partial. `backend/crates/services/qip-optimization-engine/src/router.rs` (`RoutingPolicy`, `QuantumDispatch`); `backend/crates/libs/qip-quantum/src/gateway.rs` (`QuantumGateway`); `backend/crates/libs/qip-quantum/src/provider.rs`. QAOA runs against `SimulatedProvider` only. `HostedProvider` is an HTTP seam with no production caller. Nothing in the tree submits a job to a real quantum computer. `qip-quantum-profit` is linked by no binary |
| Register | R12-QUANT, R13-QUANT |

**Why it exists.** Choosing which few names to hold has no known best solver, so a second kind is
worth measuring. But simulating the circuit costs more than solving the problem, so a simulator's
win proves only the formulation. Without the layer a result is believed for where it came from.

**How it works.**
1. Send only what could matter: a discrete problem larger than the exhaustive baseline covers (23
   names or more) that fits the device (24 qubits in the simulator). A continuous problem never
   goes. Against an exhaustive baseline a candidate can only tie, and a tie is never adopted.
2. DE3 has already solved the same instance classically. That answer is the one in use.
3. Check three budgets before sending: this job's price against the cap for one job, the total
   spent against the budget, and the expected gain in dollars against the price. All start at 0.
4. Submit and return at once. One job is out at a time. Each later cycle polls without waiting;
   after 10 cycles the job is abandoned and a late answer is discarded.
5. Verify a returned answer classically: recompute its claimed energy, re-score its weights on
   this cycle's problem with every constraint, and drop it unread if the universe has changed.
6. Adopt only a feasible answer that beats this cycle's baseline by more than the margin (1% of
   the objective to start). Record every run. Under a 5% measured win rate at a size, stop trying.
7. Each quarter, run the entry test on a real device, free minutes first
   ([10 in each 28-day window](https://quantum.cloud.ibm.com/docs/en/guides/plans-overview)):
   the same problem, time and money on both sides; the gain must vanish when the circuit is
   replaced by a meaningless one; it must exceed the cost in dollars; it must repeat on new data.

**Contract.**
```rust
pub trait QuantumProvider: Send + Sync + fmt::Debug { // exists: qip_quantum::provider
    fn capabilities(&self) -> ProviderCapabilities; // carries `simulated: bool`
    fn solve_qubo(&self, qubo: &Qubo, settings: &QaoaSettings) -> Result<QaoaResult>;
}
pub struct EntryTestVerdict { pub quarter: String, pub beat_baseline: bool, pub gain_usd: Decimal,
    pub cost_usd: Decimal, pub survives_control: bool, pub repeated_on_new_data: bool } // new
```
- No quantum result is used without a classical baseline on the same instance. A tie is classical.
- A simulated answer is never reported as evidence about hardware, and the type says which it was.
- The bench cannot block a cycle, cannot widen a limit and cannot spend past its two caps.

**State and bounds.** One job in flight; win record and spend are rebuilt from the journal.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| The provider never answers | The job is abandoned and counted as a trial without a win; the classical answer stands | GR5, PL8 |
| An answer claims an energy its assignment does not have | It is refused and counted as unverified | RK4, GR5 |
| Spend reaches the budget, or the entry test fails | No job is sent; the bench stays a bench | MN3, PL12 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| A tie and an infeasible answer both lose | `a_quantum_answer_that_ties_loses_to_the_classical_baseline` and `an_infeasible_quantum_answer_is_rejected_however_good_its_objective` pass | Now |
| It cannot stall or overspend | `a_provider_that_never_returns_does_not_stall_a_cycle_and_the_classical_answer_stands` and `a_job_priced_above_the_budget_is_not_sent` pass | Now |
| Entry test | One real job is on record with its baseline, its control, its cost and its result; then a verdict four quarters running | First real job; 4 quarters |

**Build steps.**
- [x] QAOA on the simulator through the gateway, verified classically, under the margin and caps
- [x] `HostedProvider` proven against a local stand-in service; a simulator backend is refused
- [ ] Link `qip-quantum-profit`: qualify on identical instances; charge job cost to a strategy
- [ ] The meaningless-circuit control, `EntryTestVerdict`, and a root that attaches the adapter

### DE5 · Capital bank, grants and envelopes

| | |
|---|---|
| Lane | L2 at the centre, which issues and takes back. L1 across the cells of a region, which share one bound. L0 in the cell, which checks each order against what it already holds |
| Takes | Capital and reserves from the ledger (MN1, MN5); the allocation plan (DE6) and sizes (DE2); each strategy's stage (VS4); the limits in force (RK0), narrowed by RK3, RK4, RK5 and RK8; who may sign (KN7) |
| Gives | `CapitalGrant` and `RiskEnvelope` to EX1; holds to EX4; a region share for each cell; recalls; every issue, refusal and expiry to MN1 |
| Waits on | Door 3 for real money: a grant's only mode is paper. Issue also waits on a personal credential for each signer (KN7); until one exists the route refuses every request |
| Sources | v10.1 §25; v12.0 §13; GCP v3.0 §10; v14.0 §48 |
| In the tree | partial. `backend/crates/libs/qip-contracts/src/capital.rs` (`CapitalEnvelope`, `CapitalGrant`) and `risk_envelope.rs` (`RiskEnvelope`); `backend/crates/services/qip-capital/src/envelope.rs` (`EnvelopeIssuer`) and `reservation.rs` (`ReservationLedger`); `backend/crates/edge/qip-edge/src/reservation.rs` (`RegionTable`). The typed `RiskEnvelope` does not travel yet, and no deployed process has issued a grant |
| Register | R12-CAPITAL, R13-CAPITAL |

**Why it exists.** A cell trades without asking the centre, so capital is granted in advance,
signed, bounded and expiring: the worst an unreachable cell can do is spend what was already
approved. The tree records the failures of doing less: two proposals passing a check against the
same free dollar, and two cells in one region each spending the whole region.

**How it works.**
1. Withhold first. Obligations, hedge capacity and stressed liquidity come off before any capital
   is offered (MN5). Leverage is 1: no borrowed money before G4.
2. Hold on check. In the lean start one ledger holds capital between the check and the trade.
   Passing and holding are one operation, so a second proposal against the same balance is
   refused. A hold is committed, released, or expires within 24 hours.
3. Issue one grant for each strategy and cell: amount, venues (an empty list means none), order
   and loss limits, drawdown stop, reserve, and an expiry at most 12 hours away. Issue is a
   signed act, journaled before it takes effect, and never a cycle stage.
4. Sign with a key the cell can check and cannot use. The cell verifies signature, cell, strategy
   and window before it holds a grant. A well-typed envelope alone is evidence of nothing.
5. Bound the region. The centre splits a region's grant into disjoint shares and names the signed
   grants each consists of; the cell sums what it has verified. A share under an older sequence
   is refused, and none is applied while the ledger trails its threshold.
6. Check each order in the cell with no call out: grant live, venue covered, loss limit not
   reached, order inside the order limit and the headroom, region table able to hold it.
7. Cut off from the centre, nothing new arrives, so authority only shrinks: holds lapse, grants
   expire on the cell's own clock, and sizing narrows as policy ages (RK8).

**Contract.**
```rust
// exists: qip_contracts::capital (fields abridged) and qip_contracts::risk_envelope
pub struct CapitalGrantFields { pub mode: GrantMode, pub strategy: StrategyId, pub venue: VenueId,
    pub amount: Decimal, pub max_leverage: Decimal, pub risk_budget: Decimal,
    pub max_drawdown_bp: u32, pub liquidity_reserve: Decimal, pub expires_at: Timestamp }
pub type CapitalGrant = Validated<CapitalGrantFields>; // GrantMode has one variant: Paper
pub type RiskEnvelope = Validated<RiskEnvelopeFields>; // hard, scenario, driver limits; health
// CapitalEnvelope::admit(venue, notional, used, now) -> CapitalAdmission: whole, or refused
```
- Grants, holds and reserves never sum to more than the ledger's capital (MN1).
- A grant cannot be widened in place, and no crate in a cell can reach the code that issues one.
- Everything expires. A recall is a request; the expiry is the bound.

**State and bounds.** Centre: grants, holds, recalls. Cell: its envelopes and one region table.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| The centre cannot be reached | The cell works inside what it holds; nothing renews; authority runs out by the clock | RK8, PL8 |
| A grant does not verify, or names another cell | The cell refuses it and trades nothing against it | PL7, RK6 |
| The centre stops naming a cell's grants | That cell's bound narrows to nothing and its region gate refuses | DE6, PL8 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| A dollar is promised once | `a_second_proposal_against_the_same_free_balance_is_refused_while_the_first_holds_it` passes; in replay, grants plus holds never exceed ledger capital | Now |
| A cell cannot outspend its share | `each_cell_places_within_its_share_and_a_cell_driven_past_its_share_is_refused_before_the_grant_is` passes | Now |
| A cut-off cell is bounded | With the link cut, committed capital never rises above what was held, and no order is sent after 12 hours | First game day (PL10) |

**Build steps.**
- [x] `CapitalEnvelope`: signed, verified in the cell, expiring, refused whole; the hold ledger
- [x] Region table in the cell, region share by sequence, issue route with journaled signers
- [ ] Carry the typed `RiskEnvelope` in the policy frame in place of the untyped snapshot
- [ ] Revoke one grant before its expiry; bind a grant to a session against replay
- [ ] Record in KN7 who signs a grant when the legal person has one officer

### DE6 · Allocation across strategies and ways

| | |
|---|---|
| Lane | L2 at the centre for each plan; L3 for exploration, family review and effort across ways |
| Takes | Edge, standard error and capacity for each strategy at its stage (VS4); free capital after reserves (MN5); covariance with holdings (RK1); costs, tax and kill verdicts (MN3, MN4, MN8); the Treasury bill rate (MN5) |
| Gives | `AllocationPlan` to DE5, which turns lines into grants; probes to CO7; findings to GR2 and PL11 |
| Waits on | Door 3 before a line holds real money; Door 1 before a way spends outside. Until then, shadow plans over a paper book |
| Sources | v10.1 §13, §23; v13.0 §34; v14.0 §44, §47, §48, §65 |
| In the tree | partial. `backend/crates/services/qip-capital/src/allocation.rs` (`CapitalAllocator`, `StrategyProposal`, `DrawdownSchedule`); `backend/crates/services/qip-capital/src/exploration.rs` (`ExplorationBook`, `budget_for`); `backend/crates/libs/qip-contracts/src/allocation.rs` (`AllocationPlan`, `AllocationLimits`); `backend/crates/runtime/qip-kernel/src/family_review.rs` (`misallocation`). The kill rules in `backend/crates/services/qip-money-engine` are linked by nothing. Ranking by growth and the bill hurdle are missing |
| Register | R12-CAPITAL, R13-CAPITAL |

**Why it exists.** Every strategy can pass its own gates while the mix loses to Treasury bills,
and ten copies of one bet look like ten good uses. One ranking against one hurdle, with a way to
take budget back, stops capital staying wherever it was first put.

**How it works.**
1. Set the pool: ledger capital less obligations, reserves and exploration, times the drawdown
   step (1.00, 0.75, 0.50, 0.25, 0 at drawdowns of 0, 5, 10, 15, 20%).
2. Take each edge at its lower bound, `mean - se`, net of fees, impact, data, compute and tax.
   A use with no standard error is refused.
3. With `f = x / W` for the next step `x` of use `i`, over its holding period, score
   `gain = f (mu_i - r_bill) - f^2 var_i / 2 - f sum_j(f_j cov_ij)`.
4. Fill greedily by gain per dollar until the best gain is zero or less. The rest stays in bills.
5. Cap each step by DE2's size, the per-strategy, per-cell, per-venue and total limits, and
   modelled capacity. Name every cap that binds. Clamp no input.
6. Keep horizons apart: minutes draw on inventory, days on deployable capital, weeks on capital
   no obligation can call, years on reserves that include unfunded commitments.
7. Take budget back. A kill or decay verdict (MN4) demotes the strategy, so the next plan omits
   it; its grants are recalled or expire within 12 hours. No model clears a kill.
8. Fund exploration apart: a stated share, chosen by an upper-confidence-bound rule, at most a
   quarter of the budget lost per probe and 8 probes open.
9. Split effort across ways: 70% on what pays, 20% on neighbours, 10% on wild ideas. A test
   that reaches its number doubles, one past halfway gets one more round, the rest stop with the
   cause recorded. Effort share never sets a capital line.

**Contract.**
```rust
// exists: qip_capital::allocation (method of CapitalAllocator)
pub fn allocate(&self, proposals: &[StrategyProposal], drawdown: f64, at: Timestamp) -> Result<AllocationPlan>;
// new
pub fn rank_by_growth(uses: &[StrategyProposal], bill_rate: f64, pool: Decimal,
    limits: &AllocationLimits) -> Result<AllocationPlan>;
```
- The plan sums, in `Decimal`, to no more than the pool.
- A use that does not beat the bill rate after costs and tax receives nothing.
- A deeper drawdown never allocates more. A probe has no instrument, side or quantity, so nothing can trade it.

**State and bounds.** The last plan and its refusals; 8 open probes of at most 24 hours; 512
probed subjects, with forgotten ones counted. Plans are events in the log.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Bill rate or covariance missing or stale | Refuses the new plan; old grants expire and nothing widens | PL8 |
| An edge is overstated | The lower bound and DE2 limit it; decay demotes it on realised results | MN4, GR3 |
| An unfunded family stands far above every funded one | Records a finding; moves no money | GR2, PL11 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Budget holds | `allocations_never_sum_above_the_total_budget` and `each_allocation_limit_binds_and_is_named` pass | Now |
| Uncertainty costs capital | `a_strategy_with_a_wider_error_bar_is_allocated_less_than_its_point_estimate_suggests` passes | Now |
| The hurdle fires | A use one basis point under the bill rate gets zero and one above gets more; deleting the term fails | Now |
| A kill returns budget | In replay, the next plan gives the strategy nothing and offers the amount again | Now |
| The mix earns its place | It beats bills and the best single strategy after cost and tax | 12 months from G3 |

**Build steps.**
- [x] Lower-bound allocator with joint limits, capacity and a monotone drawdown schedule
- [x] Exploration book and family finding; the kernel calls the allocator
- [ ] Add the bill hurdle and one book per way (W1 to W13), in shadow beside the present ranking
- [ ] `rank_by_growth` with covariance, compared plan for plan with the present allocator
- [ ] Link the money engine's kill verdict to the factory's `demote`, with a replay test

### DE7 · Path selection and routing

| | |
|---|---|
| Lane | L0 in the cell for path, path check and venue; L2 at the centre for the path ranking and the review of paid against predicted cost |
| Takes | A cycle or intent from EX3 and EX6; books and venue health (PE8, EX7); fees and rate limits (EX7); inventory bands and references (DE5); the size from DE2 |
| Gives | `PathAssignment` and `RoutingDecision` to EX4 and EX6; refusals by gate to RK6 and MN4; cost residuals to GR5 |
| Waits on | Door 3 before an order reaches a real venue. Until then, shadow or the simulator |
| Sources | v10.1 §30, §31, §33; v14.0 §65 |
| In the tree | partial. `backend/crates/edge/qip-routing/src/path.rs` (`ExecutionPath`, `PathPolicy`, `eligible_paths`); `backend/crates/edge/qip-routing/src/router.rs` (`Router`, `RoutingDecision`); `backend/crates/edge/qip-routing/src/consolidate.rs` (`Consolidator`); `backend/crates/edge/qip-edge/src/cell.rs` (`GATE_PATH_ROUTER`, `GATE_PATH_EXTENSION`) assigns and checks paths. Only tests call `Consolidator`, the one user of the net-cost venue router |
| Register | R12-EXEC |

**Why it exists.** The best quote is not the lowest cost, and no cycle is atomic across regions.
A router that takes the nearest path or the best quote accepts risks nobody priced.

**How it works.**
1. Describe the cycle as 2 to 20 typed edges that close (conversion, transport, mirror, basis,
   equivalence, settlement). An edge that contradicts its class is refused.
2. Find eligible paths from classes and mirror facts; every mirror edge must admit paths 3 to 6.
   A settlement edge refuses the whole cycle.
3. Rank with `PathPolicy`. The default is least exposure first: 1, 2, 3, 7, 8, 6, 5, 4.

| Path | What it does | Chosen when | Cost beyond fees, spread and impact |
|---|---|---|---|
| 1 `IntraVenue` | Legs back to back on one session | All conversions | Book moves between legs |
| 2 `CrossVenue` | Latency-equalised parallel send | One region, several venues | Fill-time dispersion |
| 3 `MirroredInventory` | Each region trades its own stock against a shared reference | Mirror in place | About double the capital; drift, stale reference |
| 4 `HedgedBridging` | Trade and hedge here, finish there later | No mirror, local hedge | Hedge basis for seconds to minutes |
| 5 `PassiveAnchoring` | Rest the remote leg, reprice it locally | Remote venue takes resting orders | Adverse selection |
| 6 `FirmQuoteBridging` | Use a quote held firm | Window exceeds round trip | Rejection, last look |
| 7 `RepresentationBasis` | Cycle between spot, future, perpetual and fund forms | A basis edge | Financing until convergence |
| 8 `PayoffEquivalence` | Options structure as a cycle | An equivalence edge | Pin and assignment |

4. Check the assigned path; a missing fact refuses. 3: inventory band and dated reference. 4:
   hedge depth read this pass. 5: premium covers adverse selection. 6: window exceeds round
   trip, execution and margin. 7: carry exceeds financing. 8: delta, gamma, vega in limits.
5. Price it: edge less fees, sweep, impact, expected unwind cost and capital at the bill rate.
6. Choose venues: drop closed, quarantined, shallow and rate-limited ones, naming why. Fill in
   8 slices, each at the lowest marginal all-in cost. Report lot remainders as unrouted.
7. If anything is infeasible, refuse under a named gate and send no leg. Never raise a size.

**Contract.**
```rust
// exists: qip_routing::{path, extension, router}
pub fn assign(c: &Composition, facts: &BTreeMap<usize, MirrorFacts>, p: &PathPolicy) -> Result<PathAssignment>;
pub fn check(path: ExecutionPath, x: &PathExtensions, now: Timestamp) -> Result<ExtensionVerdict>;
pub struct RoutingDecision { pub requested: Decimal, pub slices: Vec<RouteSlice>,
    pub unrouted: Decimal, pub exclusions: Vec<VenueExclusion> /* parent, notes */ }
// new
pub struct PathCost { pub path: ExecutionPath, pub net_expected: Decimal }
```
- `slices` plus `unrouted` equals `requested`, exactly.
- A ninth path is a compile error. Assignment names no venue and builds no order.

**State and bounds.** One venue profile, health record and rate ledger per configured venue
(100,000 entries a window at most). One ranking. Assignments go into the cell's hash-chained
journal.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A mirror leg reaches a dark region | Suspends the cycle whole under its own gate | RK8, PL8 |
| A venue keeps rejecting orders | Charges the reject cost, then quarantines it for a time | EX7 |
| Paid cost exceeds predicted cost | Raises that path's or venue's estimate and reviews the ranking | MN4, GR5 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Net cost wins | `routing_picks_the_best_net_cost_and_not_the_best_quote` and `a_split_adds_back_up_to_the_parent_exactly` pass | Now |
| The cell assigns and records | `a_cycle_the_cell_finds_is_assigned_an_execution_path_and_the_pass_report_carries_it` passes | Now |
| No fact, no path | Each of paths 3 to 8 with its fact removed is refused; deleting the check fails the test | Now |
| Costs match | About 90% of paid costs fall inside the predicted 90% range | 100 simulated fills; again at 100 real fills from G3 |

**Build steps.**
- [x] Eight paths and checks wired into the cell; venue router and consolidator tested
- [ ] Call `Consolidator` before netting in the cell; two unnamed intents merge in a test
- [ ] `PathCost` with unwind and capital terms, in shadow beside the default ranking
- [ ] Supply a hedge ratio for path 4 and facts for paths 5 to 8, one at a time

---

## Part 10. Execution (EX)

The execution plane does the thing. It turns a signed permission to risk capital into orders at
a venue, and it turns what the venue did back into facts the books and the learners can use. It
is the only plane that speaks to a venue. Until Door 3 opens, every order it sends goes to the
simulator or to a provider sandbox, and the cell refuses any other venue by construction.
Without this plane each strategy sends its own order, two of the system's own strategies trade
against each other, a burst of quotes gets a session cut off with orders still resting, and a
cell that has lost the centre either stops or spends without a bound. No model sits on this
path, and no layer here can widen a limit (I2, I3, I8).

### 10.1 Layers

| ID | Layer | It does | Lane | In the tree |
|---|---|---|---|---|
| [EX1](#ex1--the-regional-cell) | The regional cell | Runs one pass of decide-and-act beside the venue, alone, inside a signed envelope, and records why it was quiet as exactly as why it traded | L0 | built and tested |
| [EX2](#ex2--strategy-execution-at-scale) | Strategy execution at scale | Evaluates many compiled strategies in one pass under a fixed budget and turns each signal into an intent or a recorded refusal | L0, L3 | partial |
| [EX3](#ex3--intent-netting) | Intent netting | Collapses all intents into one order per instrument and venue, crosses opposite intents inside the cell, and splits every fill back to its strategies exactly | L0, L2 | partial |
| [EX4](#ex4--order-lifecycle-and-quoting) | Order lifecycle and quoting | Takes an order from sent to settled, withdraws it at its time to live, and keeps messages inside a budget the cell runs out of on purpose | L0 | built and tested |
| [EX5](#ex5--market-making-and-market-creation) | Market making and market creation | Quotes two sides it is willing to trade, leaning against inventory; creates a market only where the legal person is licensed to | L0, L2, L3 | partial |
| [EX6](#ex6--reflex-mesh-and-multi-leg-arbitrage) | Reflex mesh and multi-leg arbitrage | Finds cycles on a graph of executable edges and coordinates their legs across cells with reservations, a time limit and an unwind rule | L0, L1, L3 | partial |
| [EX7](#ex7--venue-adapters-and-onboarding) | Venue adapters and onboarding | Gives every venue one capability contract and one ladder: simulator, sandbox, then a real session behind Door 3 | L0, L3 | partial |
| [EX8](#ex8--reconciliation-dispersion-and-settlement) | Reconciliation, dispersion and settlement | Checks the cell's record against the venue's own, bounds how far apart legs may fill, and tracks when proceeds become usable | L0, L1, L2 | partial |
| [EX9](#ex9--position-lifecycle-and-divestment) | Position lifecycle and divestment | Carries a position from open to closed and unwinds a retired strategy's lot in a set order | L0, L2 | partial |
| [EX10](#ex10--event-and-prediction-markets) | Event and prediction markets | Trades contracts that resolve to yes or no, with the resolution source and the venue's terms read first | L2, L3 | partial |

### 10.2 How they connect

```
DE5 CapitalGrant, RiskEnvelope    VS5 StrategyPack    RK8 halt wires    PE8 books, PE10 features
        | signed, expiring              |                  |                  |
        v                               v                  v                  v
 +----------------------------- EX1 the regional cell (L0) ------------------------------+
 | EX2 strategies -> intents -> DE1 feasibility -> EX3 net and cross -> RK0 risk gate    |
 |      -> EX4 order (budget, time to live, release time) -> EX7 venue adapter           |
 | EX5 quotes spend EX4's budget and read EX3's net position; EX6 legs never enter EX3   |
 +---------------------------------------------------------------------------------------+
        | fills, refusals, crosses (journal, CellStateDelta)        ^ EX6 peer cells (L1)
        v                                                           |
 EX8 reconcile, dispersion, settlement --> MN1 ledger, MN4 attribution, CO6, GR5
 EX9 position lifecycle and unwind  <-- VS4 retirement, MN4 kill rules
 EX10 event markets use EX1 to EX4 through an EX7 adapter
```

### 10.3 What the register says

| Domain | Rows | Complete or deploy-ready | Partial | Missing | Blocked | Wired into a binary | Proven end to end |
|---|---|---|---|---|---|---|---|
| R12-EXEC | 18 | 9 | 8 | 0 | 1 | 15 | 0 |
| R12-MESH | 45 | 14 | 31 | 0 | 0 | 23 | 0 |
| R12-REFLEX | 56 | 26 | 29 | 0 | 0 | 41 | 0 |
| R13-EXEC | 2 | 1 | 0 | 0 | 1 | 0 | 0 |

Measured 2026-12-29. Of 121 rows, 50 are complete as code, 68 are partial, 2 are blocked and one
(in R12-REFLEX) awaits validation; 79 are wired into a binary and none is proven end to end. Both
blocked rows wait on a door: a provider-sandbox venue adapter, and market making with real
fees. The plane's gap is deployment and proof, not missing code.

### 10.4 Done when

- From the cell's journal alone, a test rebuilds for any order the signals behind it, each
  strategy's share, every gate it passed and the split of its fill. The shares sum exactly to
  the fill in 10,000 generated cases with mixed sides, and no strategy is booked a fill on the
  side it did not ask for. Today's split fails the second half (EX3).
- A drill cuts the centre off for one hour. The cell keeps trading inside its envelope, sizes
  down on the stated schedule, and sends nothing once the envelope or the policy has expired.
- Every gate the cell can refuse under has a test that fires it, and deleting the check fails
  that test. Every gate name is a constant, so the refusal metric's label set is bounded.
- A halt withdraws every resting order within one pass, and the message budget always has
  enough left to pay for it.
- Until Door 3 opens, a cell handed a gateway that is not simulated sends nothing, and a node
  configured with any venue feed but the simulated one stops at start. A test holds each.
- On the simulator, fills cost what the twin predicted, inside the predicted range, over at
  least 100 fills per venue. Nothing in this plane is proposed for Door 3 before that.

### EX1 · The regional cell

| | |
|---|---|
| Lane | L0 for the pass: memory and arithmetic only, no I/O, no remote call. Lean start: one cell process beside the centre at one simulated venue. Scaled shape: the same binary once per region, configured with that region's venues |
| Takes | Venue bytes and books (PE8); features (PE10); a compiled `StrategyPack` (VS5); one `VerifiedEnvelope` per strategy, the tree's checked form of `CapitalGrant` (DE5); a `VerifiedPolicy`, the signed payload with its freshness slots, and the `RiskEnvelope` (DE5); halt wires (RK8); belief priors and an `EpisodicDigest`, each with a time to live (CO3, CO2) |
| Gives | Orders to EX7 through one `Placer` seam; a `WorkReport` and a hash-chained journal of `Decision` records to MN1, EX8 and CO6; a `CellStateDelta` to the centre; pass and refusal series to PL8 |
| Waits on | Door 3 for any venue that is not a simulator or a sandbox. Until then the node accepts one feed value, `simulated`: unset runs no pass, and any other value stops the process (I12). A cell in a second region waits on income (PL1) |
| Sources | v10.1 §36; v12.0 §4, §16; GCP v3.0 §6; v14.0 §48, §58, §71 |
| In the tree | built and tested. `backend/crates/edge/qip-edge/src/cell.rs` (`Cell::new`, `Cell::work`, `Placer`); `backend/crates/apps/qip-edge-node/src/pass.rs` (`run_pass`) and `feed.rs` (`FEED_VARIABLE`). A one-second timer drives the pass. Nothing shows a copy running |
| Register | R12-REFLEX, R12-EXEC |

**Why it exists.** The live book is at the venue, and a decision that needs it cannot wait for a
round trip to the centre. So the cell decides alone. That is safe only because it never decides
how much it may risk: cut off, it can spend what was already approved until its envelope expires.

**How it works.** One pass of `Cell::work`, in the order the code runs its gates.
1. Before any halt check it counts the pass, publishes its gauges, expires sequence gaps,
   confirms fills and withdraws orders past their time to live. A halted cell still reports.
2. Halt. One refusal names the wire in force, tested in this order: kill switch, policy halt,
   polled flag, deployment halt, credential expiry, ledger lag, journal pressure (RK8).
3. Venue class. A gateway that does not report itself simulated ends the pass under `live_venue`.
   A restarted cell forms no order until every venue's own account matches its record (EX8).
4. Freshness. Size multiplier = policy rows x journal pressure x clock x custody: read once,
   compounding, never above one. A policy outside its validity window ends the pass. (new) A
   prior or digest past its time to live is not read.
5. Collect. Retired strategies' unwinds, then every strategy in id order; each signal passes its
   gates and becomes an `Intent` (EX2). EX6 scans cycles, DE1 judges every intent, EX3 nets.
6. Send. Each net passes self-trade, conduct, capacity, pricing, quote budget and justification
   (EX4). `Cell::send`, the one caller of `Placer`, re-checks venue class, then mode, book
   ownership, grounds, borrow, fence and RK0. Only then is an order number spent.
7. Record. Every signal, order, refusal, cross and fill joins a hash-chained journal in memory.
8. With the centre unreachable nothing above changes. Envelopes and policy age on the cell's own
   clock, size falls in steps, and at expiry it forms no order but still confirms and withdraws.

**Contract.**
```rust
// exists: qip_edge::cell::Cell. `new` is its only constructor
pub fn new(config: CellConfig, features: FeatureEngine) -> Result<Self>;
pub fn work(&mut self, now: Timestamp, gateway: &mut dyn Placer) -> Result<WorkReport>;
pub trait Placer { fn is_simulated(&self) -> bool; /* try_place, cancel, execution_reports */ }
```
- No `Cell` constructor takes a ceiling, and `Cell::send` refuses on the gateway's class whatever
  the ceiling says (I1). The node's pass takes the simulated gateway by type.
- Nothing writes a file during a pass. `Cell::flush` ships the journal off the pass, and the
  centre finds a dropped entry by the broken chain.

**State and bounds.** 64 instruments at 10 levels a side, 256 open orders, 1,024 feature nodes.
65,536 unshipped journal entries halt new exposure. Books rebuild from the feed, never from disk.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A book cannot be trusted: a sequence gap, a silent feed, or a figure the cell cannot evaluate | Refuses under the named gate (`stale_book`, `silent_feed`) and sends nothing on it. It never abstains and never guesses | PE8, RK0 |
| A pass fails after it sent an order | Keeps the report, marks it with the gate that failed and ships it. A report it cannot mark is refused whole | MN1, EX8 |
| The cell's fills and the venue's account disagree | Trips its own kill switch and sends nothing until an operator resumes it | EX8, RK8 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| No way past the paper boundary | A cell handed a gateway that is not simulated places nothing and names `live_venue` on every pass; removing either check fails the test | Now |
| Deciding alone is bounded | Inside `valid_for` the cell trades at narrowed size and after it sends zero orders; an expired envelope stops its own strategy and not the one beside it | Now |
| The pass fits the lane | The 99th percentile of one pass is under 10 ms on replayed data at full strategy load | 1,000,000 replayed passes |

**Build steps.**
- [x] `Cell::work` with every gate journaled and counted; node pass loop on the simulated feed
- [ ] Drive the pass from feed events instead of the timer, and measure its 99th percentile
- [ ] Derive venue class from a committed sandbox list, not from the adapter's own answer (EX7)
- [ ] One cell beside the centre on the simulator: one-hour centre-loss drill, series ingested

### EX2 · Strategy execution at scale

| | |
|---|---|
| Lane | L0 for evaluation inside the pass; L3 for compiling a strategy, which never runs on the decision thread |
| Takes | Compiled strategies with their `Program` (VS3, VS5); one `VerifiedEnvelope` per strategy (DE5); the pass's `FeatureVector` (PE10); the narrowed size multiplier (RK8) |
| Gives | `Intent` records to EX3; a `SignalRaised` entry or a named refusal for each signal to MN1 and CO6; signal and refusal series to PL8 |
| Waits on | Door 3 before any order leaves for a venue that is not simulated. Until then the same code runs on the simulated feed. The subscription index and pass budget wait on a measured pass time (EX1) |
| Sources | v10.1 §26, §27; v12.0 §16; v14.0 §71 |
| In the tree | partial. `backend/crates/edge/qip-strategy/src/compile.rs` (`StrategyCompiler`, `CompilerLimits`), `backend/crates/edge/qip-strategy/src/runtime.rs` (`StrategyRuntime`), `backend/crates/edge/qip-edge/src/cell.rs` (`Cell::deploy_with_pricing`, `MAX_FEATURE_NODES`). No subscription index, pass budget or strategy cap was found |
| Register | R12-REFLEX, R12-EXEC |

**Why it exists.** Looping over a thousand strategies makes the pass as slow as the list is
long, and the first names take the capital before the last are read. Today the tree bounds each
strategy and not the pass.

**How it works.**
1. A strategy is data in a typed IR with no loop and no call out. The compiler refuses above
   512 nodes or depth 32.
2. Identical subexpressions become one node in a flat arena whose children always point back.
3. `deploy` refuses an envelope for another cell or strategy, a plan and arena that do not
   match, an unpromoted inline model, and a cost above the cell's budget of 4,096 nodes.
4. Each pass evaluates the dirty features once. Every deployed strategy then runs in id order.
   A missing input is an error. An undefined input emits nothing.
5. A signal passes, in turn: finite conviction and edge, liveness, kind, size narrowing,
   deployment, envelope expiry, capital, drawdown, book ownership and autonomy. The first
   failure is journaled under its gate. A pass emits an `Intent` and holds region capital.
6. Scaled shape: an inverted index from feature to subscribers, with a bit per instrument, so
   an event wakes only the strategies that read what changed. A plan over 1,200 hot strategies
   fails to compile, and one arena is shared across strategies in the cell.
7. Scaled shape: each pass has a budget counted in nodes, never in wall-clock time, so replay
   drops the same work. Unwinds run first and are never dropped.
8. Fairness: the start position in id order advances each pass. A strategy left out is
   journaled under a new `pass_budget` gate, and its signal is not queued.

**Contract.**
```rust
// exists: qip_strategy::runtime::StrategyRuntime, fn run
pub fn run(&mut self, strategy: &CompiledStrategy, vector: &FeatureVector, as_of: Timestamp)
    -> Result<Option<Signal>>;
// new
pub struct PassBudget { pub nodes: u64, pub start_after: Option<StrategyId> }
// new
pub fn schedule(due: &BTreeSet<StrategyId>, budget: &PassBudget) -> (Vec<StrategyId>, Vec<StrategyId>);
```
- A strategy evaluates against the arena it was compiled with, never a neighbour's.
- A strategy is either evaluated or recorded as left out. There is no third outcome.

**State and bounds.** One runtime, envelope and utilisation record per deployed strategy. 1,024
feature nodes per cell; a registration past that is refused whole. The number of deployed
strategies has no cap today, and needs one before the plan can grow by itself.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A strategy reads a feature the graph never had | Refuses it under `strategy_runtime` on every pass; the others run | VS4, PE10 |
| Early ids use up the region's capital every pass | Today nothing corrects it: later names are refused under `capital`. Step 8 is the fix | DE6 |
| More strategies than the pass can carry | Today the pass grows longer and nothing is dropped. With step 7, the excess is named | PL8, RK8 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Cost is bounded at compile and at run | A strategy of 513 nodes does not compile, and a hand-built program over budget is refused by the runtime; removing either check fails | Now |
| The budget holds | With 1,200 strategies and 5 to 20 dirty features, evaluation is under 70 µs at the 99th percentile | 1,000,000 replayed passes |
| No starvation | Under a budget for half the set, every strategy is evaluated at least once in any two passes, and replay drops the same names | Now, once built |

**Build steps.**
- [x] Typed IR, compiler, runtime budget, deployment checks and journaled per-signal gates
- [ ] Benchmark the pass at 100, 500 and 1,200 strategies and record the numbers
- [ ] Cap strategies per cell, then rotate the start by pass number with the starvation test
- [ ] If the benchmark shows the need: index and shared arena, signals equal to a full walk

### EX3 · Intent netting

| | |
|---|---|
| Lane | L0, between collecting intents and sending; L2 at the centre settles what was netted and crossed |
| Takes | `Intent` records from EX2, after DE1; the mid of the local book (PE8) |
| Gives | One `NetIntent` per instrument, venue and representation to RK0 and EX4; `InternalCross` records and per-strategy fill shares to MN1, MN4 and the centre |
| Waits on | An owner decision on the interval the 40% crossing cap is measured over. Until it is set, the cap reads each net alone. Netting itself needs no door |
| Sources | v10.1 §27, §29; v12.0 §16 |
| In the tree | partial. `backend/crates/libs/qip-contracts/src/intent.rs` (`net`, `NetIntent`, `split_fill`, `netting_ratio`, `CycleLeg`), `backend/crates/edge/qip-edge/src/cell.rs` (`cross_internally`, `settle_cross`, `CrossingInterval`). Netting and crossing work; attribution is wrong when a net holds both sides |
| Register | R12-EXEC, R12-REFLEX |

**Why it exists.** Strategies that agree would pay the spread once each. Strategies that
disagree would trade with each other at the venue, a loss and in most places an offence.

**How it works.**
1. Sizes are signed: buys positive, sells negative. Netting is addition, so no side can be
   read backwards. A zero size is refused at construction.
2. Intents group by instrument, venue and representation in a `BTreeMap`, contributors sorted
   by strategy id. A second venue or a perpetual against spot never nets.
3. A `CycleLeg` forms a group of one (EX6). Netting ratio = gross intent / net order volume,
   undefined when everything cancels; the cancellation is counted instead.
4. A cross is the matched size, the smaller of total buys and total sells, at the book's mid at
   that instant. Neither side chooses the price. No mid means no cross.
5. Cap: refuse the whole cross when crossed x 5 > gross x 2 (40%), never trim it. Per net, a
   full cancellation is 50% of gross, so it is always refused. With an interval set, both
   totals run over the trailing window, at most 1,024 samples per key.
6. The record carries one quantity, so a cross naming two buyers or two sellers is refused. The
   target carries one size per strategy. A cross is booked only after the send has succeeded.
7. Attribution. Only contributors on the order's side share its fill, pro rata on their size:
   share = size_i x filled / same-side gross, floored at 8 places, remainder by largest
   fraction, ties by id. The other side gets the cross and nothing else. **Today** `split_fill`
   divides over every contributor by absolute size. Run on 2026-12-30: buy 100 against sell 40,
   filled for 60, gave the buyer 42.85714286 and the seller 17.14285714. The cell signs each
   share with the order's side (read in `cell.rs`, not run), so the seller is booked as having
   bought part of the 60 and the buyer holds less than it asked for.

**Contract.**
```rust
// exists: qip_contracts::intent
pub fn net(intents: Vec<Intent>) -> Vec<NetIntent>;
pub fn netting_ratio(nets: &[NetIntent]) -> Option<f64>;
pub fn split_fill(&self, filled: Decimal) -> Vec<(StrategyId, Decimal)>;
// new
pub struct CrossLeg { pub strategy: StrategyId, pub signed_size: Decimal }
// new
pub struct SettledCross { pub legs: Vec<CrossLeg>, pub price: Decimal }
```
- Shares of a fill sum to the fill exactly, and no share has the sign its owner did not ask for.
- The legs of a cross sum to zero in size and in cash. The venue position does not move.

**State and bounds.** At most 256 working orders keep a net. Crossing samples need an interval.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A net holds buyers and sellers (the defect of step 7, found by reading the code) | Totals stay right and each strategy's lot, loss and envelope charge do not | MN4, RK0 |
| An order of the cell's own rests on the other side | Refuses the net under `self_trade` until it fills or expires | EX4 |
| A cross is in the journal and the books cannot take it | Records a reconciliation break and halts the cell | EX8, RK8 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Attribution has the right sign | Buy 100 and sell 40, filled in three parts: the seller's lot is -40 and the buyer's +100. Fails on today's code | Now |
| Exact split | Shares sum to the fill in 10,000 generated nets with mixed sides | Now |
| The cap fires | 41% of gross is refused whole and 40% is booked; a full cancellation is refused per net | Now |

**Build steps.**
- [x] Signed netting, leg isolation, sealed `NetIntent`, netting ratio
- [x] Mid-priced cross with the cap, window, chain record and both books moved together
- [ ] Failing test for the mixed-side fill, then split over same-side contributors only, at the
      fill and at the envelope charge
- [ ] One size per strategy in a cross, at cell and centre; then the owner's crossing interval

### EX4 · Order lifecycle and quoting

| | |
|---|---|
| Lane | L0 for send, cancel, expiry and the message budget |
| Takes | A `NetIntent` or cycle leg that passed RK0 (EX3, EX6); the strategy's pricing policy; venue rate limits (EX7); halts (RK8); execution reports from the venue adapter |
| Gives | `OpenOrder` records, and confirmed fills and decisions as `LedgerEvent`s, to EX8, MN1 and CO6; budget, expiry and mass-cancel series to PL8 |
| Waits on | Door 3 for a real venue. Until then every order goes to the simulator, and a venue that does not report itself simulated is refused twice (EX1) |
| Sources | v10.1 §29; v12.0 §16; v14.0 §48, §71 |
| In the tree | built and tested. `backend/crates/edge/qip-edge/src/cell.rs` (`OpenOrder`, `PricingPolicy`, `withdraw_expired`, `mass_cancel`), `backend/crates/edge/qip-edge/src/quoting.rs` (`QuoteBudget`, `admit_requote`), `backend/crates/services/qip-execution-engine/src/conduct.rs` (`ConductWatch`) |
| Register | R12-EXEC, R12-REFLEX |

**Why it exists.** A venue answers too many messages by cutting the session, with orders still
resting. An order nobody withdraws fills at a price the market left long ago.

**How it works.**
1. An order is priced by its strategy's stated policy and has no default. `Marketable` takes the
   touch and is refused if the net exceeds the size there. `RestAtMid` rests at an on-tick mid
   with a positive time to live, and only on a gateway that can cancel.
2. Before the send: self-trade, conduct, the 256 open-order cap, price, budget, then the
   grounds. No order without a signal and a feature revision behind it. The cell numbers it.
3. Open, then closed as `filled`, `expired`, `mass_cancel`, `venue_failure` or `unreleased`.
   The centre's order manager has its own strict `OrderState` table.
4. Budget: a token bucket per venue, 4,096 tokens refilled at 2,048 a second. Placements stop at
   a reserve of 512 that only withdrawals may spend. A 512-message window that closes above 64
   messages per trade raises the placement floor to 2,048. Integer refill, caller's clock.
5. A requote costs two messages, cancel and replace. Both are spent or neither, never from the
   reserve. When the budget is short, updates go in order of quantity left x distance behind
   the touch, and the threshold for requoting widens as the bucket empties.
6. Conduct: four unfilled withdrawals in 60 seconds, over 75% of orders placed on one side of a
   book, stops further orders there. Requotes away from the touch while the other side fills
   are refused as layering.
7. Each pass withdraws what passed its time to live, what rests at a silent or quarantined
   venue and what rests on a book the cell no longer owns. A halted pass withdraws everything.
8. An order may carry a release time. If the gateway finds that time past by more than its
   tolerance, it withdraws the order. It never sends late; the cell records `release_late`,
   returns the capital and treats it as a break.

**Contract.**
```rust
// exists: qip_edge::cell
pub enum PricingPolicy { Marketable, RestAtMid { time_to_live: Duration } }
// new, replaces the text in OpenOrder::closed
pub enum CloseCause { Filled, Expired, MassCancel, VenueFailure, Unreleased }
```
- A message is billed only when sent; every cancel goes through one function.
- A cancel the budget cannot fund leaves the order open, journaled and retried.

**State and bounds.** 256 working orders, one bucket per venue, 512 conduct events per key.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| The gateway has no cancel path when the cell halts | Sends no cancel and journals `mass_cancel` with the count still resting | RK8, the owner (PL11) |
| The venue refuses a cancel | Records a break and halts: the order's state is unknown | EX8, RK8 |
| Quoting has spent the budget to the reserve | Refuses placements under `quote_budget`; withdrawals still go | PL8 |
| A report has no order, a wrong venue or a figure at or below zero | Books nothing and halts | EX8 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| The cancel is always fundable | After placements are refused, a mass cancel of every resting order is admitted; removing the reserve fails the test | Now |
| Halted or late means withdrawn | One pass after a halt nothing rests; a release past tolerance sends nothing | Now |
| Inside the venue's limit | Message rate and ratio stay under the stated limits for every second of a replayed burst day | 1,000,000 messages |

**Build steps.**
- [x] Pricing policies, time to live, mass cancel, release schedule and break handling
- [x] Token bucket with reserve and narrowing; requote billed as two messages
- [ ] Set each venue's bucket from its adapter's published limits, below them (EX7)
- [ ] Burst-day replay test of rate and ratio, then a drill a provider sandbox: cut the session with orders resting

### EX5 · Market making and market creation

| | |
|---|---|
| Lane | L0 for quoting and withdrawal in the cell; L2 for the quote policy and inventory limit; L3 for deciding whether a market may exist |
| Takes | The book mid and imbalance (PE8, PE10); inventory and correlated exposure (EX3, RK1); belief confidence (CO3); limits and budget (DE5); recorded venue, product and jurisdiction permissions (MN9) |
| Gives | Two-sided quotes to EX4; fills and markouts to MN4 and CO6; factory records for created, listed, seeded and withdrawn markets to MN1 |
| Waits on | Door 3 for any quote at a real venue. Door 1 and the licence that applies (MN9) for a market created outside. Until then quotes are priced and reported, and markets exist only on the simulated venue |
| Sources | v10.1 §29; v12.0 §18; v14.0 §47, §48, §72 |
| In the tree | partial. `backend/crates/services/qip-execution-engine/src/quoting.rs` (`quote`, `QuotePolicy`), `backend/crates/services/qip-execution-engine/src/market_creation.rs` (`MarketFactory`), `backend/crates/runtime/qip-kernel/src/quote_loop.rs` (`QuoteLoopReview`, reports and sends nothing). The cell places no two-sided quote; adverse selection is a bar-level proxy |
| Register | R12-EXEC, R13-EXEC |

**Why it exists.** Without a lean, inventory drifts until the limit stops the desk. Without a
measure of adverse selection the desk fills most when most wrong and reads that as success.

**How it works.**
1. Withhold, with a reason, when inventory is at its limit, belief is below its bar, or flow
   is both one-sided and moving against resting quotes.
2. Fair value = mid x (1 + k x imbalance x confidence / 10,000).
3. Half spread = base + a x volatility + b x adverse selection, in basis points. Above the
   ceiling the quote is withheld, never narrowed to fit.
4. Reservation skew = s x (inventory - target) / limit. Bid = fair less (half + skew), ask =
   fair plus (half - skew), so both lean toward the side that reduces inventory.
5. Size = budget x confidence x volatility factor x queue factor. An unknown queue place
   halves it. The side that adds to correlated exposure is cut by the share of its limit used.
6. Republish only when a price moves past the requote threshold, through EX4's budget.
7. Target: mark every fill against the mid at fixed horizons. That markout replaces the bar
   proxy, and a venue whose spread less markout is below zero over 500 fills is not quoted.
8. Every quote is one the system will trade at the size shown. No layering, spoofing or wash
   trade (Lock 1). EX4's conduct and self-trade gates apply to quotes as to orders.
9. Creating, listing and seeding each need an admission backed by the venue, the product rules
   and the jurisdiction. Quoting with no observable market also needs an origination mandate:
   valuation confidence 0.75 or more, why nobody else quotes, an adverse-selection model on 30
   observations, an exposure ceiling and a named approver.

**Contract.**
```rust
// exists: qip_execution_engine::quoting
pub fn quote(policy: &QuotePolicy, inputs: &QuoteInputs) -> Result<QuoteDecision>;
// new
pub struct Markout { pub venue: VenueId, pub horizon: Duration, pub mean_bps: f64, pub fills: u64 }
// new, spent from the reservation table EX6 uses
pub struct QuoteReservation { pub venue: VenueId, pub bid_size: Decimal, pub ask_size: Decimal }
```
- A `QuotePair` carries no venue and no order id. The tree has no path from it to an order, and
  a test reads the source to hold that.
- A quoted size is reserved, so a cycle cannot take the inventory behind a resting quote.
- No model output creates, lists or seeds a market (I2, I3). `CreationPermissions::admit` is
  the only mint of an admission.

**State and bounds.** 64 instruments per review; 64 markets of 20 levels; markouts capped.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Inventory reaches its limit | Withholds both sides. Reducing it is EX9's job, with an ordinary order | RK1, EX9 |
| A created market has no mark | The validity monitor withdraws it | MN1, MN9 |
| A permission is missing | No admission exists, so no market is created; the missing authority is named | KN4, MN9 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| No path to a venue | The quote arithmetic names no broker or order, and a full pass prices a pair and creates neither | Now |
| Inventory returns | On simulated flow with skew on, time at the limit is under a tenth of that with skew zero | 10,000 fills |
| Adverse selection is priced | Spread captured less markout, after fees, is above zero at the lower end of its 90% range | 500 fills per venue |
| Creation is closed by default | An empty register, or one permission of three, admits nothing | Now |

**Build steps.**
- [x] Quote arithmetic, review in the cycle, origination mandate, three-authority admission and
      the factory on the simulated venue
- [ ] Markout recording on simulator fills, per venue and horizon
- [ ] Shadow quoter in the cell: journal both sides each pass, send nothing (Door 3 for more)
- [ ] Quote reservations shared with EX6, with a test that a cycle cannot take reserved stock

### EX6 · Reflex mesh and multi-leg arbitrage

| | |
|---|---|
| Lane | L0 for the scan and the legs inside one cell; L1 for cross-cell epochs, reservations and unwind; L3 at the centre to propose the cycle whitelist and place inventory |
| Takes | Books (PE8); the signed `CycleWhitelist` of conversions and the desk's `CapitalGrant` (DE5); venue facts and settlement terms (EX7, EX8); peer edge states from other cells |
| Gives | Legs that are never netted, to EX1's one order path; the `OpportunityToken` of each committed cycle, to peer cells and the journal; offsetting orders for a broken cycle; refusals by gate and a journal to EX8, MN4 and CO6; rebalance tasks to DE5 and MN5 |
| Waits on | Door 3 for any real venue. Until then every leg fills on a simulator, and the peer cycle fills in paper on its own thread. A second cell waits on income (PL1) |
| Sources | v10.1 §31, §32; v12.0 §17; GCP v3.0 §7; v14.0 §48, §72 |
| In the tree | partial. `backend/crates/edge/qip-arbitrage/src` (`ArbitrageGraph`, `OpportunityScanner`, `unwind_plan`); `backend/crates/edge/qip-edge/src/arbitrage.rs` (`ArbitrageDesk`); `backend/crates/edge/qip-peer-link/src` (`ReflexPort`, `Saga`); `backend/crates/libs/qip-peer/src` (`OpportunityEpoch`). Linked by the node. No two deployed cells have coordinated |
| Register | R12-MESH, R12-REFLEX, R12-EXEC |

**Why it exists.** A multi-leg trade is one decision sent as several orders, and each can fail
alone: the system then holds a position nobody chose, with every single-order limit satisfied.
Speed alone is not an edge it can hold at small capital. The edge is in what it knows and in
complete, costed arithmetic: every fee, delay, borrow, tax and failed leg charged first.

**How it works.**
1. A node is (instrument, venue, representation, settlement stage, region). An edge is a
   trade, transfer or synthetic with its own costs. A free edge across stage or region is
   refused. Only conversions on the signed whitelist exist; uncovered books are reported.
2. Search finds cycles of 2 to 20 legs whose rate product exceeds one, confirmed in
   `Decimal`. It prices each at size on the cell's own books and deducts fees, slippage, carry,
   borrow, transfer, tax, settlement risk and fill probability. A stale book quotes zero.
3. A path router assigns one of eight execution paths, from four orders on one session to
   mirrored inventory that needs no live coordination. An unassignable cycle is refused.
4. Admission is whole or nothing: the per-pass cap, each leg's feasibility (DE1) and envelope,
   fixed cost against edge, settlement (EX8), fill-time dispersion, a region capital hold and
   message budget. The desk opens nothing while sizing is narrowed or a venue clock is skewed.
5. Legs go in plan order, least reversible first, on release instants that line up arrivals. A
   slow leg may rest first. A short fill resizes later legs, or stops them below the minimum.
6. A broken cycle withdraws what rests, sends one offsetting order per book its fills left
   open through `Cell::send`, and trips the cell's kill switch.
7. Across cells the pass only offers: its touch and a bounded `LegAuthority` go into a queue
   that cannot wait. A session thread pairs it with a peer crossing by at least 5 basis points
   after the measured round trip, reserves on both sides, and declares FIRE only when every
   leg is held at full size and the loss bound covers the worst recovery.

**Contract.**
```rust
// exists: qip_peer_link::boundary::ReflexPort
pub fn try_publish(&self, offer: impl Into<Offer>) -> bool; // full queue: counted drop
pub fn status(&self) -> PeerStatus;
// exists: qip_arbitrage::legs
pub fn unwind_plan(filled: impl IntoIterator<Item = (VenueId, ObjectId, BookSide, Decimal)>)
    -> Vec<UnwindOrder>;
```
- The port has no method that receives, joins, locks, waits or sleeps. An acceptance test reads
  the file and fails if one appears.
- A leg is never netted (EX3). FIRE never overrides the sending cell's own gate.
- A cycle whose guarantees cannot be met is rejected, never treated as riskless.

**State and bounds.** 4 open peer cycles, 2-second epochs, 64 edges per peer state.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A later leg is refused after earlier legs went out | Offsets the fills and halts the cell. An offset it cannot price is journaled as a break and the position stands | EX8, RK8 |
| A peer is partitioned or slow mid-epoch | The pass is untouched; the epoch expires unfired | EX8, PL8 |
| Fills drift inventory between regions | Raises a rebalance task naming the epoch | DE5, MN5 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| The pass never waits for a peer | With the peer unreachable, the decision thread and journal keep their deadlines; making `try_publish` block fails the test | Now |
| Broken cycles end flat | A three-leg cycle refused at leg three sends one offset per filled leg, then halts | Now |
| Predicted net edge is honest | At least 85% of realised results fall inside the 90% predicted range | 200 completed cycles |

**Build steps.**
- [x] Graph, search, whole-cycle admission, offset-then-halt, the no-wait port and paper saga
- [ ] Score every declined cycle against what it would have done, after unwind cost (CO6)
- [ ] Fill peer legs through the simulated venue (EX7), with rejects and partial fills
- [ ] Two simulated cells with injected delay and partition; unwind stays inside its bound

### EX7 · Venue adapters and onboarding

| | |
|---|---|
| Lane | L0 for the session and order calls; L3 for onboarding, measurement and review |
| Takes | Orders from EX1's one seam; venue terms and the legal page (MN9); account and credential entries (MN7); declarations and measurements of the venue (PE8); refusal evidence (DE1) |
| Gives | Acknowledgements, fills, open orders and custody statements to EX4 and EX8; rules, fees and fill times to DE1, DE7 and EX6; a venue's rung and any withdrawal to EX1 and RK8 |
| Waits on | Door 1 for a real venue account and Door 3 for a real order. Until then the only targets are the simulator and provider sandboxes, and no venue rises above the `simulated` rung |
| Sources | v10.1 §34; v12.0 §18; v14.0 §48, §59, §70 |
| In the tree | partial. `backend/crates/services/qip-brokers/src` (`VenueAdapter`, `AdapterClass`, `SimulatedExchange`, `DexVenue`, `RestOrderEntryAdapter`); `backend/crates/services/qip-lifecycle/src/venue_ladder.rs` (`VENUE_PROMOTION_CEILING`); `backend/crates/runtime/qip-kernel/src/venue_review.rs` (`assess`). No provider sandbox is connected |
| Register | R12-EXEC, R13-EXEC |

**Why it exists.** A venue that misdescribes its fees or order types surprises the system when
money is at risk, and one used against its terms loses the account. One contract and one ladder
make the hundredth venue a repeat of the first.

**How it works.** Adding a venue is a checklist. Each item is a record, and a missing one stops
the climb.
1. Legal check, read first: the owner may use this venue from where they live, and its terms
   permit automated trading (MN9, Lock 1). A silent term is asked about, never assumed.
2. Account in the legal person's real name, one purpose, one credential, no withdrawal right
   (MN7). A named operator approves the venue's terms before any signup.
3. Declaration: protocol, order types, minimum, tick and lot, rate limits, fee schedule with
   fixed floors, settlement terms, withdrawal policy and the reconciliation read.
4. Sandbox certification: connect, log on, lose the heartbeat, submit, partly fill, cancel,
   answer late, reject, resend. An ambiguous submit is not retried unless the venue dedups.
5. Conformance: every adapter passes one suite. An undeclared capability is refused.
6. Observed, then simulated (the current ceiling): measure book, fees and latency against
   step 3, then trade on recorded data and reconcile.
7. First shadow period: decisions on live data recorded and not sent, orders compared with what
   the book then did. Capped and full rungs are Door 3 acts, one venue per written acceptance.
8. An order book is not the only model. A request-for-quote venue needs a quote honour rate.
   A pool venue needs curve slippage, block-time finality, a front-running estimate and
   contract risk as its own exposure, or it stays observe-only.
9. A venue that draws most feasibility refusals is withdrawn. Two operators reinstate it.

**Contract.**
```rust
// exists: qip_brokers::adapter
pub enum AdapterClass { Simulated, Sandbox } // there is no third variant
pub trait VenueAdapter: Broker { /* venue_id, class, connection, requirements, orders */ }
// exists: qip_lifecycle::venue_ladder
pub const VENUE_PROMOTION_CEILING: GateStage = GateStage::Paper;
// new
pub struct VenueAcceptance { pub venue: VenueId, pub legal_page: String, pub expires_at: Timestamp }
```
- Order entry needs a `ReadyTicket`; cancelling does not. The adapter stamps fills simulated.
- The REST adapter refuses any address off the loopback proxy, before its credential is read. It
  cannot see where a hand-set listener forwards to: a committed sandbox list is the missing check.
- A credential reaches the process as a file and never appears in a record or log (MN7).

**State and bounds.** One session and rule table per venue. 512 fills and 256 kB per response.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Session drops or heartbeat stops | Ready ticket lapses, resting orders are cancelled where possible, then records are compared | EX8, RK6 |
| A submit times out with no answer | Treats the order as unknown and does not resend without venue dedup | EX4, EX8 |
| Measurement or terms differ from the record, or the legal page expires | Holds or demotes the venue and withdraws resting orders | DE1, MN9 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| One contract, no live class | Every adapter passes conformance, and no configuration yields a live venue | Now |
| Sandbox certification | All step 4 scripts pass against the provider's sandbox with no unexplained difference | First sandbox session |
| Shadow costs are honest | At least 85% fall inside the predicted range | 100 shadow orders per venue |

**Build steps.**
- [x] Adapter trait, simulated exchange and pool venue, REST order entry, conformance and safety
- [x] Ladder capped at `Paper`; withdrawal on refusal evidence with two-person return
- [x] A venue address off the loopback proxy is refused at every ceiling, before the credential
- [ ] Committed sandbox host list; refuse any endpoint not on it (EX1 reads the same list)
- [ ] `VenueAcceptance` record: no rung above observed without an unexpired legal page
- [ ] Certify one provider sandbox against the step 4 scripts

### EX8 · Reconciliation, dispersion and settlement

| | |
|---|---|
| Lane | L0 for the cell's comparison and the dispersion and settlement gates; L1 for halt delivery; L2 for the centre and the ledger |
| Takes | Confirmed fills and the drop copy, the venue's open-order account and custody statement (EX7); the cell's journal and `CellStateDelta` (EX1); settlement terms per venue |
| Gives | `ReconciliationBreak` and halts to RK8; a refusal under `settlement_reservation` or `fill_dispersion`; release instants to EX6; settled and in-settlement cash to MN1; fill times to DE7 |
| Waits on | Door 3 for a real venue's records. Until then the other side of every comparison is the simulator's |
| Sources | v10.1 §31, §32; v14.0 §48, §55 |
| In the tree | partial. `backend/crates/edge/qip-edge/src` (`DropCopyReconciler`, `Discrepancy`, `ResumeDiscipline`, `SettlementTerms`, `ReleaseSchedule`); `backend/crates/runtime/qip-kernel/src/central/plane.rs` (`BreakOrigin`, `record_halt`); `backend/crates/apps/qip-ledgerd/src/store.rs` (`compare_custody`). No real venue record has been compared |
| Register | R12-EXEC, R12-REFLEX |

**Why it exists.** A system that trusts its own record checks every limit against fiction. A
restarted cell once traded without knowing what the dead process left resting: both records
were empty, so they agreed. A cycle spending unsettled proceeds is funded by nothing.

**How it works.**
1. Cell against venue, every pass: confirmed fills against the drop copy, both directions, on
   quantity and price. A resting unfilled order is on neither side. A clean result retires
   closed orders.
2. On restart the cell forms no order until each venue's own account of open orders agrees.
3. Ledger against venue: the venue's custody statement against the cell's booked fills at the
   same chain position. Any difference halts the whole cell.
4. Centre against cell: `ingest` takes the cell's breaks and adds its own, a fill on an order
   it never saw sent or beyond that size. Directions are `cell_over_venue`, `venue_over_cell`,
   `detail_only` and `unsent_fill`.
5. A break is journaled, counted and halts the cell. Nothing is auto-corrected. The owner
   clears it. Today the API refuses to, because it cannot date the operator's presence.
6. Dispersion: the cell times each venue from send to report. A cycle whose venues differ by
   more than the bound is refused. Legs are released `max_median - median` apart, so they
   arrive together. A venue with too few samples is counted, not refused.
7. Settlement: a venue is instant or on a calendar with cut-off, availability time and
   holidays. A leg that would spend proceeds still settling vetoes the whole cycle. There is no
   margin or credit bridge, so only settled capital and held inventory fund a leg.
8. A venue with no terms is assumed neither instant nor slow: its dependent legs go unjudged
   and a gauge counts it. EX7 lets no such venue climb to shadow. A multi-venue trade is
   complete when every leg's proceeds are usable on its own calendar, not at the last fill.

**Contract.**
```rust
// exists: qip_edge::dropcopy
pub enum Discrepancy { UnknownToCell { .. }, UnknownToVenue { .. },
    QuantityDiffers { .. }, PriceDiffers { .. } }
// exists: qip_edge::settlement::SettlementTerms
pub fn available_at(&self, filled_at: Timestamp) -> Result<Timestamp>;
// exists: central::plane
pub enum BreakOrigin { Book, UnsentFill }
```
- Only the venue's own statement clears a restart. The cell never synthesises one.
- A break halts. No code edits a record to make two agree.

**State and bounds.** Break details are capped and the excess counted. An account names at most
256 orders. Fill times keep 64 samples per venue and need 3. The default bound is 250 ms.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Cell and venue disagree | Trips the cell's kill switch | RK8, MN1 |
| Venue custody differs from the ledger | Offers a halt the API carries to the cell, unacknowledged until sent | MN1, RK8 |
| Custody statements age | Sizes down: stale after 2 missed periods, unavailable after 4 | RK6, RK8 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Both directions and weekends | Each of the four arms fires on a planted case, and a Friday T+1 fill waits for Monday | Now |
| Planted breaks are caught | 100% of 1,000 planted differences halt before the next order | Now, on the simulator |
| Equalising works | Median leg-arrival spread halves against unscheduled sends | 200 delayed cycles |

**Build steps.**
- [x] Drop-copy, restart, custody and centre comparisons; dispersion and settlement gates
- [ ] Keep a break halt across a restart until the owner clears it; I found nothing that does
- [ ] Refuse, not skip, a dependent leg at a venue with no terms once that venue is shadowed
- [ ] Owner's page action that clears a halt with a fresh proof of presence (PL11)

### EX9 · Position lifecycle and divestment

| | |
|---|---|
| Lane | L2 at the centre: state, review, ranking, disposition. L0 in the cell: the reduce-only order |
| Takes | Fills and `LedgerEvent` records (EX8, MN1); thesis and horizon from the sizing that opened the position (DE3); retirement (VS4) and kill decisions (MN4); corporate actions and expiries (PE4, PE8); halts (RK8) |
| Gives | A lifecycle state for every holding; a `Dispositions` slot in the signed payload to EX1; reduce-only intents into EX3; realised results to MN4 and CO6; tax lots to MN8 |
| Waits on | Door 3 for any real exit. Until then every exit is a simulator or sandbox order |
| Sources | v10.1 §35; v14.0 §48 |
| In the tree | partial. `backend/crates/libs/qip-portfolio/src/lifecycle.rs` (`PositionLifecycle`); `Platform::review_position_mandates` and `begin_deliberate_close` in `backend/crates/runtime/qip-kernel/src/platform.rs`; `RetirementDisposition` in `backend/crates/runtime/qip-kernel/src/central/learning.rs`; `disposition_intents` in `backend/crates/edge/qip-edge/src/cell.rs` |
| Register | R12-ASSET |

**Why it exists.** Selling tends to happen as a side effect of buying. Then a retired strategy
leaves a lot nobody owns, a position outlives its reason, and a need for cash sells a hedge
first. In this tree `begin_unwind` once had no caller, so a book being sold down read `Held`.

**How it works.**
1. Six states: `Opened`, `Held`, `Flagged`, `Unwinding`, `Orphaned`, `Closed`. Only legal edges
   move, `Closed` is terminal, and a concern is recorded before any unwind starts.
2. A holding carries mandate, target weight, hypothesis, horizon and kill rule. One with no
   stated purpose is flagged on each LEARN pass until it is sized or unwound.
3. A sweep flags a passed horizon with no live signal, an expired belief or a decaying strategy
   (GR3). Without a fresh reason to hold, the position unwinds.
4. Retired lots are derived from ledger and books on each call, never from a second schedule.
   The centre ships `flatten_by` = minus the lot. Disagreeing lot claims are a reconciliation
   break, not an instruction (EX8). No lot is reassigned to another strategy.
5. The cell trades `min(|flatten_by|, |held|)`, only toward flat, valid 60 seconds. It needs no
   capital grant and no size multiplier, but still meets routing, DE1, netting and RK0.
6. A routine reduction is paid from cash and bills first (MN5), then ranked: failed thesis,
   better tax lot, cheapest exit on the liquidity ladder, least harm to remaining hedges. It
   never takes collateral backing a position that stays.
7. A forced exit (kill rule, drawdown step, expiry, delisting, merger) may pay a bad price and
   says so. A dated instrument is closed or rolled before expiry by a written rule.
8. A corporate action adjusts shares and cash on every book together. A terminal one (delisting,
   failure, merger) flags the holding and forms an exit or a write-down.
9. A halted cell forms no intents, so it holds. Flattening under a halt is the owner's call.

**Contract.**
```rust
// exists: qip_portfolio::{PositionLifecycle::transition, Portfolio}
pub fn flag_position(&mut self, object_id: &ObjectId) -> Result<bool>;
pub fn begin_unwind(&mut self, object_id: &ObjectId) -> Result<bool>;
// new
pub enum ExitReason { Trim, ThesisFailed, HorizonPassed, Retired, KillRule, Expiry, Terminal }
pub fn unwind_rank(lots: &BTreeMap<String, ExitCandidate>) -> Result<Vec<String>>;
```
- An exit never takes a lot through flat. Every exit names its reason.

**State and bounds.** One record per open holding. `Dispositions` is re-derived each cycle.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| The cell holds no lot the instruction names, or the sign would add to it | Refuses under `disposition` and moves nothing | EX8 |
| Books and the cell's report disagree on a retired lot | Records the refusal with both figures and sends no quantity | EX8, RK8 |
| A merger or delisting reaches a holding that only share-count actions adjust | Target: flags it. Today the desk lot is left unchanged | RK4, MN1 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Reduce-only holds | For 10,000 generated lots and instructions, no result grows the lot or changes its sign | Now |
| Nothing is orphaned | Retire a strategy with open lots on the simulator: each reaches zero and leaves the list | Now |
| Nothing is held by inertia | A holding past its horizon is flagged on the next pass; deleting the sweep fails the test | Once the sweep exists |

**Build steps.**
- [x] Lifecycle table, mandate flag, sell-to-flat unwind, splits and dividends on the books
- [x] Retirement disposition journaled, shipped by `qip-api` and worked reduce-only by the cell
- [ ] Sweep `position_horizons` and flag each elapsed one
- [ ] Flag a holding on a terminal corporate action and form its exit
- [ ] `ExitReason`, then `unwind_rank` over `LotSelection` and `LiquidityLadder`; roll rule

### EX10 · Event and prediction markets

| | |
|---|---|
| Lane | L3 for definitions, resolution rules and forecasts; L2 for pricing, sizing and paper quotes |
| Takes | Contract definitions, books and source observations (PE1, PE2, PE7); a calibrated forecast (CO4) and `BeliefState` (CO3); a `CapitalGrant` (DE5) |
| Gives | Paper quotes and fills; refusals by name; a `ScoredForecast` for each resolved contract to GR2, GR5 and MN4 |
| Waits on | Door 3 for any real stake. Before that, a legal page for each venue and jurisdiction, the owner's written acceptance of the venue and a licensed event source. Until then forecasts are scored in shadow and nothing is sent |
| Sources | v12.0 §19; v14.0 §47, §48, §50 |
| In the tree | partial. `backend/crates/services/qip-prediction/src` (`EventMarket`, `MarketResolution`, `AccessBook::admit_event_order`, `ScoredForecast`); `backend/crates/runtime/qip-kernel/src/event_markets.rs` (`EventMarketPlane`), opened by the deep brain's breadth plan over a synthetic venue |
| Register | R12-EVENT |

**Why it exists.** A yes-or-no contract puts a price on a belief and ends in an answer, so it is
the first place forecasts become scored money. The risk is the small print: a right view loses
if the contract resolves on another source, time or wording.

**How it works.**
1. A definition is stored under the time it became knowable: outcomes, criteria as data, the
   named source, payoff, fee schedule, and what happens when the result is undetermined.
2. Resolution moves only when the market's own criteria, evaluated on that source's
   observations, agree with the oracle's report. A disputed or overdue market does not settle.
3. `AccessBook` admits each order by entity, jurisdiction, age, venue and product. An empty
   book refuses all. Regulated wagering is refused on this path.
4. The price is the first forecast: `used = market + w x (own - market)`. `w` starts at zero in
   each category and grows only as scored forecasts beat the market there.
5. `edge = |used - price| - fees - spread - impact`, less a haircut for resolution risk. Below
   the set margin there is no bet, which is the usual answer.
6. For a contract paying 1 that costs `c` all in, with `p = used`, growth-optimal size is
   `f = (p - c) / (1 - c)` of bankroll. The system takes a quarter, then caps it at 1% per
   position and 10% in total at pilot. Contracts that lose together count as one.
7. A complete set of outcomes priced under the payoff after fees is arbitrage, sized against
   depth. It is taken whole or not at all, and each leg carries EX6's leg risk.
8. On a final resolution the paper book settles, and both probabilities are scored on Brier
   and log loss. A quote learned after the system's forecast is refused as leakage.
9. Orders take EX1 to EX4 through an EX7 adapter. No model sets a size or a limit (I3).

**Contract.**
```rust
// exists: qip_prediction::access::AccessBook
pub fn admit_event_order(&self, entity: &str, venue: &VenueId, product: &str)
    -> Result<OrderPermit>;
// exists: qip_prediction::scoring
pub fn compare(forecasts: &[ScoredForecast]) -> Result<BrierComparison>;
// new: zero when p <= cost
pub fn binary_stake(p: Probability, cost: Decimal, fraction: Decimal) -> Result<Decimal>;
```
- No forecast is scored against an unfinal, void or foreign resolution.
- A synthetic source is research only and supports no claim of skill.

**State and bounds.** At most 32 listed markets (`MAX_EVENT_MARKETS`) and the latest book per
outcome. Definitions keep every version. Paper positions and cash are in memory.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| The oracle's report contradicts the criteria, or nothing was observed | Refuses it by name; the market stays pending | PE7, RK6 |
| Two venues' contracts share a title and differ in source | Treats them as different; prices the difference or refuses the pair | EX6 |
| The venue's terms or the law change | Target: the legal page expires and the venue admits no order | MN9, RK6 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Resolution cannot be asserted | A contradicting or unobserved report leaves the market pending; removing the check fails | Now |
| The forecast beats the price | Paired Brier difference favours the system by 2 standard errors, after costs | 100 independent decisions over 60 days |
| No edge, no bet | With `w = 0`, no directional order is formed on any generated book | With `binary_stake` |

**Build steps.**
- [x] Definitions, resolution, access gate, set arbitrage and Brier comparison, with tests
- [x] Kernel plane on a synthetic venue: discover, price, paper quote and settle
- [ ] Feed CO4's forecast in: today the plane's belief comes from the books' own prices
- [ ] Call `ScoredForecast::new` and `compare` from LEARN, add log loss and journal it: no caller today
- [ ] `binary_stake`, then fills for resting quotes through a simulator, not instant set fills
- [ ] Resume the paper book from the event log; one legal page per venue (MN9)

---

## Part 11. Risk (RK)

The risk plane answers what could go wrong, and stops it. It is a stack with one rule: RK0 to
RK3 decide and are deterministic, RK4 to RK6 advise and can only tighten a limit and never loosen
one, RK7 watches the others, and RK8 stops everything. Risk is measured on the whole book after
the proposed trade, never on the trade alone, and when the stack stops reporting, new risk stops.
Without this plane one good forecast is sized into a loss the book cannot repair (Lock 2), and
without the rule a model's opinion becomes a limit (I2, I8). The repository has already shipped
limits that read as protection and could not fire. Each entry below names the ones it knows, and
the test that now proves the opposite.

### 11.1 Layers

| ID | Layer | It does | Lane | In the tree |
|---|---|---|---|---|
| [RK0](#rk0--hard-limits-and-the-unified-risk-gate) | Hard limits and the unified risk gate | Refuses an order that would break a limit, before the order exists. Never asks a model | L0, L2 | built and tested |
| [RK1](#rk1--exposure-and-hierarchical-aggregation) | Exposure and hierarchical aggregation | Keeps running exposure counters from one position up to the whole book, so a check costs the same at any strategy count | L0, L2 | partial |
| [RK2](#rk2--tail-risk) | Tail risk | Computes value at risk and expected shortfall by more than one method, each keyed by its limit's own confidence, and backtests the numbers themselves | L2, L3 | partial |
| [RK3](#rk3--stress-and-scenarios) | Stress and scenarios | Replays past crises, applies invented and generated shocks, solves for the move that reaches a halt, and withholds capital for the worst world | L0, L2, L3 | partial |
| [RK4](#rk4--model-and-data-risk) | Model and data risk | Keeps an inventory of every model and shrinks size as calibration, drift or data health worsens. Advises; tightens only | L0, L2, L3 | partial |
| [RK5](#rk5--regime) | Regime | Recognises calm, stressed and broken markets and tightens limits for each. Advises; tightens only | L0, L2, L3 | partial |
| [RK6](#rk6--outside-risk) | Outside risk | Watches venue failure, frozen withdrawals, counterparty, legal and tax exposure and credential health. A failed venue halts that venue only | L0, L2, L3 | partial |
| [RK7](#rk7--watching-the-risk-stack) | Watching the risk stack | Tests a limit that has refused nothing for a long time, and makes a second, simpler calculation agree with the first | L2, L3, L5 | partial |
| [RK8](#rk8--halts-the-kill-switch-and-degradation) | Halts, the kill switch and degradation | Stops new risk by scope, by venue or everywhere. Anything may trip it; only the owner restarts | L0, L1, L2 | partial |

### 11.2 How they connect

```
DE2 size, DE5 grant -> net intent (EX3) -> DE1 feasible? -> RK0 gate -> EX4 order -> EX8 fill
                                                             |  a refusal names one limit
  every fill (EX8) -> RK1 counters -> RiskState ------------>|  -> MN1 record, CO6, RK7
  equity returns (MN1) -> RK2 tail figures, by confidence -->|
  RK3 worst world -> reserve -> survival ceiling (DE5) ----->|        RK0 to RK3 decide
  - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - -
  RK4 model and data (GR3, PE5) --+
  RK5 regime (CO3) ---------------+-> factors in (0, 1] -> DE2, DE5, RK0 bounds: tighten only
  RK6 outside (EX7, MN7, MN9) ----+
  RK7 watches RK0 to RK6: idle limits, second calculation, planted faults -> KN3, PL8
  RK8 halts: any layer trips, only the owner clears (KN6) -> EX1 cells, EX4 cancels
```

### 11.3 What the register says

| Domain | Rows | Complete or deploy-ready | Partial | Missing | Blocked | Wired into a binary | Proven end to end |
|---|---|---|---|---|---|---|---|
| R12-RES | 61 | 25 | 32 | 4 | 0 | 29 | 0 |
| R12-RISK | 49 | 42 | 7 | 0 | 0 | 47 | 0 |
| R13-RES | 3 | 3 | 0 | 0 | 0 | 0 | 0 |
| R13-RISK | 3 | 3 | 0 | 0 | 0 | 0 | 0 |

Measured 2026-12-29. The risk rows are mostly built and linked into a binary (47 of 49 in
R12-RISK), the resilience rows are more than half partial, and the six newer rows are tested but
linked by nothing. No row in any of the four domains is proven end to end, because nothing is
deployed.

### 11.4 Done when

- Every limit in every shipped set has fired in a test, and the test fails when the limit is
  removed or the producer of its figure is unplugged.
- No crate that evaluates a limit can reach a model: the dependency test passes, and the monitor
  has exactly one caller, which holds the cost router's deterministic witness.
- RK2 has 250 daily observations with the count of exceptions inside its expected range, and the
  worst real day of each quarter was inside a scenario RK3 had already tested.
- Every schedule RK4 to RK6 can apply is a table of constants no larger than one, proven by a
  test that lists them, and a planted model fault lowers size before it costs money.
- RK7 catches planted faults in the risk code at 95% or better.
- The weekly drill trips and clears the stop, and the record shows both.

### RK0 · Hard limits and the unified risk gate

| | |
|---|---|
| Lane | L0 in the cell: the same checker before every placement, on what the cell itself holds. L2 at the centre: every order, and the standing book once a cycle |
| Takes | A net intent from EX3 that DE1 found feasible, sized by DE2 inside a `CapitalGrant` from DE5; the `RiskState` from RK1 with RK2's tail figures and RK3's ceiling; the limit set, narrowed by the `RiskEnvelope` |
| Gives | Silence, or a refusal naming each limit that binds, to EX4 and EX1; every verdict, silence included, to MN1 as a `LedgerEvent`, to CO6 for scoring and to RK7; a halt request to RK8 |
| Waits on | Nothing in paper and shadow. A looser bound waits on the owner, told 72 hours ahead (KN6); a limit named in a door's acceptance changes only by the owner's hand |
| Sources | v10.1 §25, §33; v12.0 §14; v13.0 §43; v14.0 §48, §62, §66 |
| In the tree | built and tested. `backend/crates/libs/qip-risk/src/limits.rs` (`LimitKind`, `LimitSet`), `backend/crates/services/qip-risk-engine/src/pretrade.rs` (`PreTradeChecker`), `backend/crates/edge/qip-edge/src/risk_gate.rs` (`CellRiskGate`). Shipped bounds differ from steps 4 and 5: daily loss caps at 4% and halts at 5%, drawdown caps at 15% and halts at 20%, and nothing halves sizes |
| Register | R12-RISK, R13-RISK |

**Why it exists.** A limit that cannot fire reads as protection and is not. One shipped in
every default limit set: `MaxExpectedShortfall` read a map that was always empty and could never
trigger. The value-at-risk, daily-loss, counterparty and venue caps failed the same way.

**How it works.**
1. A strategy's own budget is checked before netting; a contribution over it is dropped whole.
   Today only tests call that check (RK1).
2. EX3 nets the rest, DE1 finds it feasible, and the gate projects the whole book after the
   trade. The unfilled part of every resting order is charged and never netted across sides.
3. Each limit answers within, binds or uncomparable. A figure that is not finite, or that its
   producer could not compute, refuses at any size. The verdict is silence or a refusal.
4. Loss rules are limits. A loss of 3% of capital in a day halts, and the owner restarts (RK8).
5. At 10% below the peak every size halves; at 20% everything halts and returns to shadow.

**Contract.**
```rust
// exists: qip_risk::limits::LimitKind. 24 arms on 2026-12-29 (count the arms of LimitKind::label): MaxOrderNotional MaxPositionNotional
// MaxPositionWeight MaxLeverage MaxNetExposure MaxConcentration MaxAxisWeight MaxBucketExposure MaxVolatility MaxValueAtRisk MaxExpectedShortfall
// MaxDrawdown MaxDailyLoss MinLiquidity MaxDaysToLiquidate MaxCounterpartyExposure MinCashBuffer MaxVenueExposure MaxVenueNotionalRate MaxSurvivalGross MaxMarginUtilisation MinFundingBuffer MaxBookGamma MaxBookVega
pub fn check(&self, order: &ProposedOrder, current: &RiskState, at: Timestamp) -> Result<PreTradeResult>; // exists: qip_risk_engine::pretrade
```
- No model is on this path (I2): only the cost router mints the `DeterministicGate` it demands.
- The gate never approves and never trims. Yes comes from the grant; the gate only says no.
- A start-up file may move a bound, never remove a control (I12); RK4 to RK6 only narrow (I8).

**State and bounds.** Limits are fixed at start-up: 22 ship, and the kernel adds the survival
ceiling. The gate keeps no history. The monitor's observation list has no cap today.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A figure is missing or not finite | Refuses, and never trims: no size makes an uncomputed figure computable | RK7, RK8 |
| A limits file drops a control or changes a kind; a cell is handed a limit whose figure it does not keep | The process stops at start-up and does not fall back to the shipped set; the cell's gate refuses the whole set at installation | KN6, EX1 |
| A breach lasts 3 observations in a row, or 4 hours | The scope goes reduce-only, then halts; a hard stop halts everything | RK8 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Every limit can pass, can veto, and fires on a real book | `every_limit_kind_has_both_fixtures` passes and a new arm with no fixture pair fails to compile; `the_expected_shortfall_limit_can_actually_fire` fails when shortfall is swapped for value at risk | Now |
| No model can reach a limit | `no_safety_critical_engine_can_reach_a_language_model` and `only_the_cost_router_mints_a_deterministic_gate` pass; `RiskMonitor::observe` has one production caller | Now |

**Build steps.**
- [x] 24 limit kinds with fixtures, the three-way answer, the cell's gate, the routing witness
- [ ] A writer for the venue exposure map, and a shipped venue limit in the same change
- [ ] Every shipped limit breaches through the kernel's own `risk_state`, as shortfall does
- [ ] The loss rules of steps 4 and 5 as shipped bounds; a cap on the monitor's observations

### RK1 · Exposure and hierarchical aggregation

| | |
|---|---|
| Lane | L0: a fixed number of counter updates for each fill, in the cell and at the centre. L2: shared-cause buckets, clusters and a full recount, once a cycle |
| Takes | Fills from EX8, with each instrument's axes (sector, country, counterparty, custodian) from PE4; prices from PE8 for marks; returns from PE10 for factor loadings and correlations; the causal graph from CO5, where a driver's loading is its edge strength times its confidence; equity and cash from MN1 |
| Gives | The `RiskState` RK0 checks, to RK0, RK2 and RK3; bucket and cluster weights to DE3 and DE6; each strategy's own gross to MN4; a recount difference to EX8 and RK8 |
| Waits on | Nothing |
| Sources | v10.1 §25, §28; v12.0 §14; v14.0 §48, §66 |
| In the tree | partial. `backend/crates/libs/qip-risk/src/aggregate.rs` (`RiskAggregates`, `AggregateFigures`), `backend/crates/libs/qip-risk/src/shared_cause.rs` (`SharedCauseExposure`), fed by `backend/crates/runtime/qip-kernel/src/shared_cause.rs`. The counters are fed from fills. Only tests call the budget gate before netting (`admit_contribution`), the kernel books a fill under its cell and not its strategy, and nothing recounts each cycle. The book is carried at cost with no marks, so an open loss is invisible until a fill realises it. No way level, no family producer, no correlation clusters |
| Register | R12-RISK |

**Why it exists.** A sum of limits below is not a limit above. Two hundred strategies can each
sit inside their own limit while holding the same bet, and the book then carries it two hundred
times. A check that walks every strategy to find out is slowest when the book is busiest.

**How it works.**
1. A fill moves a fixed set of counters: signed position, gross (by the change in absolute
   position), net, cash, one bucket for each declared axis, and the strategy's own gross.
2. Long and short net inside one instrument. Inside a bucket, absolute positions add. A shared
   cause never nets: a position adds `|notional| x |loading|` to every bucket it loads on.
3. Levels run position, strategy, way, venue, region, book. Only a strategy's budget is checked
   before netting. Every other level is checked once, on the net, against its own cap.
4. Holdings that lose together are one bet. Positions whose 60-day return correlation is 0.7 or
   more are joined (union-find) and capped as one position. Under 20 shared days: `unmeasured`.
5. (new) Each cycle a full recount from MN1 must equal the counters exactly, or the scope halts.
   Today one test compares the two and no cycle does.

**Contract.**
```rust
pub fn apply_fill(&mut self, strategy: &str, instrument: &str, axes: &BTreeMap<String, String>, signed_notional: Decimal) -> Result<()>; // exists: qip_risk::aggregate
pub fn admit_contribution(&self, strategy: &str, additional_notional: Decimal, budget: Decimal) -> Result<()>; // exists: qip_risk::aggregate
pub fn clusters(returns: &BTreeMap<String, Vec<f64>>, threshold: f64, min_overlap: usize) -> Result<BTreeMap<String, String>>; // new
```
- Every cap is a share of equity, so the order under check cannot move its own denominator.
- A level whose source could not be read refuses. Empty is not absent, and absent is not zero.

**State and bounds.** One counter for each instrument held, axis bucket and strategy. Starting
caps: 4,096 instruments, 64 buckets an axis, 1,024 strategies; the tree sets none today.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| The causal graph or a loading cannot be read | Files that level as unevaluated, and RK0 refuses; it never reads as a clean book | RK0, RK7 |
| A fill names a blank strategy or instrument, or a mark is not finite | Refuses the update and keeps the old figure; the difference shows at the recount | EX8 |
| The counters and the recount differ | A reconciliation break: the scope stops taking new risk until the difference is explained | EX8, RK8 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Constant cost, exact counters, no netting of a shared driver | `the_aggregate_check_reads_the_same_fixed_figures_at_eight_strategies_and_at_five_hundred_and_twelve`, `the_incremental_counters_agree_with_a_full_recount` and `a_long_and_a_short_that_share_one_driver_do_not_net_each_other_away` pass | Now |
| Clusters catch joint losses | On days the book loses over 1%, the largest cluster carries the largest share of the loss more often than chance, at 95% confidence | 250 trading days |

**Build steps.**
- [x] Counters, axis caps on equity, factor and driver buckets; the budget gate as tested code
- [ ] Call the budget gate before netting; book fills under the strategy; recount each cycle
- [ ] Marks: carry open positions at the last price, so drawdown and daily loss see an open loss
- [ ] Way and venue levels; a family bucket once fills carry the strategy that asked for them
- [ ] `clusters` and a cluster cap; then shared-cause caps on the book after the order

### RK2 · Tail risk

| | |
|---|---|
| Lane | L2: figures each cycle and for each order. L3: the daily comparison of realised loss with the figure, and the tests on it |
| Takes | Daily book returns from MN1; each held instrument's daily returns from PE10; weights after the proposed trade from RK1; the confidence each limit names, from RK0's set |
| Gives | Value at risk, expected shortfall and volatility, keyed by confidence, into the `RiskState` RK0 checks; the gap between methods to RK4 and RK7; exception counts and test results to RK7 and the owner (KN6) |
| Waits on | Nothing to compute. The backtests wait on samples (see Proof); until a test is measurable it reports and changes nothing |
| Sources | v14.0 §66 |
| In the tree | partial. `backend/crates/libs/qip-risk/src/metrics.rs` (`historical_var`, `parametric_var`, `expected_shortfall`) and `RiskState::with_tail_risk` in `backend/crates/libs/qip-risk/src/limits.rs`. The gate reads the historical figure only, over 256 points of realised equity sampled once a cycle (`record_equity` in the kernel); the figure does not move with the order under check; no coverage or independence test |
| Register | R12-RISK |

**Why it exists.** Exposure says how much is held, not how much a bad day takes. Value at risk
says how far a bad day reaches; expected shortfall says how bad the days beyond it are, which
decides whether a position can be survived. A risk number that nobody scores is a guess.

**How it works.**
1. Two daily series: the book's own return from MN1, and the return today's holdings plus the
   proposed order would have earned on each of the last 250 days, `sum(w_i x r_i,t)`.
2. Two methods on each. Historical: with `q` the `1 - c` quantile, VaR is `-q` and shortfall is
   minus the mean of returns at or below `q`. Normal: VaR is `-(mean + z x sd)`.
3. A limit reads the largest of the four at its own confidence `c`, stored under `c`'s own key.
4. Each day the realised return meets yesterday's figure. A loss beyond VaR is an exception.
5. Too many exceptions multiply the tail bounds by 0.75 until coverage passes. Too few change
   nothing: only the owner loosens (I8).

**Contract.**
```rust
pub fn with_tail_risk(mut self, limits: &LimitSet, returns: &[f64]) -> Self; // exists: qip_risk::limits::RiskState; keys each figure by format!("{confidence:.2}")
pub struct CoverageBacktest { confidence: f64, days: u32, exceptions: u32, lr_coverage: f64, lr_independence: Option<f64> } // new
pub fn backtest(realised: &[f64], predicted_var: &[f64], confidence: f64) -> Result<CoverageBacktest>; // new
```
- Tail figures are statistics, `f64`. Equity crosses from `Decimal` once, where the series is
  recorded, and nothing crosses back. A set whose confidences share a key is refused.

**State and bounds.** 250 daily returns for each instrument held, and 1,000 days of predicted
and realised book figures. Older points are dropped; the ledger stays the record.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Fewer than two returns, or one that is not finite | Files value at risk, shortfall and volatility as unevaluated, and RK0 refuses; a book that cannot be measured is not a book with no risk | RK0 |
| An instrument has under 60 days of history | Charges it the worst one-day move RK3's library holds for its factor, never zero | RK3 |
| Historical value at risk is over 1.2 times the normal figure | Reads the larger and reports a fat tail | RK4, RK7 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Figures exist, are keyed right, and refuse when thin | `value_at_risk_is_keyed_and_bound_the_same_way`, `expected_shortfall_always_exceeds_value_at_risk` and `a_series_too_short_to_measure_files_every_tail_figure_unevaluated` pass | Now |
| Coverage (Kupiec) | With `p = 1 - c`, `T` days and `x` exceptions, `-2 ln[(1-p)^(T-x) p^x / ((1-x/T)^(T-x) (x/T)^x)]` is at most 3.84. At 99% that is 1 to 6 exceptions in 250 days, 2 to 9 in 500, 5 to 16 in 1,000 | 250 trading days; at 99%, zero exceptions cannot fail before day 192 |
| Independence (Christoffersen), and shortfall | Exceptions do not cluster: from day-pair counts `n00, n01, n10, n11`, with `pi01 = n01/(n00+n01)`, `pi11 = n11/(n10+n11)` and `pi` the pooled rate, `-2 ln(L(pi) / L(pi01, pi11))` is at most 3.84. Mean exception loss over predicted shortfall is between 0.8 and 1.2 | 10 exceptions: 200 days at 95%, 1,000 at 99%. Shortfall: 25 exceptions, 1,000 days at 97.5% |

**Build steps.**
- [x] Historical and normal figures; the cold-start refusal; a key for each limit's confidence
- [ ] Daily returns on the UTC day, and the gate reading the larger of the two methods
- [ ] The holdings series, so a tail figure moves with the order under check
- [ ] `backtest` with both tests, run on a planted series whose exceptions cluster

### RK3 · Stress and scenarios

| | |
|---|---|
| Lane | L2 reprices the open book every cycle and withholds capital. L3 searches for new and worse worlds. L0 runs no scenario and acts inside the bound it was shipped |
| Takes | Positions and equity from MN1; betas and price history from PE10; the causal graph from CO5 and generated worlds from CO9; days to exit from RK1; a regime flip from RK5 |
| Gives | `StressReport`; the stressed reserve that DE5 withholds; scenario loss limits in the `RiskEnvelope` RK0 enforces; failed worlds to DE3 for hedges, to CO6 and to RK7 |
| Waits on | Nothing for the paper book. Stressing money at a real venue waits on Door 3 |
| Sources | v10.1 §23, §25; v12.0 §14; v14.0 §66 |
| In the tree | partial. Library and tester in `backend/crates/libs/qip-contracts/src/scenario.rs` (`standard_library`, `StressTester`, `causal_scenario`); generated worlds in `backend/crates/services/qip-survival/src/tail.rs` (`survival_worlds`, `composed_scenario`); reserve in `backend/crates/services/qip-survival/src/survival.rs` (`tail_response`); run each cycle by `stress_the_book` in `backend/crates/runtime/qip-kernel/src/platform.rs`. No reverse stress. `ScenarioLimit` in `backend/crates/libs/qip-contracts/src/risk_envelope.rs` is enforced by nothing |
| Register | R12-RISK |

**Why it exists.** A tail figure from RK2 comes from the returns the book has seen. The loss that
ends a book is often one it has not seen: a gap, a venue that stops answering, a model that was
wrong about which legs offset. Without this layer the first test of that world is the world.

**How it works.**
1. A scenario is named factor shocks, a stressed correlation, a liquidity multiplier of at least
   1 and stated provenance. A position moves by `notional x beta x shock` (sign inverted for
   rates and credit) and pays `gross x base cost x multiplier` to leave.
2. The library holds 8 entries, historical and invented. Built beside it: two entries joined, a
   shock walked through the causal graph from each driver at both signs, and a sequence signing
   every library factor against the book, bounded by the largest library move.
3. Worlds off the book need no beta: counterparty failure (20% of custodied gross), model
   failure (worst excursion, 50% where history is short), liquidity freeze, venue outage, gap,
   correlation inversion, poisoned marks, multi-market shock, contagion and regime flip.
4. Reverse stress asks what move reaches a halt. With book sensitivities `w`, factor covariance
   `S` and loss to halt `L`, the most plausible move is `m* = -L S w / (w' S w)`, at
   `L / sqrt(w' S w)` standard deviations. Liquidity is solved by bisection on the multiplier.
5. A result becomes a limit twice. The worst loss fraction `f` above a tolerance of 0.20
   withholds `(f - 0.20) x equity` before any opportunity is funded. Each `ScenarioLimit` caps
   the loss of one named world, checked by RK0 on the book after the trade.
6. A loss that is not a number refuses the construction; what nothing measures is named. Library and book worlds run every cycle, before DECIDE; L3 searches daily for a worse one.
   Each quarter a worst real day outside the tested set adds a scenario through KN3, which may
   add or harshen and never soften by itself.

**Contract.**
```rust
// exists: qip_contracts::scenario, and ScenarioLimit in qip_contracts::risk_envelope
pub struct Scenario { pub name: String, pub description: String, pub shocks: Vec<FactorShock>,
    pub stressed_correlation: Option<f64>, pub liquidity_multiplier: f64, pub historical: bool }
pub struct ScenarioLimit { pub scenario: String, pub max_loss: Decimal }
pub struct ReverseStress { pub loss_to_halt: Decimal, pub move_by_factor: BTreeMap<String, f64>,
    pub distance_sigma: f64, pub unsized_factors: Vec<String> } // new
```
- The reserve only removes capital. No scenario result raises a budget (I8).
- A generated world replays from the log. A limit naming a world nobody computed refuses.

**State and bounds.** One report held, history on the log; causal walks stop at 4 mechanisms.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A position has no beta, or no rates or credit beta exists | Names both as unmodelled; the off-book worlds still charge the position | RK4 |
| The stage did not run | New risk stops until a report exists for the current book | RK8 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| A failed world withholds | A paper book losing more than 20% in one world has `(f - 0.20) x equity` less to deploy; removing the reserve fails the test | Now |
| A scenario limit fires | A trade that takes a named world past `max_loss` is refused under that name | Now |
| Reverse stress is right | Applying `m*` through `StressTester` gives a loss within 1% of `L` on a linear book | Now |
| Unmodelled is not safe | A book with no beta reports every position unmodelled and a non-zero model-failure loss | Now |
| Days were covered | Each quarter's worst real day was no worse than the worst tested world | 4 quarters |

**Build steps.**
- [x] Library, composed, adversarial, causal and generated worlds each cycle, with the reserve
- [ ] Authorise the joint generated world from a root; no root does, so it is reported only
- [ ] Factor betas for rates, credit and volatility, and stress at current marks, not at cost
- [ ] Enforce `ScenarioLimit` in the RK0 gate
- [ ] `ReverseStress` for market, liquidity and gap moves; then the quarterly coverage check

### RK4 · Model and data risk

| | |
|---|---|
| Lane | L2 applies the contraction at each construction. L3 measures drift and calibration and runs the challenger. L0 only honours model and data health requirements it was shipped |
| Takes | `ModelPack` from VS5; resolved claims from CO6; `ModelDisagreement` from CO1; drift from GR3; quality and poisoning findings from PE5; belief age from GR1 |
| Gives | A size multiplier in (0, 1] to DE2 and DE5; eligibility refusals to VS6; demotions to VS4; health requirements in the `RiskEnvelope` DE5 issues; withdrawn theses to CO3; findings to RK7 |
| Waits on | Nothing. A contraction acts first and is judged after |
| Sources | v12.0 §14; v13.0 §35, §37; v14.0 §66 |
| In the tree | partial. `ModelRegistry` and `ModelCard` in `backend/crates/libs/qip-ai/src/registry.rs`; `ConfidenceSignals` in `backend/crates/services/qip-survival/src/confidence.rs`; poisoning by `evidence_poisoning` in `backend/crates/runtime/qip-kernel/src/evidence_intake.rs`. `ModelRiskRegister` in `backend/crates/libs/qip-compliance/src/model_risk.rs` has no production caller, and no cell reads `HealthRequirement` (`backend/crates/libs/qip-contracts/src/risk_envelope.rs`). No inventory spans every model; calibration is pooled |
| Register | R12-MODEL, R12-RISK |

**Why it exists.** A model fails quietly. Its output still arrives, on time and in range, after
the world it learned has gone. Sizing that trusts yesterday's score bets most on the model that
has just stopped working.

**How it works.**
1. Every model that can move a size has one inventory row: reference, owner layer, purpose,
   class, artifact digest, last score and sample count, review date, known limits. No row, no
   decision.
2. A card decides only if it is in production, not retired, passed an evaluation still inside
   its validity window, has drift under its threshold, and is used in a regime and input range
   it was measured in.
3. Drift is the population stability index of each input; the worst feature is the model's.
4. Calibration is the Brier score over resolved claims: a multiplier of 1 to 0.20, 0.75 to
   0.25, 0.50 to 0.30 and 0.25 beyond. Dissent in the panel, drift over its own error floor, a
   never-graded regime and a weak component have their own tables. Each trigger takes its
   weakest reading, and the triggers multiply.
5. Overfitting is charged at admission by a deflated Sharpe over the lifetime count of trials
   (KN3). Decay is rechecked live; a refused model demotes the strategy it drives.
6. A challenger runs beside the champion on the same inputs in shadow. It takes over only when
   its score difference has a predicted range above zero after the trial count is charged.
7. Data is a model input with its own health: age and completeness. A poisoned source is
   quarantined, claims resting on it are withdrawn, and queued theses go with them.

**Contract.**
```rust
// exists: qip_survival::confidence
pub fn calibration_multiplier(brier: f64) -> Result<Decimal>; // no table entry above one
// exists: qip_contracts::risk_envelope
pub enum HealthSubject { Model, Data }
pub struct ModelRiskRow { pub reference: String, pub owner_layer: String, pub purpose: String,
    pub brier: Option<f64>, pub resolved: u64, pub review_due: Timestamp } // new
```
- Factors in (0, 1] multiply to (0, 1]; recovery only removes a contraction (I8).
- A malformed score is an error, never a multiplier of 1.
- A model's output never sets a size or limit by itself (I3).
- Under 200 resolved claims a model is advisory and stays in shadow.

**State and bounds.** At most 4,096 cards, never evicted; 256 readings per confidence signal.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Evaluation expired or missing | The card is refused and its strategy demoted. A model with no resolved claim stays in shadow | VS4, GR5 |
| A poisoned or stale feed | Quarantines, withdraws theses; the health requirement stops the cell using it | PE5 |
| All models degrade together | Factors compound and size falls toward the floors; new risk follows the envelope | RK5, RK8 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Contraction only | Every table entry is at most 1; setting one to 1.25 fails `every_schedule_is_contraction_only` | Now |
| Refused means unused | A drifted or expired card is refused and its strategy demoted | Now |
| A planted fault is caught | A model with inverted outputs is contracted on the replay where it was planted | 200 resolved claims |
| Calibration predicts loss | Decisions taken under a contraction scored worse at full size than the rest, at 95% confidence | 500 decisions |

**Build steps.**
- [x] Model registry with eligibility, drift recording and demotion through the factory review
- [x] Confidence contractions applied to released capital; poisoning quarantine
- [ ] One inventory over every model; the kernel files and admits through `ModelRiskRegister`
- [ ] Calibration per model and regime, not one pooled score
- [ ] The planted-fault drill, run under RK7

### RK5 · Regime

| | |
|---|---|
| Lane | L3 fits the hidden-state model and runs the change-point test. L2 labels each subject every cycle and narrows caps. L0 only multiplies by the number it was shipped |
| Takes | Returns, spreads and depth from PE8 and PE10; drawdown from RK1; belief width from CO3 (`BeliefState`); drift readings from GR3 |
| Gives | A label with confidence (`RegimeState`) and a cap multiplier in (0, 1] to DE2, DE3 and the `RiskEnvelope` RK0 enforces; crossings to GR4 and KN3; a regime-flip world to RK3 |
| Waits on | Nothing. A tighter protection may act first and be judged after (I14) |
| Sources | v10.1 §6, §23; v12.0 §14; v14.0 §51, §66 |
| In the tree | partial. Rule classifier wired into sizing: `backend/crates/runtime/qip-kernel/src/regime_allocation.rs` (`narrow`), `backend/crates/services/qip-optimization-engine/src/regime.rs` (`stance`, `unattributed_multiplier`). `GaussianHmm` in `backend/crates/libs/qip-numerics/src/hmm.rs` and `StructuralBreakDetector` in `backend/crates/services/qip-opportunity-engine/src/detector.rs` feed discovery, not limits. No classifier keeps state, and no cell reads `RegimeState` |
| Register | R12-RISK, R12-MODEL |

**Why it exists.** A limit set in a calm market is too loose in a broken one: correlations go to
one, depth goes to nothing, and positions that looked separate lose together. This layer makes
bounds smaller and never larger: a classifier is evidence enough to take risk off, not to add it.

**How it works.**
1. Rules run every cycle, in order: a book drawdown of 10% or more is `crisis`; a spread at 3
   times its own median is `illiquid`; otherwise the share of consecutive returns with the same
   sign picks `trending` or `mean_reverting`; under three returns is `quiet`, "could not tell".
2. A hidden-state model: two-state Gaussian hidden Markov, fitted by Baum-Welch on the last 250
   returns and filtered forward. It alarms when P(high-variance state) reaches 0.75.
3. A change-point test: two-sided CUSUM on standardised returns `z`, winsorised at 2, with
   `S+ = max(0, S+ + z - 0.5)`, the mirror for `S-`, and an alarm at 8.
4. An alarm from 2 or 3 marks belief as wide, as `quiet` does. Each weight bound is multiplied by
   0.75 where the strategy family fights the regime, by 0.5 for all but regime-agnostic arbitrage
   when belief is wide (`crisis`, `illiquid`, `quiet`), and by 1 otherwise.
5. Tightening applies in the same cycle. Release waits until the calmer label has held for 5
   cycles. Cells get the label in `RegimeState`; past its time to live it reads as wide.
6. A false alarm is costed. Each alarm writes its predicted range of forgone edge first, and CO6
   scores what full size would have earned. A threshold is right where `p x L = (1 - p) x C`
   (`L` loss avoided, `C` edge forgone, as change in ln(W)). It moves only through KN3.

**Contract.**
```rust
pub enum MarketRegime { Trending, MeanReverting, Crisis, Illiquid, Quiet } // exists: qip_contracts::regime
// exists: qip_optimization_engine::regime; no arm of Stance::multiplier is above one
pub fn unattributed_multiplier(regime: AllocationRegime) -> f64;
pub struct RegimeAlarm { subject: String, to: MarketRegime, forgone_edge: (Decimal, Decimal) } // new
```
- Every number this layer emits is in (0, 1], so no product of them widens a bound (I8).
- One classifier answers for all. Its label maps by exhaustive `match`: a new arm fails a build.
- A first sighting is not a crossing, so a restart is not a market-wide regime change.

**State and bounds.** One mark per subject, at most 1,024, evicting the least recently changed. A
crossing stays readable for 48 hours. The fit sees 250 returns and is not kept between scans.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Too little history, or a label past its time to live | Reads as wide belief: everything but regime-agnostic arbitrage is halved | DE2 |
| The fit does not converge, or a state lasts under 5 periods | That detector abstains; the rules still answer | RK7 |
| A false alarm | Size returns after the dwell; the forgone edge is charged to the detector's scored record | GR2 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Nothing widens | Every regime and family gives a multiplier of at most 1; changing one arm to 1.25 fails `no_regime_and_no_family_can_widen_a_weight_bound` | Now |
| A planted change is caught | A synthetic series whose volatility doubles at a known point alarms within 15 observations; one outlier of any size does not trip the change-point test | Now |
| Limits were tighter on bad days | On the worst 5% of days by loss at full size, the multiplier at the open was below 1 more often than on other days, at 95% confidence | 500 trading days |
| False alarms are priced | Forgone edge lands inside the predicted range for 90% of alarms | 30 alarms |

**Build steps.**
- [x] `MarketRegime`, the rule classifier and a narrowing table no arm of which can widen
- [x] `RegimeTransitions` (crossings, first-sighting rule); `GaussianHmm` and CUSUM, in discovery
- [ ] A classifier that keeps state and confidence, records `regime.changed`, fills `RegimeState`
- [ ] Model and test alarms feed the label as wide belief; the cell multiplies by the shipped number
- [ ] The release dwell, and `RegimeAlarm` scored by CO6

### RK6 · Outside risk

| | |
|---|---|
| Lane | L2: scores the watch list and applies caps every cycle. The reflex that stops one failed venue runs in the cell (L0). Legal pages and terms are re-read on a calendar in L3 |
| Takes | Venue health from EX7; refusals and the withdrawn-venue set from DE1; statements and breaks from EX8; account and credential state from MN7; legal pages from MN9; vendor and source status from VS6 and PE2; incidents from PL7 |
| Gives | Caps by counterparty, custodian and venue to RK0; gross stranded at a withdrawn venue to RK1; a counterparty-failure world to RK3; the watch list to PL11 |
| Waits on | Nothing. It watches simulated venues today. A real venue arrives with Door 3 and a real account with Door 1, and each is in the register before it is used |
| Sources | v10.1 §25, §49; v12.0 §14, §28; GCP v3.0 §22; v14.0 §48, §49, §50, §55, §66, §70 |
| In the tree | partial. Venue failure is built and tested: `backend/crates/edge/qip-edge/src/degradation.rs` (`declared_actions`), `backend/crates/runtime/qip-kernel/src/venue_review.rs` (`assess`), `backend/crates/libs/qip-risk/src/operational.rs` (`with_operational_failure`). A counterparty graph is in `backend/crates/runtime/qip-kernel/src/federation_stage.rs` (`contagion_paths`), declared only in tests. A watch list, a watch on banks, stablecoins and vendor terms, and a shipped cap per counterparty are missing |
| Register | R12-RISK, R12-RES, R12-WORLD |

**Why it exists.** Some losses move no price. A venue freezes withdrawals, a bank closes an
account, a rule changes, a model vendor changes its terms, a credential leaks. The loss arrives
through who holds a position, not through what it is, so no factor shock shows it.

**How it works.**
1. Every outside party is one node in a register, with a role and edges of four kinds: execution,
   custody, settlement, bridge. No order and no money goes to a party outside it.
2. Rules score each node every cycle: refusal share, reject rate, feed silence, statement age
   (stale after 2 periods, lost after 4), days to credential expiry, an overdue legal page,
   changed terms, a stablecoin outside its band. Raised nodes are the watch list, with reasons.
3. A model may read the news about a party. Its reading can raise a score and never lower one.
4. Pressure travels along edges, 3 hops at most and halved at each: `1 - product(1 - p)`.
5. Caps hold whatever the score says: one for each counterparty, bank and stablecoin, written
   when it is accepted; no custodian above 60% of equity; at most 25% stranded at a venue
   withdrawn for failing. A score over its threshold halves that party's cap. Nothing raises one.
6. A failed party stops that party alone (table below). A claim against it is the owner's.

**Contract.**
```rust
// exists: qip_kernel::federation_stage; roles for bank, issuer, processor and vendor are new
pub enum CounterpartyRole { Broker, Exchange, Custodian, Bridge, SettlementAgent }
// exists: qip_risk::operational; files gross stranded at a failed venue on its own axis
pub fn with_operational_failure(state: RiskState, impaired: &BTreeSet<String>) -> RiskState;
pub struct WatchEntry { party: String, score: f64, why: BTreeSet<&'static str>, cap: f64 } // new
```
- A score lowers a cap and never raises one (I8). A cap is a share of equity the owner accepted.
- One producer files each exposure axis. A second writer makes the figure unevaluated (RK7).

**State and bounds.** At most 32 declared counterparties with four edges each. One watch entry
per party. Reasons are constants, so the reasons a party can be watched for stay bounded.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A venue's feed goes silent past its bound, or it rejects orders | No new order goes there; orders resting there are withdrawn; a position held blind is offset once at a venue still heard; a rejecting venue is quarantined for a cool-down. Other venues keep trading | EX7 |
| One venue holds 3 in 4 of at least 10 refusals | DE1 withdraws it. Gross stranded there may reach 25% of equity before new risk elsewhere is refused. It returns only by a signed reinstatement (two signatures in the tree) | DE7 |
| A custodian, bank or processor freezes, its statement is late, or a stablecoin leaves its band | Size narrows (0.75 stale, 0.5 lost) and uses settled capital only; holdings follow the written exit rule; when books and account disagree that account stops, the door closes itself, and the owner reopens it | MN5 |
| A model vendor fails or changes its terms | The gateway switches to another admitted vendor or to own models; the vendor's admission lapses until its terms are read again | VS6 |
| A rule changes for an activity | The activity pauses until its legal page is rewritten: no page, no activity | MN9 |
| A credential leaks, or an account or adapter is attacked | Revoke and rotate the credential, quarantine the adapter, stop its pending actions, keep the record. It never moves to a second identity | PL7 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| A failed venue halts that venue only | With one of two venues stalled, the stalled one gets no order and the other keeps trading; removing the staleness check fails the tests in `venue_failure.rs` | Now |
| Every cap can fire | A fixture breaches the custodian, stranded-gross and counterparty caps in turn; with its producer unplugged, each figure reads unevaluated and the order is refused | Now |
| Every first move is drilled | A planted fault triggers each row above: a stalled venue, a frozen account, changed terms, a leaked credential (rotated within 1 hour, used by no action) | Now, then weekly |
| The watch list leads | Parties that later failed or froze had a raised score beforehand more often than parties that did not | 20 failures or freezes |

**Build steps.**
- [x] Cell reflexes for a silent or rejecting venue; venue withdrawal; stranded gross as an axis
- [x] Custodian and stranded-gross caps in the default limit set; a counterparty graph
- [ ] `WatchEntry`, the rule scores, and a cap for each counterparty in the shipped limit set
- [ ] Roles and first moves for bank, stablecoin, vendor terms and legal change, each drilled

### RK7 · Watching the risk stack

| | |
|---|---|
| Lane | L2: counts every fire, files every figure it could not compute and withholds sign-off, each cycle. L3: the dormancy review, the second calculation and planted breaches. L5: planted faults in the risk code at each release |
| Takes | Limit checks and `RiskState` from RK0 to RK3; the schedules of RK4 to RK6; halt records from RK8; order records from MN1; scored refusals from CO6; breaches from PL8; `AttentionEvent`s from PE11 |
| Gives | No sign-off, so no order for EX4, in a cycle where a control did not run; findings (dormant, defended, too tight) to KN3; series and alert text to PL8; a stop to RK8 when a planted breach passes |
| Waits on | Nothing to refuse or to record. Its alerts reach no one until something collects the series (PL8) |
| Sources | v10.1 §33; v12.0 §14; v14.0 §55, §66 |
| In the tree | partial. Built and tested: `backend/crates/libs/qip-risk/src/limits.rs` (`with_unevaluated`), `backend/crates/runtime/qip-kernel/src/rule_review.rs` (`RuleDormant`, `RuleDefence`), the route table in `backend/crates/tests/qip-acceptance/tests/order_route_risk_gate.rs`, and two alert policies in `infrastructure/terraform/modules/observability/main.tf` that exist only once something collects the series. Planted breaches, a running second calculation and a sweep of sent orders are missing |
| Register | R12-RISK, R12-OBS |

**Why it exists.** A control that cannot fire reads as protection and is not. The tree shipped
four: an expected-shortfall limit reading a figure nothing filled, a daily-loss halt with no
writer, a counterparty limit over an empty map, and a gate the running node never called.

**How it works.**
1. Silence has to mean "looked and found nothing". A figure its producer cannot compute is filed
   as unevaluated: every order is refused, sign-off is withheld, and a gauge reads 1, then 0.
2. Every limit has an activity row from assembly. One that has not fired for 100 cycles across
   100 accepted orders is recorded dormant, and is then given a planted breach.
3. Planted breaches run weekly in the twin, one for each limit and each halt source. The named
   control has to refuse it. One that passes stops new risk in that control's scope (RK8).
4. A second, simpler calculation checks the first: a full recount of exposure from the position
   record, and a tail figure by one other method. A disagreement makes the figure unevaluated.
5. Every route by which an order reaches a venue is a row in one table. Each row is driven with
   a breaching order, and each order record names the checks that ran on it (`checks_run`, I2).
6. Some alerts fire because a control worked. A refusal alert says a book could not be read, so
   it is not traded: nothing trades badly, nothing trades at all. Read as a fault, it sends its
   reader after a bad fill that does not exist, and the quickest way to quiet it is to weaken
   the control. The fix is the missing input; the gauge then returns to 0 by itself.

**Contract.**
```rust
// exists: qip_risk::limits::RiskState. The number stays absent; only its absence is recorded
pub fn with_unevaluated(self, figure: impl Into<String>, refusal: impl Into<String>) -> Self;
pub struct RuleDormant { rule: String, idle_cycles: u64, .. } // exists: qip_kernel::rule_review
pub struct PlantedBreach { control: &'static str, refused_by: Option<String> } // new
```
- No finding here changes the running limit set. A proposal to loosen a limit goes to KN3.
- A planted breach lives in the twin. It never becomes an order and never reaches the books.

**State and bounds.** One activity row for each limit in the running set, which is fixed at boot.
One gauge for each figure name, a constant. One year of weekly planted-breach results a control.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A figure cannot be computed | Every order is refused and the cycle's sign-off is withheld. The refusal alert fires after 15 minutes and clears by itself once the missing record is repaired. If it stays lit the book is flat and nobody chose that, so it is escalated | PL8 |
| A planted breach is not refused, the two calculations disagree, or an order record names no check | The control is recorded as unable to fire and new risk stops in its scope until a fix passes the judge | RK8 |
| A limit is dormant | A record and a planted breach. Whether it can still bind is a question for a test, not for its silence | KN3 |
| The risk stack does not report in a cycle | No proposal is signed. Cells keep their last envelope, which tightens as it ages | RK8 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Every limit can fire | Each limit kind has a passing and a refusing fixture (`every_limit_kind_has_both_fixtures`), each shipped limit fires through the kernel's own state, and unplugging the producer of its figure fails the test | Now |
| No order skips the gate | Each route in the table refuses a breaching order before the venue hears of it, a venue call outside the table fails the build, and the daily sweep finds 0 orders that name no check | Now |
| Planted faults are caught | At least 95% of planted faults in the risk code (a deleted limit arm, an unplugged producer, a flipped comparison) fail a test, and every weekly planted breach is refused by the named control | Now for the code; 12 weekly runs |
| A refusal alert reads as one | Its first sentence says a control worked, and the gauge reads 0 on the cycle after the record is repaired (`the_unevaluated_liquidity_floor_is_recorded_on_a_gauge_and_falls_back`) | Now |

**Build steps.**
- [x] Unevaluated figures refuse orders and withhold sign-off; the gauge and two alert policies
- [x] Dormancy and defence records; a firing fixture for every limit kind; the driven route table
- [ ] Planted breaches in the twin, one for each limit and halt source, as `PlantedBreach`
- [ ] The second calculation at run time; the daily sweep of order records for `checks_run`
- [ ] A fault-planting job over the risk crates in the release gate, scored against 95%

### RK8 · Halts, the kill switch and degradation

| | |
|---|---|
| Lane | L0: each cell holds its own switch, polls its own flag and narrows its own size, and waits for nobody. L1: a broken multi-leg trade is unwound, then halts its cell. L2: the monitor's loss halts and the centre's signed halt. The lean start is one process with one switch and one table; cells are the scaled shape |
| Takes | Equity, peak and daily loss from RK1 and MN1; breaches from RK0; breaks from EX8; a failed control from RK7; the owner's stop from KN6; the freshness of each capability in the table below |
| Gives | A halt by scope (everything, one venue, one strategy) to EX1 and EX4; a size multiplier in [0, 1] to DE2 and into `RiskEnvelope`; trips and clearances to MN1; the halt gauge and freshness series to PL8; a return to shadow to VS4 |
| Waits on | Nothing to stop or to narrow. A restart waits on the owner (KN6). Real orders wait on Door 3; until then every halt acts on simulated orders |
| Sources | v10.1 §6, §33, §49; v12.0 §28; GCP v3.0 §22; v14.0 §48, §55, §57, §59, §63, §66, §71 |
| In the tree | partial. Built and tested: `KillSwitch` in `backend/crates/services/qip-risk-engine/src/autonomy.rs`, `DegradationState` in `backend/crates/libs/qip-contracts/src/degradation.rs`, `DegradationEnvelope` in `backend/crates/edge/qip-edge/src/degradation.rs`, and seven halt sources in `backend/crates/edge/qip-edge/src/telemetry.rs`. `MonitorPolicy` halts at 20% drawdown and 5% daily loss, and any verified operator may clear. The 3% day stop, half size at 10%, the return to shadow and an owner-only restart are missing |
| Register | R12-RISK, R12-RES, R12-OBS |

**Why it exists.** A system that can only run or stop is stopped by its smallest fault, or runs
through its largest. So there are two instruments: a halt, which anything may trip and only the
owner clears, and a table that makes the system smaller, not blind, as its inputs age.

**How it works.**
1. Stopping is always allowed and restarting is not (I18). Any layer, any test and the owner's
   stop button may trip a halt. No model, setting or message clears one.
2. Loss halts are arithmetic on the bankroll. Down 3% in one day: trading halts. Down 10% from
   the peak: every size is halved. Down 20% from the peak: trading halts and every strategy
   returns to shadow, to climb the ladder again (VS4). A loss halt does not close Door 3.
3. A cell reports seven halt sources on one gauge: its kill switch, the centre's signed halt, a
   flag the node polls itself (the second wire for the owner's stop), an exhausted record spool,
   a venue credential near expiry, a ledger over 1,000 records behind, and a build the centre no
   longer accepts. A break between its fills and the venue's report trips the kill switch.
4. Halted means no new exposure. Resting orders are withdrawn. Fills are still confirmed, written
   exit rules still run, and treasury, bills and tax carry on.
5. Short of a halt, a lost capability narrows size. Each one is fresh, stale or unavailable, the
   multipliers in the table below compound, and one nobody observed reads as unavailable.

**Contract.**
```rust
// exists: qip_risk_engine::autonomy::KillSwitch. The first reason is kept; each clear is recorded
pub fn trip_global(&mut self, at: Timestamp, tripped_by: impl Into<String>, reason: impl Into<String>);
pub fn clear_global(&mut self, operator: &OperatorIdentity, at: Timestamp) -> Result<()>;
// exists: qip_contracts::degradation::DegradationState. Its `halts()` is always false
pub fn sizing_multiplier(&self) -> Decimal;
pub enum LossHalt { DayStop, HalfSize, FullStop } // new: 3% a day; 10% and 20% below the peak
```
- A trip needs no authority. Only the owner clears the kill switch, signed in at most 15 minutes
  before, and the clearance is recorded beside the trip (KN6).
- A signed halt lifts only on a newer signed payload. The spool and ledger-lag halts lift when
  their cause clears. No wire releases another's halt, and an unreadable flag reads as engaged.
- PL10 brings a lost machine, region or store back. This layer says what may be risked meanwhile.

**State and bounds.** One switch for each process: a global trip and a set of scoped trips. One
row for each of 13 capabilities, fixed at assembly; a cell with an input that has no row does not
start. The books hold every trip and clearance; memory keeps the last 256.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| The causal graph is older than 90 days, or the belief state older than 1 day | Size x 0.75, or x 0.50. Both together: x 0.375 | CO3 |
| The self-model, a custody statement or the clock is stale, then unavailable | Size x 0.75, then x 0.50. A doubtful clock also pauses orders that depend on timing across venues | GR1 |
| The ledger is stale, then unavailable | Size x 0.50, then x 0: no new exposure, while cancels and exits go on under the local journal | MN1 |
| Every feed is silent, or every venue is quarantined | Size x 0. One silent venue is refused at that venue only, and the rest trade at full size | EX7 |
| Ingestion is lost, or episodic memory | Event-driven and prediction-market strategies pause, or recognition strategies. Price-only strategies pause for nothing | PE3 |
| The centre cannot be reached | Size x 1, on purpose. The cell decides alone inside its envelope; the rows above narrow it as its policy ages, and each strategy stops at its envelope's expiry. Silence releases no halt | PL3 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| The weekly drill | The stop is tripped and cleared once a week, and the record shows the trip, who cleared it and the age of the sign-in | Now, then weekly |
| Loss halts fire at their numbers | A simulated book trades at a 2.9% daily loss and halts at 3.0%; at 10% below the peak it sizes at half; at 20% it halts and every strategy reads shadow. Changing any number fails the test | Now |
| Nothing widens, and unknown is closed | Every multiplier is at most 1 and a row with stale below unavailable is refused at assembly; an unreadable flag, an unread ledger lag and an unobserved capability each read as the restrictive state | Now |
| A cell decides alone | With the centre cut off for 1 hour a cell keeps trading inside its envelope at narrowed size, and stops each strategy at its envelope's expiry | Now |

**Build steps.**
- [x] `KillSwitch` with recorded trips and clearances; the monitor's drawdown and daily-loss halts
- [x] The degradation table as constants; assembly refuses a missing row; seven sources charted
- [ ] `LossHalt` at 3%, 10% and 20%, with half size and the return to shadow; capped lists
- [ ] Owner-only clearance through KN6, and the weekly trip-and-clear drill on the record
