### PE5 · Data quality and poisoning defence

| | |
|---|---|
| Lane | L2 judges each record before release. L3 judges each source over windows of claims. L0 keeps only the cheap book and staleness checks that PE8 owns |
| Takes | Parsed events from PE3; the licence decision from PE2; `SourceHistory` from PE7; book and sequence faults from PE8; verified outcomes from CO6 |
| Gives | A released record to PE6, PE7 and PE4, or a held one with a reason to KN2; `DataQualityFailure` and `PoisoningFinding` to RK4; source standing to PE1 and PE7 |
| Waits on | Nothing. It only withholds, so a tighter rule may act first and be judged after (I14) |
| Sources | v12.0 §6, §7; v13.0 §35; v14.0 §65 |
| In the tree | partial. Record gate: `backend/crates/services/qip-market-ingestion/src/service.rs` (`IngestionService`), `backend/crates/services/qip-market-ingestion/src/connector/validate.rs` (`SchemaGuard`), `backend/crates/services/qip-market-ingestion/src/connector/quarantine.rs` (`Quarantine`, `QuarantineReason`). Source patterns: `backend/crates/services/qip-world-model/src/poisoning.rs` (`detect_poisoning`, `PoisoningThresholds`). `PoisoningDefence` in `backend/crates/services/qip-web-trust/src/poisoning.rs` is linked by nothing. A finding raises a research observation and holds back no claim |
| Register | R12-DATA, R12-EVID, R13-DATA |

**Why it exists.** A wrong number that parses is worse than a missing one: every size above
inherits it and nothing fails. A hostile source also writes text meant for the reading machine.

**How it works.**
1. Shape first: a missing or retyped field (a price as a JSON number where the contract says
   string) or an unknown major version is refused. An added field is ignored.
2. Then possibility: bid above ask, high below low, a negative size, an impossible timeline.
   These are refusals, never corrections.
3. Then surprise. For each series keep the median and median absolute deviation (MAD) of the
   last 500 accepted values or changes, and score `z = 0.6745 * |x - median| / MAD`. Above 8
   the record is `suspect`: kept, and unusable for sizing until a second independent origin
   agrees. Under 30 values it is unscored, read as uncorroborated. Surprise never deletes.
4. Each source is scanned over 24 hours for five patterns: one near-identical statement
   (3-word shingle similarity 0.6) from 3 sources inside 10 minutes; 60% or more of at least 3
   resolved claims lost; an identity or hash signal that contradicts the source; 2 impossible
   timelines; at least 50 claims and 10 times the median source's volume.
5. A finding quarantines the source: its new claims are stored and weighed zero, and beliefs
   resting only on it are marked stale. One standing per source, held by PE7; no second
   reputation score decides anything.
6. Release needs evidence: 100 consecutive held records that pass every check, at least 20 of
   them corroborated by another origin, journaled through KN2. A spoofed identity is released
   only by a person.
7. Fetched text travels as `Untrusted<String>`. It can become a claim and nothing else: no tool
   call, policy value, budget or address to an agent is built from it (I4, I15). Catch rate,
   false holds and held counts are reported by source and by a closed reason enum.

**Contract.**
```rust
// exists: qip_core::untrusted
pub struct Untrusted<T> { /* private */ }
// exists: qip_world_model::poisoning
pub fn detect_poisoning(fabric: &EvidenceFabric, now: Timestamp, t: &PoisoningThresholds)
    -> Vec<PoisoningFinding>;
// new
pub enum QualityVerdict { Accept, Suspect { z: f64 }, Refuse(QuarantineReason) }
// new
pub struct SourceHold { source: String, class: PoisoningClass, since: Timestamp, clean: u32 }
```
- No path rewrites a value to make it pass. A source hold narrows only.

**State and bounds.** 500 values per series, series capped per source. A fixed quarantine ring
per source with 320-character excerpts. Near-duplicates compare the 512 newest claims.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A source changes a field's meaning and keeps the name | The version check and the surprise score hold it; a schema drift quarantines the source | PE1, PE3 |
| The detector runs on an empty store | Reports "nothing examined", never "clean". This repository has shipped that confusion | PL8 |
| A real market shock trips the surprise score | The record is held only for sizing until a second origin agrees; hard limits still act on it where it tightens | RK5, RK0 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Planted faults are caught | 99% or more of seeded bad records are held, per fault class; removing one check fails its class | 1,000 planted records |
| Clean data flows | Under 1% of records later verified correct were held | 10,000 verified records |
| A held source is inert | A quarantined source's claim moves no belief; removing the hold fails the test | Now |
| Text cannot act | A scraped instruction invokes no tool, changes no policy, spends nothing | Now |

**Build steps.**
- [x] Schema guard, record validation, quarantine ring; five poisoning classes over the fabric
- [ ] A finding places a source hold that the fabric weighs at zero
- [ ] Surprise score with the corroboration rule, then the planted-fault harness
- [ ] Wire or fold `qip-web-trust` so that one defence and one standing exist


### PE6 · Entity resolution and ontology

| | |
|---|---|
| Lane | L3 resolves, reviews and versions the ontology. L2 resolves known identifiers and reads the result. L0 only uses instrument identifiers shipped to the cell |
| Takes | Released mentions and reference records from PE5; identifiers, aliases and countries from PE3; `GapSignal` and new types from GR4 |
| Gives | A stable entity id, or a hold, on every record to PE7 and PE4; the entity graph to CO1 and CO5; instrument links to VS2; shared-exposure links to RK1 |
| Waits on | Nothing. A held match waits for more evidence, never for an approval |
| Sources | v10.1 §7, §8; v13.0 §35; v14.0 §65 |
| In the tree | partial. `backend/crates/services/qip-entity-resolution/src/resolver.rs` (`Resolver`, `ResolverConfig`, `Decision`), `backend/crates/services/qip-entity-resolution/src/matching.rs` (`name_similarity`, `jaro_winkler`), used by `backend/crates/services/qip-world-model/src/world.rs`, which resolves every news mention as `Company`. `OntologyRegistry` in `backend/crates/libs/qip-agents/src/registries.rs`; `OntologyPatch` in `backend/crates/libs/qip-contracts/src/expansion.rs`. `merge` has no undo, and there is no split, hand-labelled error rate or transliteration |
| Register | R12-DATA, R13-DATA |

**Why it exists.** One company arrives as a legal name, a ticker and a registry number. A wrong
merge sends its news to another's securities, and every step after it looks correct.

**How it works.**
1. Normalise the name: lower case, strip punctuation and legal forms, keep the words that
   separate entities ("Holdings", "Series B", roman numerals). Kinds never cross.
2. Identifiers decide first. A strong one (confidence 0.9 or more) that agrees settles the
   match; one that disagrees vetoes it. A ticker is weak, because tickers are reused.
3. Block to at most 25 candidates, then score names by Jaro-Winkler token alignment. A matching
   country adds 0.08, a differing one halves the score, shared attributes add up to 0.09.
4. Three outcomes. At 0.90 or more, and 0.05 clear of the runner-up, link. Below 0.72, create.
   Anything else is `Ambiguous`: held, its evidence kept, retried when an identifier arrives.
5. Every link records its signals. One below 0.85 may inform research and never a size.
6. Nothing is edited in place. Link, merge, split and revert are appended, and the entity is a
   fold over them as of any instant (PE4). A merge moves no record, so a split guesses nothing.
7. Each identifier carries its valid interval, so a reassigned ticker resolves as it stood.
8. The ontology is a versioned registry of types in families (entity, event, relationship,
   market, asset, product, causal driver, lifecycle). A new type is an `OntologyPatch` citing
   the observations that needed it, judged by KN3. Changes are additive; a record keeps the
   version it was written under.
9. Each month a sample is labelled blind and both error rates are published. A rise in
   either narrows automatic linking.

**Contract.**
```rust
// exists: qip_entity_resolution::resolver
pub enum Decision { Linked { /* .. */ }, Created { /* .. */ }, Ambiguous { /* .. */ } }
// new
pub enum LinkAssertion {
    Link { record: String, entity: EntityId, confidence: f64 },
    Merge { keep: EntityId, absorb: EntityId },
    Revert { sequence: u64 },
}
// new
pub fn entity_view(log: &[LinkAssertion], as_of: Timestamp) -> Result<BTreeMap<EntityId, Entity>>;
```
- A held record is never attributed and never silently dropped. A threshold moves through KN3.
- The same log gives the same view. Ties are ambiguous.

**State and bounds.** The assertion log through KN2; a capped view rebuilt from it; holds capped,
the oldest expiring as unresolved with a count.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A wrong merge is found | Appends a revert; beliefs bound to the merged view are marked stale and recomputed | PE7, CO3 |
| A name in a script the normaliser cannot compare | Holds unless a strong identifier settles it | GR4 |
| The hold queue grows faster than it drains | Stops creating candidates from that source and reports the gap | PE1 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Strong disagreement vetoes | Identical names with different strong identifiers never merge; removing the veto fails | Now |
| False merges are rare | No false merge in 600 labelled links, which bounds the rate under 0.5% at 95% confidence | 600 labels |
| Missed links are bounded | At most 10% of labelled same-entity pairs are left apart | 600 labelled pairs |
| Undo is exact | Merge then revert gives a view byte-identical to the one before | Now |

**Build steps.**
- [x] Normaliser, scorer, three-way decision with evidence, identifier veto
- [x] Resolver called by the world model; versioned type registry and `OntologyPatch`
- [ ] Assertion log with revert and split; `entity_view` as of an instant
- [ ] Entity kind taken from the mention, and dated identifiers
- [ ] Monthly labelled sample and the two published rates

### PE7 · Evidence, provenance and truth

| | |
|---|---|
| Lane | L2 admits and weighs each claim. L3 maintains the graph, resolves contests and rebuilds. L0 reads nothing here; a cell carries only references it can resolve itself |
| Takes | Released claims with manifest and licence from PE5, PE3 and PE2; entity ids from PE6; settled outcomes from CO6; takedown and correction requests from PE2 |
| Gives | `EvidencePacket` and `KnowledgeDelta` to CO1, CO3 and CO8; `SourceHistory` to PE5 and PE1; contests to PE11 and CO7; lineage to PL11 and EX4 |
| Waits on | Nothing. A claim informs a belief; it never sets a size, limit or payment (I3, I5) |
| Sources | v12.0 §7, §27; v13.0 §35; v14.0 §51 |
| In the tree | partial. `backend/crates/libs/qip-evidence/src/fabric.rs` (`EvidenceFabric`, `ProvenanceGraph`, `Contest`, `SourceHistory`, `assess_authenticity`), `backend/crates/libs/qip-evidence/src/signature.rs` (`IssuerRegistry`, `verify_detached`), `backend/crates/libs/qip-contracts/src/evidence_packet.rs` (`EvidencePacket`), `backend/crates/runtime/qip-kernel/src/evidence_intake.rs` (`bind_belief`, `trace_belief`). The packet is formed, checked and dropped. NOW beliefs built from in-process sources resolve to no claim. The kernel derives the fabric again from the log at start-up (`rebuild_evidence`), leaving out what a removal covers |
| Register | R12-EVID, R13-EVID |

**Why it exists.** Scraped text is not truth (I5). Ten copies of a release look like ten
witnesses, and a belief that cannot name its evidence cannot be withdrawn.

**How it works.**
1. Refuse a claim without source, both times (PE4), locator, content hash, extraction method
   and licence. A statement is at most 2,048 bytes; the document is found by its manifest.
2. Check the timeline (not ingested before published) and the geography (no event pair needing
   more than 1,000 km/h). An impossible claim is inadmissible and goes to quarantine.
3. Authenticity starts at 0.2 and rises only on proof the claim did not supply: the source's own
   TLS host, an issuer in the committed registry, a signature verified against a committed key,
   a hash pinned by another channel. A mismatch marks the source as spoofed.
4. Weight is `confidence x authenticity x reliability`, where reliability is
   `(corroborated + 1) / (corroborated + contradicted + 2)`. An unknown source reads 0.5.
5. Count origins, not copies. Claims sharing a document, owner or near-identical text are one
   origin with its largest weight. Support for a value is `1 - product(1 - w)` over origins.
6. Two values for one subject, attribute and instant make a `Contest`. Both are kept. An
   official record outranks an aggregator, which outranks commentary; within one tier a later
   claim with authenticity of at least 0.6 may resolve it. Resolution updates both histories.
7. Each admitted claim is journaled; links, contests and graph are replayed from the log.
8. Lineage is one walk: order, `Justification`, belief, claims, document hash, source, licence.
   A missing link fails it by name. The system's own bar history registers claims too.
9. A takedown or correction walks the graph forward. A node with other origins is recomputed;
   one without is withdrawn. Each gets an audit entry.

**Contract.**
```rust
// exists: qip_contracts::evidence_packet
pub type EvidencePacket = Validated<EvidencePacketFields>;
// exists: qip_evidence::fabric
pub struct EvidenceVerdict { pub belief_weight: f64, pub admissible: bool, /* .. */ }
pub struct ClaimKey { pub subject: String, pub attribute: String, pub instant: Timestamp }
// new
pub enum LineageStep { Belief(String), Claim(String), Document(String), Source(String) }
// new
pub fn walk_lineage(graph: &ProvenanceGraph, belief: &str) -> Result<Vec<LineageStep>>;
```
- Copies never raise support, and no contradiction is deleted.
- A model may extract a claim. It never supplies its authenticity or weight.

**State and bounds.** 4,096 claims and 512 source histories by default, oldest evicted with their
edges. A walk past the window replays the journal from PL5.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Two connectors each keep a private evidence store | Every claim is re-admitted into one world store. This repository shipped the split, and the detector read an empty store | PE5 |
| A cited claim was evicted or withdrawn | The walk fails; the belief reads as uncertain and informs no new size | CO3, DE2 |
| A journaled claim cannot be decoded on rebuild | Refuses the rebuild rather than serve a partial graph | PL8 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Copies are one witness | Ten copies give the support of one; removing origin collapse fails | Now |
| Replay is exact | A graph rebuilt from the journal equals the live one, contests included | Now |
| Every decision traces | 100% of orders in a shadow day walk to a source and licence; one deleted claim fails | 1,000 shadow orders |
| Weight predicts truth | In resolved contests the better-supported value wins at least 80% of the time | 200 resolved contests |

**Build steps.**
- [x] Evidence fabric, authenticity, contests, provenance graph, journaled claims
- [x] `EvidencePacket`, signature verification, belief binding and trace
- [ ] In-process sources register claims, so NOW beliefs resolve
- [x] Rebuild at start-up from the log, with removed sources left out
- [ ] Source tiers, each with the weight it may carry
- [ ] `walk_lineage` from an order, shown on the console
