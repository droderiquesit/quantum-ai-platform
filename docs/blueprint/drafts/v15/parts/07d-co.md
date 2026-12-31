### CO9 · Simulation, twins and adversaries

| | |
|---|---|
| Lane | L3 for worlds, stress and reactive replay. L2 for scoring fills and refitting the fill model in the LEARN stage. Nothing in L0 waits on a simulation |
| Takes | Recorded `MarketEvent`s and replay ranges from PE9; `WorldModelState` and drivers from CO1; causal edges from CO5; venue rules from EX7; the platform's own fills from EX4 and EX8; a `MicrostructureDelta` from GR6; candidates from VS4 |
| Gives | Labelled simulated fills and outcomes to VS4 and CO6; branches (`WorldBranch`) to CO3 and RK3; a per-venue fill error and fill correction to DE7; adversary postures to EX4 and RK6 |
| Waits on | Nothing to simulate. An error against real venue fills waits on Door 3; until then fills come from the simulated venue and the error says so |
| Sources | v10.1 §15; v12.0 §9; GCP v3.0 §11; v13.0 §37; v14.0 §52, §62, §65 |
| In the tree | built and tested. `backend/crates/services/qip-simulation-engine` (`MarketSimulator`, `CounterpartyAgent`, `ReplaySession`); `backend/crates/services/qip-twin` (`Simulated`, `FutureTree`, `FillCalibration`); `backend/crates/runtime/qip-kernel/src/adversary_review.rs` (`assess`) |
| Register | R12-WORLD, R12-TICK, R12-RISK |

**Why it exists.** Recorded history cannot answer back, so a plain replay overstates the
strategies that trade most. A simulator never compared with fills is confident, costly error.

**How it works.**
1. Replay rebuilds books from recorded ticks. An order pays latency, fees and impact, fills
   only what was offered and queues behind resting size. A gapped span credits no fill.
2. Reactive runs add seeded counterparties: passive, informed, momentum, competitor and maker,
   each confined to a declared information horizon. Spoofer and layerer behaviours exist only so
   that detectors can be tested against them (Lock 1). The platform never trades that way.
3. A candidate runs twice on one tape and seed, with and without the panel. The difference is
   its crowding cost, and an edge that inverts in company is recorded as such.
4. Worlds: drivers cross shock sizes, propagation strengths and both signs, at most 512
   branches. Observation reweights branches by likelihood, prunes below a floor, and splits a new
   branch when reality lands outside all of them. Only kinds with a data feed reach market readers.
5. Stress adds named scenarios, a sequence signed against the book within the library's
   largest moves, bootstrap Monte Carlo, and supply-link propagation.
6. Fill error in basis points is the twin's price against the venue's, signed so that negative
   means the twin filled better. It is charted per venue and never withdraws a venue (RK0, DE1).
7. The cost model is refitted from charged cost, `error = bias + slope * impact_unit`, by
   exponentially weighted least squares. A correction past the cost ceiling is refused.
8. Adversary review takes a window of 256 fill scores. From 10 fills a venue gets a posture; a
   recent half materially worse than the early half (5 bp) reads as adapting. It only reports.

**Contract.**
```rust
// exists: qip_twin::value. No accessor returns the value, so it cannot join realised money
pub struct Simulated<T> { value: T }
// exists: qip_twin::futures. The only variant, on purpose
pub enum Provenance { Synthetic }   // qip_simulation_engine::FlowCalibration is one-armed too
// exists: qip_twin::calibration::FillCalibration
pub fn observe_cost(&mut self, venue: &str, base: &CostModel, error_bps: f64,
                    impact_unit: Option<f64>) -> Result<Observed>;
```
- A simulated figure stays labelled through arithmetic, storage and display (MN2).
- One seed, one tape and one configuration give the same fills, byte for byte.
- A simulation may refuse or narrow and never raises a limit (I8). Too few fills is
  unmeasured, never benign.

**State and bounds.** 512 branches a tree, 256 fill scores, one calibration a venue.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| The twin is wildly wrong about fills (a tested case: twelve fills off by about 1,000 bp) | Records and charts the error and refits within the ceiling. No venue is withdrawn on it | RK4, GR3 |
| A simulated result is offered as a track record | The type does not convert; VS4 labels the rung it came from | KN3 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Simulated money cannot be added to real money | The `compile_fail` example in `qip-twin` still fails to compile | Now |
| The twin cannot move a venue | `a_twin_that_is_wildly_wrong_about_fills_never_withdraws_a_venue` passes | Now |
| No fill from a broken book | `no_fill_is_credited_against_a_book_inside_an_unreliable_span` passes | Now |
| The fitted model beats the fixed one | Mean absolute fill error on later fills is lower than the fixed cost model's | 200 fills at a venue, after Door 3 |
| Branch probabilities mean something | Outcomes fall inside the tree's 90% range 87% to 93% of the time | 200 scored horizons |

**Build steps.**
- [x] Tick replay, reactive agents, crowding comparison, future tree, business twin, stress
- [x] Fill error series, online cost refit, adversary posture by venue
- [ ] Publish each venue's error with sample count and fill source; hold-out test of the fit
- [ ] After Door 3: recalibrate counterparty flow on real fills and add the second variant

### CO10 · Ambient model mesh

| | |
|---|---|
| Lane | L3: the models run on a schedule or an event, never on a request. L2 reads their routed findings. Nothing on the order path names them |
| Takes | Price and record windows from PE4 and PE10; open forecasts from CO4; assumptions behind live strategies from VS4; `WorldModelState` from CO1 |
| Gives | `AmbientSignal` to PE11, whose router decides what it wakes, and to GR4; research tasks to CO12; goal candidates to CO11 |
| Waits on | Nothing. Every output is advisory. Acting on one goes through the same gates as any other output |
| Sources | v12.0 §9; v13.0 §37; v14.0 §52, §57, §65 |
| In the tree | built and tested. `backend/crates/libs/qip-contracts/src/ambient.rs` (`AmbientSignal`, `AttentionRouter`); `backend/crates/apps/qip-deepbrain/src/ambient_models.rs` (`MODELS`, `run`), with three models and the router wired into one binary |
| Register | R12-AMBIENT |

**Why it exists.** A system that looks only when asked misses what nobody asked. One that looks
all the time lets a noisy detector wake every specialist and spend the hour on one thing.

**How it works.**
1. Each model keeps one expectation about one subject and compares it with what arrived. Today:
   an AR(1) forecast that flags a miss of 4 residual deviations; a 256-path, 10-step bootstrap
   that flags a 15% drawdown on 25% of paths; and a breadth scan for many small moves one way.
2. A detection is a typed signal: class (surprise, opportunity, risk, assumption, capital),
   severity, novelty and urgency in basis points, deviation, baseline, evidence ids and expiry.
   A missing field is refused. A number above the scale is refused, not clamped.
3. PE11's router drops what is under 1,000 bp, clusters live repeats and picks one pathway.
4. It spends at most 256 activations an hour. The excess is held, up to 256, and admitted by
   `severity * economic value`. Past that it is shed, on the record.
5. A producer with 100 signals of which under 1% were neither repeats nor shed is quarantined
   until released. A model whose reputation from GR2 falls below the floor is quarantined too.
6. (new) Each activation is later scored: did the woken work change a forecast, a size or a
   refusal? Value per unit of compute is `useful activations / compute cost`. A model with none
   over a quarter is pruned and keeps its record. A replacement enters as a temporary entrant.
7. A model reaches capital only through promotion: evidence, a passed evaluation, a named
   approver and held deterministic controls.

**Contract.**
```rust
// exists: qip_contracts::ambient. Fields are private; new() refuses an incomplete detection
pub fn new(id, class, subject, severity_bp, trigger, detected_at, detection) -> Result<Self>;
pub fn route(&mut self, signal: &AmbientSignal, now: Timestamp) -> Result<Vec<AttentionEvent>>;
pub enum AuthorityBoundary { AdvisoryOnly }          // the only variant
pub struct Advisory<T> { /* leaves only through promote() */ }
// new
pub struct ProducerYield { pub activations: u64, pub useful: u64, pub cost: Decimal }
```
- Every signal names what ran it, `Schedule` or `Event`, so none waited to be asked.
- Every routing decision is recorded, including deferred, shed, clustered and expired.
- An expired signal wakes nothing, and a clock stepping back cannot refill a budget.
- No order-path crate names an ambient type.

**State and bounds.** 256 held signals, 1,024 cluster keys, 256 producers.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A storm of material signals | Holds the budget; defers, then sheds, each on the record | PL8 |
| One detector repeats itself | Clusters the repeats, then quarantines the producer | GR2 |
| The mesh stops | No finding is composed and the coverage gauge reads 0. Trading packages are unaffected | GR1 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| The budget holds in a storm | `a_storm_never_exceeds_the_attention_budget_and_every_excess_signal_is_deferred_or_shed` passes | Now |
| Repeats cost nothing | `a_repeat_of_a_live_signal_is_clustered_and_spends_no_budget` passes | Now |
| No short cut to capital | `no_order_path_crate_names_an_ambient_type_and_an_advisory_cannot_be_unwrapped_but_by_promote` passes | Now |
| Signals are worth their compute | Routed subjects show a larger later move or a changed decision more often than subjects drawn at random | 500 activations |
| Pruning helps | Value per unit of compute rises after a prune, against the frozen copy | 2 quarters |

**Build steps.**
- [x] Typed signal, budgeted router, quarantine, promotion gate, three journaled models
- [ ] Outcome link: record what each activation changed, keyed by signal id
- [ ] Yield per producer with a random-wake control; prune on it (GR2)
- [ ] Sentinels for strategy assumptions, liquidity loss and crowding

### CO11 · Causal agency and intervention planning

| | |
|---|---|
| Lane | L3 to specify, generate, simulate and gate. L5-scale horizons to measure effects. Nothing here is on the order path, and a trade is DE's and EX's work |
| Takes | Goal candidates from CO10 and CO12; causal edges and identifiability from CO5; simulations from CO9; registered tools and identities from KN7; conduct rules from MN9 |
| Gives | `GoalSpec` and `InterventionPlan` to CO12; an `ActionIntent`, as a draft, to KN7; `EffectAttribution` to CO5, CO1 and GR2; refusals to RK6 |
| Waits on | Door 1 for every act outside the system, which stays a draft until then. KN5 for any level above shadow. MN5 and MN6 alone move money |
| Sources | v12.0 §24; GCP v3.0 §12; v14.0 §52, §62 |
| In the tree | built and tested. `backend/crates/services/qip-agency` (`engine::run_governed`, `ActionGuard`, `DraftingAdapter`); `backend/crates/libs/qip-contracts/src/expansion.rs` (`GoalSpec`, `EffectAttribution`). It plans in shadow and drafts internally; no adapter acts outside |
| Register | R12-AGENCY |

**Why it exists.** A forecast does not say which variable may lawfully be moved, or whether
moving it caused what followed. Without this, every good outcome is credited to the action.

**How it works.**
1. A goal is a typed record: target state, entities, horizon, success metric, tolerated
   uncertainty, budget, risk envelope, jurisdictions, identity, forbidden side effects and
   methods, stop conditions and rollback. A missing field is refused. Wanting grants nothing.
2. The affordance graph records what can be observed, what is owned, which tool moves which
   variable, at what cost, delay, reversibility and authority.
3. Candidates always include exactly one do-nothing baseline. Each is compared on nine axes:
   effect, confidence, cost, capital, time, reversibility, legality, conduct risk and downside.
4. Identification decides. The floor is `1 - tolerated uncertainty`. Below it the engine
   abstains, gathers evidence or proposes an experiment. An unmeasured lever is never admitted.
5. The guard stands before every call: conduct rules, tool registry, approvals, justification.
   A false claim, manipulation, fake consensus or rumour engineering makes a plan infeasible.
6. The pass runs observe, predict, specify, levers, generate, simulate, gate, act, observe
   effect, attribute, update, in that order. No stage follows a failed one.
7. Shadow calls no adapter; the ambient door only appends to an internal outbox.
8. Effects are measured by a held-out draw, a staged rollout or matched controls, at several
   horizons. A before-and-after reading is filed as not identified and updates nothing.

**Contract.**
```rust
// exists: qip_agency::engine
pub trait Adapter { fn call(&mut self, step: &Step) -> Result<(), Error>; }
pub enum Decision { Execute(InterventionPlan), GatherEvidence(Vec<String>),
    ProposeExperiment(Vec<String>), Abstain(Vec<String>) }
// exists: qip_agency::autonomy. The default is Shadow
pub enum Authority { Shadow, NarrowReversible, NarrowCompensable,
    BroadInternal, External, Capital }
```
- `External` is refused by ADR 0114 and `Capital` by ADR 0003, 0021 and 0108. Door 1 alone does
  not change that: opening outward action also needs a new ADR and an adapter.
- Authority widens one class at a time, on identified evidence and a named approver (I8).
- No goal widens a limit or its own authority (I8). Deception, fake identities, market
  manipulation and breaking a provider's terms are never candidates (Lock 1).

**State and bounds.** 1,024 voice records, 4,096 bytes a message; audits journaled.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A lever's effect is not identified | Returns no plan to execute; asks for evidence or an experiment | CO5 |
| Many drafts together look like several independent voices | The repetition and campaign checks withhold the pass | RK6, MN9 |
| A measured side effect drifts past the prediction | Narrows the class's authority at once | KN5 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| No plan without identification | `a_plan_whose_levers_are_weakly_identified_is_never_returned_for_execution` passes | Now |
| No call without the guard | `each_guard_check_alone_withholds_the_plan_before_any_adapter_call` passes | Now |
| Ambient reaches only the outbox | `the_door_can_reach_only_the_internal_outbox_and_a_hostile_subject_is_withheld` passes | Now |
| Predicted effects are honest | Measured effects fall in the predicted range 87% to 93% of the time | 100 held-out actions, after Door 1 |
| Acting beats not acting | The treated group's effect exceeds the held-out baseline after cost | Per action class, 200 units |

**Build steps.**
- [x] Goal, comparison, guard, stage order, attribution, shadow command, internal outbox
- [ ] A producer of declared plans, so warm work reaches `engine::run` without the ambient door
- [ ] Predicted-range record per shadow plan, scored when the outcome is observable
- [ ] After Door 1: an ADR, then one reversible outward adapter at draft-and-release, A2 first

### CO12 · The cognitive loop and planning

| | |
|---|---|
| Lane | L2 for the cycle. L3 for planning and for work that does not fit inside a cycle. L1 and L0 act inside what the cycle last handed down and never wait for it |
| Takes | `MarketEvent`s and fills from PE and EX; beliefs, forecasts and questions from CO1 to CO8; `AttentionEvent`s from PE11; limits from RK0; capital from DE5; goals from the owner's purpose (KN1), and plans from CO11 |
| Gives | A `CycleReport` in the journal; proposals to DE; `CapitalGrant` and `RiskEnvelope` to faster lanes through DE5 and PL3; a weekly written plan to PL11; scored outcomes to CO6 and GR |
| Waits on | Nothing to run on paper. RK8 decides what a halt stops |
| Sources | v10.1 §6; v12.0 §9; v14.0 §52, §65 |
| In the tree | partial. `backend/crates/runtime/qip-kernel/src` (`Stage`, `Platform::run_cycle`, `LANE_TWO_CADENCE`) runs all eight stages. No stage has a time budget, nothing is shed under load, and there is no planner over goals |
| Register | R12-ARCH, R12-RES, R12-FINOPS |

**Why it exists.** One loop fixes the order, so nothing is sized before it is understood and
every outcome is scored. Without budgets the slowest thought sets the pace.

**How it works.**
1. The stages are SENSE, UNDERSTAND, DISCOVER, REASON, SIMULATE, DECIDE, ACT, LEARN. A cycle
   dated before the last one is refused, not moved forward. Each stage records whether it ran,
   what it produced, how long it took and what went wrong. A failure does not stop LEARN.
2. (new) Each stage has a time and cost budget, set as a share of the cycle interval (300 s by
   default): sense 20 s, understand 40 s, discover 30 s, reason 90 s, simulate 60 s, decide
   20 s, act 5 s, learn 35 s. A stage checks its deadline between items, never mid-record.
3. (new) Under load it sheds in this order: extra breadth, optional scenarios, the panel,
   new discovery. A shed item is named in the report and queued with a bound.
4. (new) Never shed: absorbing market events, the pre-trade checks, the halt check, fill
   scoring and the journal. If a proposal needed a stage that was shed, there is no new
   proposal. Orders that only reduce risk still pass their checks.
5. Stale inputs narrow rather than halt: stale causal edges drop regime conditioning, stale
   beliefs fall back to a fixed conservative multiplier, stale marks are frozen and flagged.
6. The slow loop sets an envelope. A lane-2 refresh once a minute may narrow an instrument
   before DECIDE. Grants and limits carry expiries, and an expired one permits nothing new.
7. (new) Planning: predict, notice surprise, explain it two ways, choose the step with the
   highest value per cost that settles it, act, score, keep the lesson. Plans live in L3.

**Contract.**
```rust
// exists: qip_kernel::cycle
pub enum Stage { Sense, Understand, Discover, Reason, Simulate, Decide, Act, Learn }
pub struct StageOutcome { pub stage: Stage, pub ran: bool, pub produced: usize,
    pub elapsed: Duration, pub detail: String, pub problems: Vec<String> }
// new
pub struct StageBudget { pub wall: Duration, pub cost: Decimal, pub shed_rank: Option<u8> }
pub struct PlanStep { pub question: String, pub value: Decimal, pub cost: Decimal }
```
- `shed_rank = None` means never shed. No configuration can give a safety check a rank.
- A skipped stage says why. "Nothing happened" and "nothing was attempted" differ.
- No lane faster than L2 calls into the cycle. The envelope travels one way.
- The plan chooses work. It cannot choose the purpose or widen a lock (I8).

**State and bounds.** One journaled report a cycle. One compute ledger a cycle (12 model calls,
0.50 dollars), charged today after the stages ran: it reports an overrun, it prevents none.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| The caller's clock walks backwards | Runs no stage, counts eight skips and one problem | PL8 |
| The centre's cognition is lost | New cognition queues in a bounded backlog; installed packages continue | RK8 |
| The kill switch is tripped | No order leaves; the stages still report | KN6, RK8 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Every stage runs and says why | `a_cycle_with_no_data_still_runs_every_stage_and_says_why_each_was_quiet` passes | Now |
| A halt holds | `a_tripped_kill_switch_stops_the_assembled_platform` passes | Now |
| (new) Shedding is safe | With a stalled panel, no safety step is skipped and no new exposure is created | Now, once built |
| (new) Budgets fit | 99% of cycles finish inside the interval under a replayed busy day | 1,000 cycles |

**Build steps.**
- [x] Eight stages, per-stage outcome and timing, journal, backwards-clock refusal
- [x] One-minute tactical refresh and the bounded research backlog
- [ ] Check the compute ledger before each paid rung, so it refuses the spend
- [ ] `StageBudget` with deadlines and measurement only; then shed ranks, with the safety test
- [ ] Weekly plan record: goal, question, expected value, cost, result
