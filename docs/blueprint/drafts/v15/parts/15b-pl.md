### PL4 · Canonical data model and contracts

| | |
|---|---|
| Lane | All. L0 reads only what was shipped to the cell; L1 exchanges claims between cells; L2 to L5 produce the records the faster lanes act inside |
| Takes | Record definitions from every plane; schema changes judged by KN3 |
| Gives | One typed, versioned record per fact that crosses a plane, to every layer; schema identities to PL3; storage rows to PL5 |
| Waits on | Nothing. A record that describes a real order or payment may exist in shadow before its door opens |
| Sources | v10.1 §43; v12.0 §27; GCP v3.0 §7 |
| In the tree | partial. All 31 names below exist as types, most in `backend/crates/libs/qip-contracts/src` (`Contract`, `Validated`, `Stamped`). Several have a second type of the same name elsewhere, and not every record states both times |
| Register | R12-CONTRACT, R12-EVENT |

**Why it exists.** Two crates that each describe one fact will disagree, and nothing notices until
money or a replay depends on it. The register found the narrower failure here: constructors that
refused bad input while the derived deserialiser accepted it, so what was read was never checked.

**How it works.** The table is the catalogue. "Yes" means `git grep` found a type of that name;
`contracts/` is short for `backend/crates/libs/qip-contracts/src/`.

| Contract | Producer | Consumer | Lane | In the tree |
|---|---|---|---|---|
| `EvidencePacket` | PE7 | CO1, CO3, CO8, BZ4 | L3 | yes, `contracts/evidence_packet.rs` |
| `BeliefState` | CO3 | CO4, CO8, DE2, DE3, RK5, VS8, EX1 | L2 to L0 | yes, `contracts/policy.rs` |
| `ModelPack` | VS5 | EX1, EX2, VS6, KN3 | L3 to L0 | yes, `contracts/policy.rs`; two more outside |
| `StrategyPack` | VS5 | EX1, EX2, VS6, KN3 | L3 to L0 | yes, `contracts/strategy_pack.rs`; no user outside its crate |
| `CapitalGrant` | DE5 | EX1, EX6, EX10, RK0 | L2 to L0 | yes, `contracts/capital.rs`; a second in `qip-money-engine` |
| `RiskEnvelope` | DE5, from RK0, RK3, RK4, RK5, RK8 | EX1, PE8, RK0 | L2 to L0 | yes, `contracts/risk_envelope.rs`; no cell reads it |
| `OpportunityToken` | EX6 | EX6 in peer cells | L1 | yes, `contracts/opportunity_token.rs` |
| `FusedOpportunity` | VS8 | DE2 | L2 | no, new in VS8 |
| `LedgerEvent` | every layer that books or decides: EX4, RK0, MN6, MN7, BZ5, KN1, KN3, KN4, KN6, KN7 | KN2, MN1, CO6 | L2 | yes, `contracts/ledger.rs`; an enum in `qip-financial` |
| `Episode` | CO2 | CO3, CO4, CO8, GR5 | L3 | yes, `contracts/episode.rs`; two more outside |
| `MarketEvent` | PE8 | PE9, and from its record CO1, CO9, CO12 | L0 | yes, `contracts/market_event.rs`; a second in discovery |
| `MarketStatePack` | PE10 | CO3, RK5 | L2 | yes, `contracts/market_state.rs` |
| `ReplayManifest` | PE9 | CO9, KN3 | L3 | yes, `contracts/replay.rs` |
| `MicrostructureDelta` | GR6 | CO9 | L2 | yes, `contracts/microstructure_delta.rs` |
| `WorldModelState` | CO1 | CO3, CO7, CO9, CO10, CO12, PE11 | L3 | yes, `contracts/world_model.rs` |
| `ModelDisagreement` | CO1 | CO7, CO10, RK4 | L3 | yes, `contracts/world_model.rs` |
| `SymbolicDerivation` | CO8 | CO3 | L3 | yes, `contracts/symbolic.rs`; a second in the kernel |
| `AmbientSignal` | CO10 | PE11, GR4 | L2 | yes, `contracts/ambient.rs` |
| `AttentionEvent` | PE11 | CO8, CO12, RK7 | L2 | yes, `contracts/ambient.rs` |
| `GoalSpec` | CO11 | CO12 | L3 | yes, `contracts/expansion.rs` |
| `InterventionPlan` | CO11 | CO12 | L3 | yes, `contracts/expansion.rs`; a second in `qip-agency` |
| `ActionIntent` | CO11 | KN7 | L2 | yes, `contracts/action_intent.rs` and `action.rs` |
| `EffectAttribution` | CO11 | CO1, CO5, GR2, GR10 | L3 | yes, `contracts/expansion.rs` |
| `GapSignal` | GR4 | GR6, PE1, PE6 | L3 | yes, `contracts/expansion.rs` |
| `CurriculumItem` | GR4 | GR5, GR6 | L5 | yes, `contracts/expansion.rs` |
| `BrainSpec` | GR6 | GR8, KN3 | L5 | yes, `contracts/expansion.rs` |
| `ToolSpec` | GR6 | GR8, KN3 | L3 | yes, `backend/crates/libs/qip-agents/src/tools.rs` only |
| `KnowledgeDelta` | PE7, GR6 | CO1, CO2, CO3, CO8 | L3 | yes, `contracts/knowledge_delta.rs`; two more outside |
| `FabricEnvelope` | PL3 | every subscriber | L1 to L3 | yes, `qip-events/src/event_fabric/envelope.rs` |
| `StreamPolicy` | PL3 | PL3 | L2 | yes, `qip-events/src/event_fabric/policy.rs` |
| `ControlPackAnnouncement` | VS5, KN1 | EX1, through PL3 | L2 to L0 | yes, `contracts/control_pack.rs` |
| `MirrorCheckpoint` | PL3 | PL10 | L2 | yes, `contracts/mirror_checkpoint.rs`; a second in `qip-streaming` |

Every contract follows six rules. (1) It states `schema_version`; an unknown version or field is
refused, and an older one is read only where the contract names it. (2) Absence is an enum arm,
not a missing field. (3) It states two times, when the fact was true and when it was knowable,
and a read as of T returns only what was known by T. (4) It carries an idempotency key, so a
redelivery changes nothing. (5) Any collection that reaches output is ordered. (6) Money is
`Decimal`; shares and probabilities are integer basis points, so replay cannot drift.

**Contract.**
```rust
// exists: qip_contracts::validated
pub trait Contract { const NAME: &'static str; const SCHEMA_VERSION: u32;
    fn schema_version(&self) -> u32; fn check(&self) -> Result<()>; }
pub struct Validated<T>(T); // only through new(), deserialisation included
// exists: qip_contracts::time
pub struct Stamped<T>; // was_known_by(as_of) is known_at <= as_of
```
- Checks refuse and never adjust (I8 depends on it: a clamped limit is a widened or hidden one).
- One stated exception: `Stamped::new` moves a known time earlier than its valid time forward,
  and records that it did.
- One owner crate per name. Another crate's local type takes another name or converts into it.

**State and bounds.** Records are values and hold nothing. Every list in a record has a maximum
length checked in `check`; the store that keeps the record sets its life (PL5).

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A producer is one schema ahead | Refused by name and version; the producer migrates explicitly | PL8, KN3 |
| Two types share a name and drift | A dependency test fails the build | KN3 |
| A record lacks its knowable time | Not admitted to any point-in-time read | PE4 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Decode refuses what construction refuses | For all 31, a missing, unknown or foreign-version field fails; removing one check fails its test (`section27_contracts.rs` starts this) | Now |
| One name, one type | A source scan finds one definition of each name; adding a second fails | Now |
| Replay is stable | 1,000,000 recorded events decoded and re-encoded match byte for byte | 1,000,000 events |

**Build steps.**
- [x] `Contract`, `Validated`, `Stamped` and contract tests in `qip-contracts`
- [ ] The one-name scan, then rename or convert each duplicate, one name per session
- [ ] Both times and the idempotency key asserted for every name, by one table-driven test
- [ ] A cell reads `RiskEnvelope`; a producer and consumer for `StrategyPack`

### PL5 · Storage and retention

| | |
|---|---|
| Lane | L0 holds process memory and a bounded local spool; L1 the fabric log; L2 the books and the event log; L3 to L5 history, artifacts and research tables |
| Takes | Contract records from PL4 and streams from PL3; venue retention rights from PE2; own records from EX4, DE5, MN1 |
| Gives | Replayable history to PE9 and KN3; point-in-time reads to PE4; artifacts to EX1 and VS5; recovery points to PL10 |
| Waits on | Income for every managed database beyond the lean start (PL1, PL12) |
| Sources | v10.1 §22, §43, §44; GCP v3.0 §9 |
| In the tree | partial. `backend/crates/libs/qip-events/src/log.rs` (`EventLog`, `verify_chain`), `backend/crates/libs/qip-events/src/retention.rs` (`RetentionClass`), `backend/crates/libs/qip-storage/src/classes.rs` (`StorageClass`, `DECLARED`), `provider.rs` (`StorageTarget`). Cloud stores are declared in `infrastructure/terraform/modules/data`; dev turns off AlloyDB, Bigtable, Memorystore and Spanner |
| Register | R12-DATA, R12-GCP |

**Why it exists.** What only this system knows (its orders, refusals, receipt times) cannot be
fetched again, and what the world knows can. Without that line, cost grows with market volume and
the records that matter are evicted beside raw ticks.

**How it works.**
1. The event log is the record. Each entry is hash-chained to the one before. Every table,
   cache and index is derived from it and can be rebuilt. Nothing edits sealed history.
2. Every topic declares one of nine retention classes, by exhaustive `match`, so a topic with no
   class does not compile (ADR 0089).

   `transient` is never kept and `derived_state` stays in memory at a fixed size.
   `irreplaceable` (own orders, fills, intents, verdicts, transfers) is permanent.
   `compact_derived` is kept as a series; `episodic` and `semantic` indefinitely;
   `event_anchored` 90 days rolling; `fallback_series` for a fixed term; `referenced` as a
   manifest only.
3. Under pressure the log spends replaceable records first. A permanent record is never evicted:
   when nothing else remains, the append is refused and the writer must stop.
4. Each store class is declared once with its namespace, write rule, one owner binary and bucket.
   An undeclared namespace is refused. The fabric archive and tick lake are write-once.
5. A document body is never stored. PE3 keeps a manifest, a hash and the derived claim. Venue
   market data is kept only where the dataset's right allows, else only its hash.
6. Stores arrive with size. Lean start: process memory, the file-backed log and one file store.
   Scaled: a transactional ledger store, an analytics warehouse, object storage with a locked
   retention period, and a cache that is never authoritative.
7. Two libraries may open sockets: `qip-transport`, the in-tree protocol stack (ADR 0100), and
   `qip-storage/src/redis.rs`, a two-function cache codec. Every other library performs no I/O.

**Contract.**
```rust
// exists: qip_events::retention
pub enum RetentionClass { /* the nine classes above, and no tenth without a new arm */ }
// exists: qip_storage::classes
pub struct StorageClass { pub name: &'static str, pub namespace: &'static str,
    pub kind: StoreKind, pub discipline: WriteDiscipline, pub owner: &'static str,
    pub bucket: Option<&'static str>, pub holds: Holds }
```
- One claim about what a record is: eviction reads the class and nothing else.
- Losing a cache costs latency, never money or history.

**State and bounds.** The log holds 1,000,000 records by default with a 90-day window rolled
daily. Rings are bounded in seconds, caches by a time to live, telemetry by bytes.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Storage is not writable at start | The process does not report healthy (PL2) | PL8 |
| The log is full of permanent records | Refuses the append; no order proceeds unrecorded | RK8 |
| The chain does not verify | Names the first bad position; nothing is rewritten; restore from the archive | KN6, PL10 |
| The ledger store is unreachable | Outcomes queue in the bounded spool and replay idempotently; transfers stop | RK8, MN1 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Tamper is found | Changing one byte of any record makes verification name it | Now |
| Permanent survives pressure | At a capacity of 10, flooding with replaceable records evicts none of the permanent ones; swapping the order fails | Now |
| Books rebuild from the log | Deleting every derived store and replaying gives the same balances to the cent | 10,000 ledger events |
| Growth follows activity | Kept bytes per day track own orders, not feed volume, within a factor of 2 | 90 days of feed |

**Build steps.**
- [x] Chained `EventLog`, class-based eviction tests, declared store classes, write-once lake
- [x] Sockets confined to the two named libraries (`only_the_named_libraries_open_sockets`)
- [ ] The rebuild-from-log drill as a test over the ledger and positions
- [ ] A restore from the archive, timed, before any managed store is switched on

### PL6 · Network, regions and failure domains

| | |
|---|---|
| Lane | L0 inside one node with no remote dependency; L1 between cells; L2 and slower from the centre |
| Takes | Venue locations and endpoints from EX7; zone and egress rules from PL7; regional shares from DE5 |
| Gives | Regional cells and their outlook to EX1 and EX6; the only outbound path to PE3, EX7 and the centre's adapters |
| Waits on | Income, for every region after the first (PL1); Door 3 before a cell's node reaches a real venue |
| Sources | v10.1 §36; v12.0 §28; GCP v3.0 §3, §5, §22 |
| In the tree | partial. Declared, not enabled: `infrastructure/terraform/modules/network`, `trust-zones`, `egress-proxy`, `execution-node`; `infrastructure/egress/envoy.yaml`; `backend/crates/edge/qip-edge/src/region.rs` (`RegionOutlook`, `MAX_DARK_REGIONS`). Dev declares one node and sets `execution_nodes_enabled = false`; test, stage and prod declare none |
| Register | R12-GCP, R12-ARCH, R12-FABRIC |

**Why it exists.** A central decision needs the venue's book, which is a long round trip away, and
a system whose regions fail together has one region with extra cost. Distance, blast radius and
the exit path are fixed here so that no layer above chooses them by accident.

**How it works.**
1. The lean start is one region. Everything runs there and a region loss means stop, then
   recover from the log and the archive (PL10). No second region is paid for in advance.
2. The target is seven regional cells that each decide alone (ADR 0008). A region is chosen by
   measured round trip to its venues, legal residency and machine supply, not fixed in advance.
3. A cell acts inside its envelope with no call to the centre. Cut off, it keeps local work,
   narrows as its inputs age, and never widens. A region's capital share is shared across its
   cells, never multiplied by them (ADR 0039).
4. A cell cannot measure a peer, so it is told which regions are dark. Mirrors involving one
   suspend. An unreadable reading darkens every region but its own.
5. Networks deny by default. Each trust zone has its own subnet and an explicit list of paths
   in and out, so what reads the world has no route to what pays (I15).
6. Plaintext leaves a process only to a proxy beside it, which holds the closed host list and
   speaks TLS onward: a sidecar for the API and deep brain, a service unit on the node, none for
   the fast brain. No deployed process has an outbound HTTPS path yet.
7. Identity to the cloud is workload identity federation only. No downloaded account keys.
   Secrets arrive as files.

**Contract.**
```rust
// exists: qip_edge::region
pub const MAX_DARK_REGIONS: usize = 64;
pub enum RegionOutlook { AllLit, Dark(BTreeSet<String>), Unreadable(String) }
// exists: qip_edge::cell::Cell
pub fn apply_region_outlook(&mut self, outlook: RegionOutlook, now: Timestamp);
```
- No reading, and no network fault, ever lets a cell send an order it would not otherwise send.
- Widening the egress list takes two reviewed edits: the bootstrap and the test's own copy.
- A secondary region that equals the primary is refused at plan time.

**State and bounds.** One outlook per cell of at most 64 regions. A local spool with a fixed size;
past its limit the cell narrows rather than dropping records.

**When it fails.** What fails together, and what must not:

| Failure | What the layer does | Who learns |
|---|---|---|
| One venue session drops | That venue leaves the cycle list; others in the region continue | RK6, EX7 |
| One node or zone is lost | That region goes dark; it reconciles with every venue before resuming | RK8, EX8 |
| A whole cloud region fails | Others continue; global exposure is recomputed without it | RK1, DE5 |
| The centre is unreachable | Every cell runs on its last shipment while the staleness clock narrows it | PL8 |
| A link between regions fails | Local work continues; cycles needing the peer stop; mirrors lag and catch up | EX6 |
| The egress proxy stops | Outbound calls time out and refuse; the books and the cell's limits are unaffected | PL8 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| A cell outlives the centre | `arch_004_regional_cell_autonomy` places within its envelope with the centre dead | Now |
| Darkness only narrows | For every reading, the orders allowed are a subset of those with no reading | Now |
| Egress is closed | The `egress` suite fails when one host is added to the bootstrap alone | Now |
| A region loss is contained | Killing one deployed region changes no other region's refusals or latency | A drill with 2 regions |
| Region choice was right | Measured p99 venue round trip is inside the predicted range | 30 days per region |

**Build steps.**
- [x] Network, zone, proxy and node modules; the region outlook and its cell entry point
- [x] Acceptance suites for egress and for a cell without a centre
- [ ] One plan of the dev node read and recorded, with the switch left to the owner
- [ ] A test that no zone path joins a reader zone to a money zone
- [ ] A two-region partition drill in the simulator, then on nodes when income pays
