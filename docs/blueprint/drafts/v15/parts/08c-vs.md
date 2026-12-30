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
| Gives | One `FusedOpportunity` for each idea, with its costed estimate, to DE1, DE2 and DE6. For two legs or more, EX6 mints the `OpportunityToken` that carries it between cells. One ranked question to CO7 and CO8 |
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
