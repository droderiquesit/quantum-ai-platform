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
