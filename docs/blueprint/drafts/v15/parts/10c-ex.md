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

