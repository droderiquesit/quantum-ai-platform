### PE2 · Lawful acquisition and licence decisions

| | |
|---|---|
| Lane | L3 reads terms and records the decision. L2 asks it again at every poll. A cell only holds the resulting entitlement; it never reads terms |
| Takes | A candidate or connected source from PE1; its terms, licence and robots file; the owner's registration record and jurisdiction; takedown and opt-out requests |
| Gives | An allow or a refusal with its reason (`LicensingDecision`), by use and by instant, to PE1, PE3, PE8 and PE9; a retention class for each source to PE4 and PL5; refusals to KN2 |
| Waits on | The owner, for any account or agreement, in the legal person's real name. Door 4 for a paid licence. Until then the source stays refused or a candidate |
| Sources | v10.1 §7; v12.0 §6; v13.0 §35; v14.0 §51, §62; GCP v3.0 §2, §9 |
| In the tree | partial. `backend/crates/services/qip-data-finder/src` (`Legality`, `admission::admit_from_registered`, `StandingAdmission::check`, `RobotsPolicy`, `personal_data::screen`), used by the composition roots. A probe asks for permission before it requests a page (`RobotsPermission`). A takedown, correction or opt-out named in an operator's file takes a source's claims back out (`backend/crates/runtime/qip-kernel/src/evidence_removal.rs`, `apply_source_removals`). `authorize_fetch` in `backend/crates/services/qip-ingest-fabric/src/legality.rs` and the crate `backend/crates/services/qip-web-trust` are linked by nothing. No bounded raw-content store exists |
| Register | R12-DATA, R13-DATA |

**Why it exists.** A source that may not be used poisons everything built on it. A research
licence quietly becomes a trading licence when a paper system is promoted, and a licence good
at start-up lapses during a long run, which a check made only at start never sees.

**How it works.**
1. The answer is permitted, forbidden or unknown. Two answers combine to the less permissive,
   and unknown refuses (I11): a failed robots fetch or a missing terms page is a refusal.
2. Terms are stored as a committed entry: licence, permitted uses, attribution, effective and
   expiry instants, terms hash, jurisdiction, re-check date. A model may draft it, never grant.
3. Each use is asked by name. A trading-path source needs derive and trade, even on paper, so a
   research-only licence never reaches the catalogue.
4. Robots rules follow longest match; crawl delay and the source's rate limit bound PE3. A
   CAPTCHA, anti-bot check, paywall or login is a refusal. No dark web, no sanctioned source.
5. A source needing an account is refused until the registry holds the owner's own
   registration. Personal data is screened out of field names, then redacted from payloads.
6. Every poll asks again at its own instant, and the gate's horizon only moves forward.
7. Facts, forecasts and outcomes are kept. Raw content that trained a model or supported a
   decision is kept only where the licence allows: at most 50 GiB at the lean start, 1 MiB an
   item, least used evicted first, never an input to a training run of the last 12 months. A
   run whose inputs do not fit does not start. Other raw content leaves a hash and a locator.
8. A takedown deletes the raw bytes and walks what was derived from them: rebuild what stands
   without the source, withdraw what does not. The sealed log keeps its record, and a replay
   skips it (ADR 0770, proposed).

**Contract.**
```rust
// exists: qip_data_finder::admission
pub fn admit(source_id: &str, manifest_class: LicensingClass, now: Timestamp)
    -> Result<LicensingDecision>;
pub const REQUIRED_USAGES: [Usage; 2] = [Usage::Derive, Usage::Trade];
impl StandingAdmission { pub fn check(&mut self, now: Timestamp) -> Result<LicensingDecision>; }
// new
pub struct RawRetention { pub source_id: String, pub max_item_bytes: u64,
    pub pinned_until: Option<Timestamp> }
```
- `Legality` has no conversion from "not checked" to permitted.
- A manifest class that disagrees with the catalogue entry refuses the source.
- Silence in the terms about keeping raw bytes means hash only.

**State and bounds.** One catalogue entry and at most one registration record for each source.
Decisions are journaled. A write past the raw store's cap is refused and counted.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Terms or robots cannot be read, or the stored policy is stale | Refuses the fetch and records the open question | PE1 |
| A licence lapses during a run | The next poll is refused; data already taken is flagged | PE4, PE7 |
| Terms change to forbid a use | Quarantines the source and starts the takedown walk | The owner, RK4 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Research-only never trades | It yields no catalogue entry; dropping `Usage::Trade` from the required uses fails the test | Now |
| A lapse is seen mid-run | A licence expiring between two polls refuses the second; caching the start answer fails it | Now |
| Decisions held up | An owner audit finds no source used outside its terms | 50 decisions |

**Build steps.**
- [x] Three-valued legality, admission catalogue, registration records, per-poll re-check
- [x] Robots parsing and the personal-data screen on observed field names
- [ ] Call `authorize_fetch` before every connector fetch, from one shared policy
- [x] A takedown, correction or opt-out from an operator's file, sealed in the log and replay-safe
- [ ] Reach what a removal misses: computed features, the news index, knowledge packs, raw bytes
- [ ] `RawRetention` and the capped store, pinned by training manifest

### PE3 · Fetch, parse and normalise

| | |
|---|---|
| Lane | L2 for polled sources. L3 for crawls, documents and bulk extracts. Venue book feeds are PE8, in L0 |
| Takes | A connector manifest; the decision from PE2; scouting requests from PE1; wake requests from PE11; the last checkpoint |
| Gives | `MarketEventEnvelope` and `SensedRecord` to PE4 and PE5; raw event bytes or their hash to PE9; a fetch digest to PE7; candidate claims to PE7; health and drift to PE1 and PL8 |
| Waits on | Door 1 and a PE2 decision for each new outside source. Until a source has both, its connector answers from recorded fixtures through `SourceEmulator` |
| Sources | v10.1 §7; v12.0 §6; v13.0 §35; GCP v3.0 §9 |
| In the tree | partial. `backend/crates/services/qip-market-ingestion/src/connector` (`ConnectorRuntime::poll`, `SourceConnector`, `SchemaGuard`, `EventFingerprint`, `DedupWindow`, `Quarantine`), linked by the composition roots. No document parser sandbox, language step or translation lineage was found |
| Register | R12-DATA, R13-DATA, R12-EVENT |

**Why it exists.** Every source repeats itself, changes shape without notice and sometimes
goes quiet with the socket open. One runtime holds those rules, so a new source is a manifest
and a small adapter, and no connector derives them again differently.

**How it works.**
1. The manifest states schema, rate limit, retries, publication delay, freshness limit and
   events per batch. A connector supplies only request, decode and map.
2. A token bucket on an injected clock admits or defers, and a source's retry-after wins. Only
   retryable failures are retried, a fixed number of times, with seeded jitter.
3. Timeouts: connect 3 s, read 8 s, write 5 s. Body at most 1 MiB, chunk at most 256 KiB.
4. The body is `Untrusted` until parsed. A newer major schema version is refused. An added
   field is ignored; a missing or retyped one quarantines the whole response.
5. For each event: withhold it if event time plus publication delay is after the poll instant,
   fingerprint it, drop a duplicate, map, validate, stamp capture time and sequence (PE4).
6. The fingerprint is SHA-256 over length-prefixed source, schema version, source key, event
   time and canonical body. A corrected body is a new event.
7. The cursor moves past accepted events only, never a withheld one. A checkpoint is written
   after the batch is accepted, and a restart reloads its carried fingerprints.
8. A bounded queue feeds consumers. When full, polling stops and the deferral is counted.
9. Documents are parsed in a sandbox with no credentials, network or tools. Language,
   translation and engine version are recorded; the original stays the evidence.
10. The plaintext client refuses `https`, so a connector goes out through the egress proxy
    (`infrastructure/egress/envoy.yaml`). A separate TLS client exists, but the connector
    transport does not use it. No deployed process has an outbound HTTPS path yet.

**Contract.**
```rust
// exists: qip_market_ingestion::connector (trait abridged)
pub trait SourceConnector: std::fmt::Debug {
    fn fetch_request(&self, cursor: &Cursor) -> Result<SourceRequest>;
    fn map(&self, event: &RawEvent, ingest_time: Timestamp) -> Result<SensedRecord>;
}
pub fn poll(&mut self, connector: &mut dyn SourceConnector,
    transport: &mut dyn SourceTransport, at: Timestamp) -> Result<PollReport>;
```
- A connector has no socket and no clock. The same responses and instants give the same records.
- Nothing is dropped silently: each failure is quarantined with a reason code and counted.

**State and bounds.** Each connector holds one cursor, 8,192 dedup fingerprints (a checkpoint
carries 256) and 256 quarantine entries. An envelope carries raw bytes up to 64 KiB.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| The source accepts the connection and says nothing | The read times out; after the ladder ends the request is held as exhausted | PE1, PL8 |
| Answers arrive but the newest event is old | Marks the feed stale, a different state from silent | PE5, RK4 |
| A field is removed or retyped | Quarantines the response; no records from a guess | PE1, RK4 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Once only | The same event served twice publishes once; removing the dedup check fails the test | Now |
| Silence is bounded | A peer that never answers is refused inside the timeout | Now |
| No early record | An event inside its publication delay is withheld, then served, not lost | Now |
| A source runs for real | One permitted source streams 7 days with every gap accounted for | 7 days, after Door 1 |

**Build steps.**
- [x] Runtime gates: rate, backoff, schema, dedup, withholding, quarantine, checkpoint
- [ ] A bounded queue with a counted deferral between runtime and consumer
- [ ] The document path: sandboxed parser, language and translation lineage
- [ ] One connector through the egress proxy in a deployed environment, journaled for 7 days

### PE4 · Two-time records and the point-in-time store

| | |
|---|---|
| Lane | L2 to stamp each record and answer reads. L3 to rebuild, replay and join for training |
| Takes | `MarketEventEnvelope` from PE3; quality and quarantine marks from PE5; entity identifiers from PE6; retention class from PE2; market events from PE8 |
| Gives | As-of reads of records to PE7, PE10, CO3 and CO9; training joins to GR5; the instants a `ReplayManifest` needs to PE9; proof of what was knowable to KN3 |
| Waits on | Nothing |
| Sources | v10.1 §7, §43; v13.0 §35; v14.0 §51 |
| In the tree | partial. `backend/crates/libs/qip-contracts/src/time.rs` (`Stamped`), `backend/crates/libs/qip-compliance/src/pit.rs` (`PointInTime`, `LeakageDetector`), `backend/crates/services/qip-world-model/src/features.rs` (`FeatureStore::lookup_as_of`, in memory). The connector runtime withholds early events. No durable two-time record store was found, and `PointInTime` has no production reader |
| Register | R12-DATA, R12-EVENT, R12-TICK |

**Why it exists.** A backtest that beats its live self has usually read a fact the platform
could not have known. A feature readable before its knowable instant is a defect however good
the result looks, because the result is made of the leak.

**How it works.**
1. Each record carries three instants: valid (when true), knowable (when it could first have
   been known) and received. Replaying a decision uses the later of knowable and received.
2. Backfill takes knowable from the source's publication instant only where the source proves
   it, else the receipt instant. Nobody estimates it earlier.
3. A knowable instant before the valid one is moved forward to it and flagged, as `Stamped`
   does. A scheduled future fact carries its effective date as a separate field.
4. The store is append-only. A revision or late record is a new row with its own knowable
   instant, so yesterday's read still returns yesterday's figure.
5. A read names both instants: the latest row valid at or before `v` and knowable at or before
   `k`. There is no read without `k`.
6. A research reader discards what was not knowable at its horizon. It narrows, never widens.
7. A derived value is knowable only when its latest input is. Missing stays missing, never
   zero, and a value past its staleness limit is no value.
8. A quarantine mark has its own declared instant: it hides rows from live reads without
   changing what a replay of an earlier decision saw.
9. Training joins on entity and knowable instant pass the leakage detector. One leaked input
   fails the run.

**Contract.**
```rust
// exists: qip_contracts::time::Stamped, qip_compliance::pit
pub fn as_of(as_of: Timestamp, facts: impl IntoIterator<Item = Stamped<T>>) -> PointInTime<T>;
pub fn restrict_to(self, earlier: Timestamp) -> Result<Self>;
// exists: qip_world_model::features::FeatureStore
pub fn lookup_as_of(&self, feature: &str, subject: &str, valid_at: Timestamp,
    known_at: Timestamp) -> FeatureLookup<'_>;
// new
pub struct TwoTime<T> { pub row: Stamped<T>, pub received_at: Timestamp, pub revision: u32 }
```
- No accessor returns a row knowable after the horizon.
- "Evicted" and "no value" differ, and an older value stands in for neither.
- Rows are ordered by valid, knowable, revision, so two replays read the same bytes.

**State and bounds.** Durable rows are partitioned by knowable date and kept as PE2 and PL5
allow. Memory holds at most 512 values a series and 4,096 series.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A source claims a fact arrived before it happened | Moves knowable forward, flags it and counts it | PE5 |
| A read reaches past the retained window | Answers `Truncated`; the caller goes to the durable record or gets nothing | The caller |
| Today's tree: a quarantine span has no declared instant | An as-of read can change after the fact; step 8 closes it | KN3 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| The future is absent | A later-knowable fact is not in the reader; dropping the check in `as_of` fails the test | Now |
| Replay is unchanged | Reads for 1,000 past decisions return identical bytes after revisions and quarantines land | Now, on planted data |
| A planted leak is caught | A join with one future input is refused and names it | Now |
| Live and replay agree | Features replayed for a day of decisions match the recorded ones with 0 differences | 1 day of shadow |

**Build steps.**
- [x] `Stamped`, the narrowing reader and the leakage detector
- [x] Two-time feature reads with eviction and quarantine answers; early events withheld
- [ ] A declared instant on each quarantine span, and `lookup_as_of` honouring it
- [ ] `received_at` on every record kind; the connector handover drops the envelope today
- [ ] The append-only record store, partitioned by knowable date, rebuilt from the log
- [ ] Route research reads through `PointInTime`, with a test that no other path exists
