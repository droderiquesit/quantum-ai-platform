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
