# 25 — Knowledge Graph

Entities, the relations between them, the standing of each claim and how
the graph is read. Memory is in [26](26-Institutional-Memory.md); the
world model that reasons over the graph is in [11](11-World-Models.md);
causal claims are in [09](09-Causal-Intelligence.md); the four times are
in [23](23-Data-Architecture.md).

## 1. Verdict

- **The graph is well made and forgets everything at a restart.** Facts
  carry two times, a source and a confidence; a retraction never deletes;
  contradictions are recorded; no record may hold more than 280 characters
  of a source [V]. All of it is in memory, and the kernel's own text says
  a restarted platform "does not rebuild the graphs from the log" [V].
  Class `IMPROVE`, priority `P1`.
- **Its vocabulary is listed markets.** 8 node kinds, 18 entity kinds and
  24 relationship kinds [V]. None says owns, lends to or brokers for, and
  no kind names a lender, a deal, a technology or a software component [V].
- **Of the brief's 21 subjects, 14 are kinds or edges that exist, 3 are
  added in Version B, 3 are references to a record another service owns
  and 1 does not belong in this graph.**
- **A merge cannot be reversed today** [V], and `F42` assumes it can.
  Two types are named `KnowledgeGraph` and neither links the other [V].
- **Persist it as rows:** an entity table and a relation table with
  validity intervals, in the one PostgreSQL (`BP4-D08`), after `OD-19`.
- **What should not be built:** a graph database, a second graph for
  businesses, a node for every record another service already owns, an
  ontology of everything, or an edge written by a model with no source.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| The graph | `backend/crates/services/qip-world-model/src/graph.rs` | IMPLEMENTED, TESTED | In-memory maps. A fact holds `valid_from`, `valid_to`, `recorded_at`, `retracted_at`, a confidence and a source; a confidence outside 0 to 1 or an empty source is refused; "A retracted fact is never deleted" [V] |
| Reads as of two instants; multi-hop reads | The same file: `facts_at`, `neighbours`, `paths_between`, `reachable` | IMPLEMENTED | Every read takes a valid instant and a known instant [V] |
| No copied documents | `EXCERPT_LIMIT = 280`; `backend/crates/services/qip-world-model/tests/no_copied_documents.rs` | TESTED | A write carrying a payload body is refused |
| Contradictions | `CONTRADICTION_GAP = 0.25`; `tests/contradictions.rs` beside it | TESTED | Both statements stay readable, linked by a record |
| A withdrawn source withdraws its facts | `retract_source`, `downweight_source` | IMPLEMENTED | By retraction |
| Entity resolution | `backend/crates/services/qip-entity-resolution/src/` | IMPLEMENTED, TESTED | Conflicting identifiers block a merge; an uncertain match is held for review; a link carries its evidence. A search for a split or an unmerge found nothing [V] |
| Vocabulary | `entity.rs`, `relationship.rs` in that crate; `NodeKind` in `graph.rs` | IMPLEMENTED | 18, 24 and 8 values [V] |
| A versioned ontology | `OntologyRegistry`, `backend/crates/libs/qip-agents/src/registries.rs` | IMPLEMENTED, TESTED | An extension cites an evaluation |
| Persistence | `backend/crates/runtime/qip-kernel/src/world_snapshot.rs` | Absent | "A restarted platform starts from an empty world model" [V] |
| A second graph type | `backend/crates/services/qip-web-trust/src/takedown.rs` | IMPLEMENTED, TESTED | The same name, for takedown propagation; it does not name the first crate [V] |
| Anything deployed for this purpose | — | Not VERIFIED IN PRODUCTION | TESTED means a test exists; none was run here |

## 3. Design

### 3.1 Two tables and one read rule

An entity is a row. A relation is a row from one entity to another with
a kind, a validity interval, the instant it became knowable, a standing,
a confidence and at least one source row. Every read states a valid
instant and a known instant; `known_at` is the one predicate, as in
[23](23-Data-Architecture.md). A correction is a new row.

```mermaid
flowchart LR
    L["A promoted layer of svc.data.store"] --> R{"Resolver: which entity is this?"}
    R -->|"identifiers agree"| E["An entity row"]
    R -->|"uncertain, or two candidates"| H["Held for a person"]
    R -->|"no candidate"| N["A new entity"]
    H -->|"link or keep apart"| E
    N --> E
    L --> F["A relation with its source and standing"]
    E --> F
    W["A source withdrawn or taken down"] -->|"retracts, never deletes"| F
    F --> Q["Reads as of a valid instant and a known instant"]
    Q --> U["svc.sim.twin, svc.know.memory, the acquisition services"]
```

### 3.2 The standing of a claim

| Standing | Requires | Shown as |
|---|---|---|
| Verified fact | A primary source (a filing, a registry, a document held, the platform's own ledger) or two independent sources that agree, and no open contradiction | A fact, with its source |
| Reported | One source, uncorroborated. A model's extraction is at most this, with the span it cites | "Reported by", with the source |
| Hypothesis | A proposed relation with a falsifier, registered in [33](33-Scientific-Discovery.md) | A hypothesis; never an input to arithmetic |
| Prediction | A forecast with a resolution date ([11](11-World-Models.md)) | A prediction; it resolves to a score, and to a fact only by a later source |
| Retracted | Withdrawn, refuted or past its review date | Hidden by default; readable as of its dates |

A standing rises by evidence and never by repetition: copies of one
report count once. Causal claims keep their own four standings in
[09](09-Causal-Intelligence.md).

### 3.3 Growth and retrieval

A kind is added through the ontology registry, citing the decision that
needs it, and retired when nothing reads it. A record another service
owns (a deal, a strategy, a hypothesis, a series) is referenced by its
identifier and is never copied into a node. Retrieval in Version A is by
key, by neighbour and by a bounded path of three hops [A]; hybrid
retrieval ([26](26-Institutional-Memory.md)) finds the entity and the
graph expands it.

| | Version A | Version B | Version C |
|---|---|---|---|
| Store | The two tables in the one PostgreSQL; the market graph a projection rebuilt from the log, as `Q-104` proposes | The same | The same; a graph database stays `HOLD` |
| Vocabulary | Market kinds only, as [11](11-World-Models.md) has it; counterparties are rows of their own service | Company, deal, lender and statement kinds; owns, lends-to and brokers-for edges | Group structure for a holding company |
| Retrieval | Key, neighbours, a bounded path | Graph-based retrieval on trial against hybrid | Kept only if it won |

## 4. Contracts

Tables are declared as designed and depend on `OD-19`. `know.causal_claim`
belongs to [09](09-Causal-Intelligence.md).

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.know.entity-resolved.v1` | `svc.know.graph` | entity id, kind, decision (created, linked, held, merged, merge reversed), record source, identifiers matched, score, decided by | `svc.know.memory`, `svc.obs.audit` |
| `evt.know.relation-recorded.v1` | `svc.know.graph` | relation id, from, to, kind, valid interval, known at, standing, confidence, source ids. Emitted again on a retraction or a change of standing | `svc.sim.twin`, `svc.know.memory`, `svc.obs.audit` |
| `evt.know.ontology-changed.v1` | `svc.know.graph` | kind, family, version, change (added, retired), evaluation reference, authorizer | `svc.obs.audit` |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/know/entities` | Find entities by name, identifier or kind, as of a date | L1 | filters; rows no higher than the reader's class |
| `GET /v1/know/entities/{id}` | One entity with its identifiers, links and their evidence | L1 | — |
| `GET /v1/know/entities/{id}/neighbours` | Relations as of a valid date and a known date, to a bounded depth | L1 | kind, standing, depth of 3 at most |
| `PUT /v1/know/resolutions/{id}` | Decide a held match: link, keep apart, or reverse a merge | L3 | decision, reason |
| `POST /v1/know/relations/{id}/retraction` | Retract a relation, keeping the row | L3 | reason, source |
| `GET /v1/know/ontology` | Kinds and relation kinds with their versions | L1 | — |
| `PUT /v1/know/ontology/{kind}` | Add or retire a kind | L3 | family, the decision it serves, evaluation reference |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `know.entity` | id, kind, canonical_name, country, coherence, state, valid_from, valid_to, known_at | `svc.know.graph` | internal; personal for a natural person |
| `know.entity_identifier` | entity_id, scheme, value, source_id, known_at | `svc.know.graph` | internal |
| `know.resolution` | id, record_source, record_digest, candidate_entity_id, score, decision, decided_by, decided_at, reversed_at | `svc.know.graph` | internal |
| `know.relation` | id, from_entity, to_entity, kind, attributes, valid_from, valid_to, known_at, retracted_at, review_at, standing, confidence | `svc.know.graph` | internal; confidential for a deal or an owned company; personal when an end is a natural person |
| `know.relation_source` | relation_id, source_id, document_id, span, excerpt of 280 characters at most, recorded_at | `svc.know.graph` | internal; confidential when its source is |
| `know.contradiction` | id, relation_a, relation_b, gap, found_at, resolved_by | `svc.know.graph` | internal |
| `know.ontology_kind` | name, family, version, evaluation_ref, added_at, retired_at | `svc.know.graph` | internal |

## 5. Brief coverage

| The brief says | Decision |
|---|---|
| "Create an evolving knowledge graph representing:" | Kept and persisted. It evolves by dated rows and a versioned vocabulary, not by overwriting; the subjects are below |
| "Distinguish verified facts from hypotheses and predictions." | The standing column of section 3.2, on every relation and printed on every read |
| "Maintain privacy protections and appropriate data access." | A natural person is a name and a role, class personal, and not before `Q-157`; a read returns nothing above its reader's class and does not reveal that more exists |

| The brief's subject | In the graph today | Decision |
|---|---|---|
| Companies | `Company`, resolved by identifier and name | `KEEP`; a private company in B, keyed by registry number and name |
| Business owners | `Person` and an `Officer` edge; no ownership edge [V] | `ADD` in B: an owns edge with a share and a source; class personal |
| Industries | `Industry`, `Sector`; `InIndustry` | `KEEP` |
| Countries | `Country`; `DomiciledIn`, `RevenueExposure` | `KEEP` |
| Governments | `CentralBank` and `Regulator` only | `KEEP` those; a general kind is `DEFER` until a decision needs one |
| Markets | `Market`, `Venue`, `Index`; `QuotedIn`, `ConstituentOf` | `KEEP` |
| Customers | The `Customer` edge: a role, not a kind | `KEEP`; an owned company's customer list stays out ([24](24-Data-Governance.md)) |
| Suppliers | The `Supplies` edge | `KEEP` |
| Competitors | The `Competitor` edge | `KEEP` |
| Investors | `Fund`; no invests-in edge | `ADD` in B as an edge; in A a row of `svc.acq.relationships` |
| Lenders | None [V] | `ADD` in B: a lends-to edge between companies; in A a row of `svc.acq.relationships` |
| Acquisitions | None | A reference to the deal record of `svc.acq.pipeline`; a deal kind in B |
| Financial instruments | The `FinancialObject` node kind; `Contract`, `Commodity`, `Currency`; `Issues`, `DerivesFrom` | `KEEP` |
| Corporate relationships | `SubsidiaryOf`, `Officer`, `CounterpartyOf` | `KEEP`; ownership with a share in B |
| Supply chains | `SupplyChain`; `Supplies`, `ConsumesCommodity`, `ProducesCommodity` | `KEEP` |
| Technologies | None [V] | A reference to the radar's record (`svc.res.radar`); no kind |
| Economic indicators | The `Factor` node kind; `LoadsOnFactor` | `KEEP`; the series stays in `svc.data.store` |
| Opportunities | The `Thesis` node kind, for markets | A reference to the case of `svc.acq.sourcing`; no copy |
| Strategies | `Thesis`, `Portfolio`; `ExpressesThesis`, `HeldIn` | `KEEP`; the strategy record belongs to `svc.fin.strategies` |
| Software components | None [V] | Not in this graph: the build already derives the dependency graph for `svc.eng.factory`, and a copy would drift |
| Research findings | The `Evidence` node kind; `SupportsThesis`, `ContradictsThesis` | `KEEP`; the finding is the hypothesis of [33](33-Scientific-Discovery.md) or the claim of [09](09-Causal-Intelligence.md), by id |

Verdicts of [100](100-Technology-Selection.md), unchanged; the last row is named "Graph retrieval" there.

| Technology | Verdict | Used in | Why, for this platform | What is used instead |
|---|---|---|---|---|
| Neo4j | HOLD | — | A second database to run and license for a graph of thousands to low millions of edges [E] | Entity and edge tables |
| Memgraph | HOLD | — | Same; source-available licence [A] | As above |
| PostgreSQL | ADOPT | A B C | Entities, edges with validity intervals, recursive queries | — |
| Graph-based retrieval | TRIAL | B | Entity-anchored multi-hop questions (who lends to, brokers for, owns). Kept only if it beats hybrid retrieval on a fixed question set | Hybrid retrieval |

## 6. Controls and authorization

| Act | Level | Note |
|---|---|---|
| Read an entity, its neighbours or the ontology | L1 | Filtered by the reader's class ceiling |
| Record a relation from a promoted layer | L2 | A source is required; a model's extraction is "reported" at most |
| Decide a held match, reverse a merge, retract a relation, add or retire a kind | L3 | Reversible and recorded |
| Mark a relation verified by hand | L3 | The source is named; never by a model |

- **Financial controls:** none of its own. Extraction is paid from the
  reader's run budget ([28](28-Agent-Orchestration.md)).
- **Classification:** the stricter class wins on every join. Nothing of
  class secret is a node, an attribute or an excerpt.
- **Failure:** an unavailable graph answers "unknown", never an empty
  neighbourhood. The graph reports ready only after its rebuild.

## 7. Cost and value

| | |
|---|---|
| Cost drivers | Rows in a database already paid for; the reader's tokens per extracted relation (`R-25`); a person's minutes per held match |
| Unit | Cost per verified relation; held matches a week; reads per kind |
| Value hypothesis | Who owns, lends to or brokers for is answered from sourced, dated rows in one read, not from a model's recollection |
| Stop condition | A kind nothing reads for two review intervals is retired. Graph-based retrieval that does not beat hybrid retrieval on the fixed question set is removed, not retuned. If held matches outrun what the owner clears in a week [A], that source's intake pauses |

## 8. Validation

Kept (they exist; none was run here):
`no_graph_record_holds_a_verbatim_span_of_an_ingested_payload_longer_than_the_excerpt_limit`,
`two_sources_stating_one_relationship_materially_differently_are_linked_by_a_contradiction_record_and_both_stay_readable`
(`qip-world-model`); `an_uncertain_match_is_held_for_review_rather_than_guessed`,
`conflicting_identifiers_prevent_a_merge_despite_an_identical_name`
(`backend/crates/services/qip-entity-resolution/tests/resolution.rs`).

To add: `a_restarted_graph_answers_an_as_of_query_as_it_did_before`,
`a_relation_without_a_source_row_is_refused`,
`a_models_extraction_is_never_recorded_as_a_verified_fact`,
`a_reversed_merge_restores_both_entities_and_every_link_they_carried`,
`a_takedown_retracts_the_relations_its_source_supported`,
`a_reader_below_a_relations_class_does_not_learn_that_it_exists`,
`a_prediction_becomes_a_fact_only_by_a_later_source`,
`a_kind_added_without_an_evaluation_is_refused`.

| Measure | Threshold |
|---|---|
| Relations with no source | 0 |
| As-of answers after a restart equal to those before | All of a fixed query set |
| Wrong merges found at review | A baseline first ([98](98-Performance-Metrics.md)) |
| Graph-based retrieval against hybrid (Version B) | Better on the fixed question set, or removed |

Mutations: drop the `known_at` predicate from one read (the as-of test must fail); admit a relation with no source row (its test must).

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| Two companies are merged (`F42`) | Wrong facts on a case | Held matches; a reversible merge, which does not exist yet |
| A fact outlives its truth (`F43`) | Decisions on expired facts | Validity intervals; a review date the existing fact lacks |
| Hostile or wrong content enters (`F36`) | False relations | A source on every row; two sources for a decisive fact; retraction by source |
| The projection cannot be rebuilt | An empty graph after a restart | `Q-104`; "on memory storage this log no longer replays from genesis" [V], so the rebuild is tested on durable storage |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-154 | Counterparties arrive in Phase 7 and the graph in Phase 11. Are lenders, brokers and investors held as rows of their own service until then and linked afterwards, as proposed, or does the graph move earlier? | Owner, on engineering's recommendation | Phases 7 and 11 |
| Q-155 | What makes a fact verified, and who may mark one by hand? The proposal is one primary source, or two independent sources that agree, and by hand only at L3 with the source named | Owner | Phase 11 |
| Q-156 | Two types are named `KnowledgeGraph`. Which is the persisted one, and does a takedown recorded in the second retract the relations of the first? The proposal is one type, with the takedown calling the retraction by source | Engineering, in the ADR that persists the graph | Phase 11 |
| Q-157 | May a natural person (an owner, a broker) be a node before `Q-138` is answered? The proposal is no: a role on the company until then | Owner, with counsel | Phases 7 and 11 |
