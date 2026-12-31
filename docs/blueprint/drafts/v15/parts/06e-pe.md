### PE9 · Tick lake and deterministic replay

| | |
|---|---|
| Lane | L0 only emits events to a drain off the decision thread. L2 flushes and seals. L3 replays, backtests and reviews. The order path never reads the lake |
| Takes | `MarketEvent` and each venue's `Entitlement` from PE8 and PE2; the platform's own outcome records from MN1; pass markers and control positions from EX1 |
| Gives | Sealed segments and a `Manifest` per input set; a `ReplayManifest` per replayed pass, to CO9 and KN3; recorded history to PE10, GR5, KN3 and CO6; rebuilt sessions for incident review to RK8 |
| Waits on | A PE2 retention right for each venue: no right, nothing kept. Venue history at the cell also waits on PE8's real feeds; until then the cell seals the simulated venue only |
| Sources | v10.1 §22, §44; v12.0 §4, §8; GCP v3.0 §9; v14.0 §51 |
| In the tree | built and tested. `backend/crates/libs/qip-storage` (`Lake`, `TickLakeWriter`, `RetentionRight`, `pin_market_history`), `backend/crates/libs/qip-contracts/src/replay.rs` (`ReplayManifest`), `backend/crates/apps/qip-edge-node/src/lake_replay.rs` (`replay_history`) |
| Register | R12-TICK, R12-DATA |

**Why it exists.** Without the record, nobody can say why a decision was taken, test a change
against what really happened, or retrain on it. The lake here once could seal market segments
and nothing did, so every tick seen was gone when the process moved on.

**How it works.**
1. Right first. Each entitlement says whether the canonical record and the raw bytes may be
   kept. One nobody evaluated is refused; a raw payload not kept leaves its hash.
2. Capture. Each event keeps venue, receive and normalised time, clock uncertainty, sequence
   and clock corrections. A tick is knowable when received, not when stamped.
3. Partition by class, venue, day, instrument and entitlement. The class is a closed enum
   (market, internal), so a world document cannot be written.
4. Seal in order of receive time, sequence and canonical text. The id comes from the content
   and the write is put-if-absent. A sealed segment is never edited.
5. Pin. A job names its input as a `Manifest` of keys and SHA-256 values under its own grant.
   A bad checksum or an unparsed line refuses a replay.
6. Replay a fresh cell and simulated venue, one pass per capture instant, on a manual clock.
   Same binary, seed and inputs give the same bytes: `BTreeMap` wherever order reaches
   output, no wall clock, sums in a fixed order. Journal and chain tail are compared.
7. Three uses. A backtest (GR5) reads only what was knowable at each step. The judge (KN3)
   runs old and new binary over one manifest. An incident (RK8) finds the first pass to differ.
8. Tiers. Hot 30 days, cold to 90, then deleted. Inputs of an open incident, or of a training
   run in the last 12 months, are first copied under a capped pinned prefix. A licence that
   ends sooner wins, and the manifests it breaks are marked unreplayable.

**Contract.**
```rust
// exists: qip_storage::tick_capture, qip_storage::lake, qip_contracts::replay
pub struct RetentionRight { pub canonical: bool, pub raw: bool }
impl TickLakeWriter { pub fn capture(&mut self, e: CapturedMarketEvent)
    -> Result<Vec<SegmentRecord>>; }
pub struct Manifest { pub name: String, pub segments: Vec<SegmentRecord> }
pub struct ReplayScope { pub universe: BTreeSet<String>, pub from_ns: i64, pub to_ns: i64 }
pub struct RetentionPin { manifest: String, reason: PinReason, until: Timestamp } // new
```
- The lake writer has no delete. Removal belongs to the retention policy alone.
- The cell cannot link the crate that holds the lake, so no order waits on history.
- A replay over another universe or window is another experiment, and its hash says so.

**State and bounds.** The writer seals at 512 events a partition or 4,096 in all. A history
query states its bounds (the node's replay: 10,000 segments, 2,000,000 ticks).

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| The store cannot be written | `capture` returns the error and holds nothing past its bound; the hole is counted | RK8, PL8 |
| Lake empty or partly unreadable, a byte changed, or replay differs | Fails the whole read, naming the segment or the first differing entry; nothing from it is evidence | KN3, RK8 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Replay equals the session | Reports, journal and chain tail match the session that sealed the lake; dropping one tick or changing the seed fails it | Now |
| Order path stays clear | Adding a lake read to a cell module, or the storage crate to the cell, fails `lane0_tick_lake` | Now |
| Recorded days replay | 30 consecutive recorded days replay with 0 differing journal entries | 30 days of capture |

**Build steps.**
- [x] Sealed, checksummed lake, retention rights, pinned history, bounded writer
- [x] Lake and spool replay, `ReplayManifest`, the guard that keeps Lane 0 off the lake
- [ ] `RetentionPin` and a retention job that honours pins and licence ends
- [ ] Reconcile `infrastructure/terraform/modules/data`: market segments are deleted at 90
      days in a bucket that also locks retention for 7 years
- [ ] The judge's two-binary run over one pinned manifest, reporting every difference

### PE10 · Features and learned representations

| | |
|---|---|
| Lane | L0 computes the changed features in the cell each pass. L2 keeps the two-time feature store at the centre. L3 fits representations and builds training rows |
| Takes | `MarketMessage` from PE8; recorded history from PE9; point-in-time world records from PE4; the clock's doubt per venue; the list of features a compiled strategy plan needs |
| Gives | `FeatureVector` to EX2 and DE1; `FeatureDigest` and `MarketStatePack` to CO3 and RK5; training rows and embeddings to GR5, CO4 and VS5 |
| Waits on | Nothing to compute. A representation enters a decision only after KN3 passes it |
| Sources | v10.1 §44; v12.0 §4, §8; v14.0 §51, §65 |
| In the tree | partial. `backend/crates/edge/qip-feature-dag` (`FeatureEngine`, `standard_suite`) runs in the cell; `backend/crates/services/qip-world-model/src/features.rs` (`FeatureStore`, `value_as_of`) serves the centre; `backend/crates/services/qip-training/src/representation.rs` (`MicroEmbedding`) has no caller. No feature carries a version |
| Register | R12-TICK, R12-REFLEX |

**Why it exists.** A model is fitted on one computation and then fed another. Nothing crashes;
the fills are simply worse than the backtest. A feature read before it could be known does the
same from the other end. One definition, run live and offline, closes both.

**How it works.**
1. A node is keyed by name, subject and parameters: twenty readers of one key cost one
   computation. A cycle is refused at registration.
2. A message dirties only the nodes reading that instrument and aspect, then their dependents,
   which run in topological order with no allocation per node.
3. Missing is not zero. Short history, a feed quiet past 30 s or a book reset for a gap makes
   the value and all computed from it `Undefined`.
4. Each central value holds `valid_at` and `available_at`, and a read names both. A value
   evicted by retention answers "truncated", never with an older one.
5. Parity. Training rows come from the same `FeatureEngine` driven over PE9 history. There is
   no second implementation. Today the microstructure fit computes its own spread and others.
6. A definition's version is part of its key. A changed formula, window or input raises it,
   and a cell that cannot supply a model's exact versions refuses the model.
7. An embedding standardises replayed examples and keeps the leading principal directions by
   fixed power iteration. It records cut-off, manifest and input versions; rows before the
   cut-off never score it. A larger encoder must beat it out of sample, after costs.

**Contract.**
```rust
// exists: qip_feature_dag::engine, qip_contracts::feature, qip_world_model::features
impl FeatureEngine { pub fn ingest(&mut self, m: &MarketMessage) -> Result<()>;
    pub fn evaluate(&mut self, as_of: Timestamp) -> Result<FeatureVector>; }
pub struct FeatureValue { pub value: f64, pub valid_at: Timestamp,
    pub available_at: Timestamp, /* and flags */ }
pub struct FeatureVersion { key: FeatureKey, version: u32 } // new
pub struct RepresentationCard { inputs: Vec<FeatureVersion>, manifest: String,
    training_cutoff: Timestamp } // new
```
- Incremental evaluation equals recomputing from scratch, bit for bit, on one binary.

**State and bounds.** The cell keeps 512 samples a series on a 100 ms grid, for the
instruments its plan names; the centre at most 4,096 series of 512 values. A plan over its
node cap does not compile. One embedding and one candidate per venue class.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A sequence gap or crossed book | Quarantines every feature of that instrument until the book is rebuilt | RK5, RK4 |
| Online and offline values differ | The feature and every model using that version go to shadow | KN3, RK4 |
| A new series would pass the store's cap | Refuses the new series; nothing held is silently replaced | GR3, PL8 |
| Inputs drift outside the fitted range | The model's weight is cut and it is marked for review | GR3, GR2 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Incremental equals full | Random streams give equal values; skipping one dependent's dirty mark fails | Now |
| Parity | Offline rows equal the live digests of the same session, 0 differences; a changed window in one path fails | One recorded session |
| No leakage | Moving a value's `available_at` after the read makes the read refuse it | Now |
| The embedding earns its place | Out-of-sample log loss beats raw features, 95% interval above 0 | 10,000 labelled rows |

**Build steps.**
- [x] The feature graph, quarantine, the two-time store and a deterministic linear embedding
- [ ] Build microstructure rows by driving `FeatureEngine` over lake history; test parity
- [ ] A version in `FeatureKey`, carried into `FeatureDigest` and every model pack
- [ ] `RepresentationCard`, and a scorer that refuses rows before the cut-off
- [ ] A node cap checked when a plan is compiled

### PE11 · Attention and active acquisition

| | |
|---|---|
| Lane | L2 routes signals each cycle and window. L3 ranks and launches acquisitions. Nothing here runs in L0 or waits on the order path |
| Takes | `AmbientSignal` from CO10; gaps and contradictions from PE7, CO3 and GR1; `WorldModelState` expiry from CO1; prices of acquisition from PL12; reputations from GR2 |
| Gives | An `AttentionEvent` for every routing decision, to CO8, CO12 and RK7; `InfoRequest` and scout jobs to PE1 and PE3; `CurriculumItem` input to GR4; realised gain to GR2 and CO6 |
| Waits on | Nothing to watch and ask. A paid source waits on Door 4; any sign-up or contact outside waits on Door 1. Until then the request is a draft with its price |
| Sources | v12.0 §9, §23; v14.0 §51, §65 |
| In the tree | partial. `backend/crates/libs/qip-contracts/src/ambient.rs` (`AttentionRouter`, `InfoRequest`, `rank_acquisitions`), used by `backend/crates/apps/qip-deepbrain/src/research.rs` (`launch_ranked`) and `acquisition_dispatch.rs` (`dispatch`). Value is in basis points, not dollars |
| Register | R12-AMBIENT |

**Why it exists.** Without a budget, one noisy detector spends all research capacity. Without
direction, the system learns only where it already trades, a biased and slow sample.

**How it works.**
1. A detector emits an `AmbientSignal` with severity, value, evidence and expiry. Severity
   under 1,000 basis points wakes nothing. Repeats cluster; a noisy producer is quarantined.
2. The router spends 256 activations an hour. Up to 256 more wait, ordered by severity times
   economic value; the rest are `Shed`. Each class wakes one pathway, advice only.
3. An uncertain decision raises an `InfoRequest` of one kind: new source, other provider,
   market probe, simulation, specialist, filing or re-measurement.
4. Value is `v = p x L` (`p` the chance the answer changes the decision, `L` the loss then
   avoided, in dollars); `c` is full cost. `v <= c` is refused; the rest launch by `v / c`
   until the budget is spent. The tree's starting proxy is significance x uncertainty
   reduction x urgency x (1 - cost).
5. Each purchase records the uncertainty that fell. A line that yields nothing is halted.
6. New-source requests go to PE1, lasting gaps to GR4, yield per dollar to PE1's scoring. A
   source that never changes a decision is polled less.
7. A tenth of the budget goes to a seeded random draw over thinly covered subjects, so the
   ranking's blind spots show.
8. Attention asks and PE2 decides, unchanged by rank or urgency. A refused source stays
   refused however valuable the question.

**Contract.**
```rust
// exists: qip_contracts::ambient
pub enum AuthorityBoundary { AdvisoryOnly }
pub struct AcquisitionCriteria { pub economic_significance_bp: u32,
    pub uncertainty_reduction_bp: u32, pub urgency_bp: u32, pub acquisition_cost_bp: u32 }
pub fn rank_acquisitions(requests: &[InfoRequest]) -> Vec<&InfoRequest>;
pub struct InformationValue { p_changes: f64, loss_avoided: Decimal,
    cost: Decimal } // new
```
- No activation carries order or spending authority: the type has one variant.
- Time is an argument: a replay routes alike. No request field can alter a licence decision.

**State and bounds.** 256 held signals, 1,024 cluster keys, 256 producers, 64 requests kept for
the cycle line. One sweep may spend 20,000 basis points of decision value on acquisitions.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A signal storm | Queues by value, sheds the rest; an expired signal wakes and costs nothing | RK7 |
| No handler for a request's kind | Marked unhandled with the reason; never passed off as a search | GR4 |
| The clock steps back | Refuses the call, so a spent budget cannot refill | PL8 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Budget holds | 10,000 signals in one window give at most 256 activations and no signal without a record | Now |
| No path to authority | Adding an order-path crate that names an ambient type fails `ambient_attention` | Now |
| Rank predicts value | Top-fifth requests realise more gain per dollar than bottom-fifth, 95% interval above 0 | 500 completed requests |
| Cost per useful signal | Falls quarter over quarter | 4 quarters |

**Build steps.**
- [x] Router with budget, clustering and quarantine; ranked launch; dispatch by kind
- [x] Realised gain recorded, and a halt for work that stops yielding
- [ ] `InformationValue` in dollars beside the basis-point rank, both logged
- [ ] The exploration share, and yield per source returned to PE1
- [ ] Handlers for alternative provider and filing fetch, each behind a PE2 decision
