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
