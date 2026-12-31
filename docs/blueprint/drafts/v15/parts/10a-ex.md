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
| EX1 | The regional cell | Runs one pass of decide-and-act beside the venue, alone, inside a signed envelope, and records why it was quiet as exactly as why it traded | L0 | built and tested |
| EX2 | Strategy execution at scale | Evaluates many compiled strategies in one pass under a fixed budget and turns each signal into an intent or a recorded refusal | L0; compiled in L3 | partial |
| EX3 | Intent netting | Collapses all intents into one order per instrument and venue, crosses opposite intents inside the cell, and splits every fill back to its strategies exactly | L0 | built and tested |
| EX4 | Order lifecycle and quoting | Takes an order from sent to settled, withdraws it at its time to live, and keeps messages inside a budget the cell runs out of on purpose | L0 | built and tested |
| EX5 | Market making and market creation | Quotes two sides it is willing to trade, leaning against inventory; creates a market only where the legal person is licensed to | L0, L2, L3 | partial |
| EX6 | Reflex mesh and multi-leg arbitrage | Finds cycles on a graph of executable edges and coordinates their legs across cells with reservations, a time limit and an unwind rule | L0, L1 | partial |
| EX7 | Venue adapters and onboarding | Gives every venue one capability contract and one ladder: simulator, sandbox, then a real session behind Door 3 | L0, L3 | partial |
| EX8 | Reconciliation, dispersion and settlement | Checks the cell's record against the venue's own, bounds how far apart legs may fill, and tracks when proceeds become usable | L0, L1, L2 | partial |
| EX9 | Position lifecycle and divestment | Carries a position from open to closed and unwinds a retired strategy's lot in a set order | L2 | partial |
| EX10 | Event and prediction markets | Trades contracts that resolve to yes or no, with the resolution source and the venue's terms read first | L2, L3 | partial |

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

