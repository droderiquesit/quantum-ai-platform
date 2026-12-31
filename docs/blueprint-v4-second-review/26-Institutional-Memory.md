# 26 — Institutional Memory

The brief's ten memory types: what each is here, how it is written, how
it is read and when it is given up. The graph is in
[25](25-Knowledge-Graph.md); the loop that uses lessons is in
[32](32-Continuous-Learning.md); the research registry is in
[33](33-Scientific-Discovery.md); classes are in [24](24-Data-Governance.md).

## 1. Verdict

- **Ten names, three stores.** Of the brief's ten memory types, three are
  stored kinds (episodic, semantic, procedural), one must never be stored
  (working), four are tagged views over records another service owns
  (financial, business acquisition, engineering, experiment) and two name
  the whole (long-term, institutional). Ten stores would be ten places
  for one fact to disagree.
- **The rules exist and are good; the memory does not last.** Reads as of
  a date, a lesson promoted only from several independent episodes,
  supersession without overwriting and a retention policy on every entry
  are all tested [V], in bounded in-memory stores that give up the oldest
  of 4,096 episodes [V]. Class `IMPROVE`, priority `P1`.
- **Episodes are modelled twice**, in two crates, and a third vocabulary
  of six kinds sits in a contracts crate [V] (`Q-158`).
- **Retrieval is hybrid already**, over an in-tree embedder its own text
  calls lexical, "not a learned semantic one" [V]. A learned embedding is
  bought only on a measured gain (`Q-159`).
- **A lesson is a hypothesis with an expiry** (`F55`). Recall informs a
  decision and never makes one.
- **What should not be built:** a store per memory type, a memory per
  agent, a separate vector database, model conversations kept as memory,
  a second copy of negative results, or memory holding personal data.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| Episodes, lessons, procedures | `backend/crates/libs/qip-agents/src/memory.rs` | IMPLEMENTED, TESTED | 4,096 episodes, the oldest given up; a lesson needs several independent episodes and is read only as of a date; a procedure needs 3 correct episodes, keeps 16 versions, and 256 are held [V] |
| A second episodic memory | `backend/crates/libs/qip-ai/src/memory/` | IMPLEMENTED, TESTED | Its own `Episode` type; 4,096 entries, two times, recall by locality-sensitive hashing; a recalled precedent does not change a confidence [V] |
| A registry and a six-kind vocabulary | `MemoryRegistry` in the first file; `MemoryKind` in `backend/crates/libs/qip-contracts/src/expansion.rs` | IMPLEMENTED, TESTED | Episodic, semantic, procedural, failure, simulation, compressed abstraction; an entry with no retention policy is refused [V] |
| Hybrid retrieval, an embedder | `backend/crates/libs/qip-ai/src/retrieval.rs`, `embedding.rs` | IMPLEMENTED | "Hybrid by default: BM25 over terms plus cosine over embeddings"; lexical feature hashing [V] |
| Negative results | `TrialLedger`, `backend/crates/services/qip-world-model/src/falsification.rs` | IMPLEMENTED, TESTED | `already_refuted` screens a repeat; a family's trial budget is bounded [V] |
| Declined decisions | `backend/crates/runtime/qip-kernel/src/precedent_declines.rs` | IMPLEMENTED | Joins recalled episodes to the scores of declined orders; returns counts and never loosens a rule [V] |
| Lessons on the event log | `lesson.recorded`, `backend/crates/libs/qip-events/src/topic.rs` | IMPLEMENTED | Whether a restart reads them back was not established here [U] |
| Engineering memory | `docs/adr/`; the branch handoff note of `scripts/handoff.sh` | DOCUMENTED | Reviewed files, not rows |
| Anything persisted or deployed | — | Absent; not VERIFIED IN PRODUCTION | TESTED means a test exists; none was run here |

## 3. Design

### 3.1 One store, written by events

```mermaid
flowchart TB
    subgraph WRITE["Writing"]
        EV["Events: decisions, runs, incidents, experiment verdicts"] --> G{"Class, source and retention stated?"}
        G -->|"no"| X["Refused"]
        G -->|"yes"| EP["An episode, before its outcome is known"]
        EP -->|"several independent episodes"| C["A lesson candidate"]
        C -->|"L3, with a review date"| LS["A lesson"]
        LS -->|"expired, refuted or its source withdrawn"| RT["Superseded or withdrawn, and kept"]
    end
    subgraph READ["Reading"]
        Q["A question, as of a date"] --> H["Hybrid retrieval: text, vectors, filters"]
        H --> A["Items with source, standing and class"]
        A --> U["A run or a person: recall informs, never decides"]
    end
    EP --> H
    LS --> H
```

### 3.2 Writing

| Rule | Why |
|---|---|
| No item without a class, a source and a retention class | Poisoning (`F36`); the registry's refusal exists [V] |
| An episode is written when the thing happens. Its outcome is linked later and never edited in | Hindsight; success and failure are recorded alike |
| A lesson is a candidate at L2 and a lesson at L3, with a review date; it expires unless re-confirmed | `F55`, as [32](32-Continuous-Learning.md) has it |
| Supersede or withdraw; never overwrite or delete | A decision is explained by what was known then |
| Outside content does not write memory. It passes `svc.sec.guard` and enters as "reported"; a model's summary of it is trusted no more | The brief's rule on untrusted content |
| A withdrawn, quarantined or destroyed source withdraws what it supported and names the decisions that read it | ADR 0484 (Accepted 2026-11-12); `Q-137` |
| Nothing personal in general memory; case memory is read only inside its case; nothing of class secret is ever an item | [24](24-Data-Governance.md) |
| Working memory is not persisted | Injected text must not outlive a run ([28](28-Agent-Orchestration.md)) |
| A negative result is never evicted | It is the cheap half of knowledge |

### 3.3 Reading

Hybrid retrieval is the default reader: full text, vectors and filters
(kind, domain, case, standing, class) fused by rank, always as of a date.
Every item returns with its source, standing and class, and a generated
answer cites the item and the span or is not shown. A role reads only
the memory types its manifest names. Recalling an item changes no
confidence, limit or authority.

| | Version A | Version B | Version C |
|---|---|---|---|
| Store | Rows, and vectors beside them, in the one PostgreSQL. Until `OD-19` is decided: the bounded stores and the log | The same | A vector store only on a measured miss |
| Retrieval | Full text and the in-tree embedder; a learned embedding only on a measured gain | Graph expansion on trial ([25](25-Knowledge-Graph.md)) | The same |
| Views | Financial, engineering, experiment | Business acquisition, per case | Per company |

## 4. Contracts

Tables are declared as designed and depend on `OD-19`. The decision
record belongs to [29](29-Decision-Intelligence.md); hypotheses and
trials to [33](33-Scientific-Discovery.md).

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.know.memory-recorded.v1` | `svc.know.memory` | item id, kind, domain, case id, class, retention class, standing, source refs, occurred at, known at | `svc.obs.audit` |
| `evt.know.lesson-changed.v1` | `svc.know.memory` | lesson id, state (candidate, lesson, superseded, expired, retracted), supporting episodes, independent sources, review date, authorizer | `svc.ai.evals`, `svc.risk.challenge`, `svc.obs.audit` |
| `evt.know.memory-withdrawn.v1` | `svc.know.memory` | item ids, reason (source withdrawn, takedown, destruction, retraction), the decisions that read them | `svc.ai.evals`, `svc.obs.audit` |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/know/memories` | Search memory as of a date | L1 | text, kind, domain, case, standing, outcome; rows no higher than the reader's class |
| `POST /v1/know/memories` | Record an episode or an index item | L2 | kind, domain, class, retention class, source refs; refused without any one |
| `POST /v1/know/lessons` | Propose a lesson candidate | L2 | statement, supporting episodes, falsifier |
| `PUT /v1/know/lessons/{id}` | Promote, re-confirm, supersede or retract | L3 | state, review date, evidence |
| `POST /v1/know/memories/{id}/withdrawal` | Withdraw an item, keeping the row | L3 | reason |
| `GET /v1/know/procedures` | Procedures with their versions and support | L1 | — |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `know.memory_item` | id, kind, domain, case_id, summary, standing, outcome_ref, occurred_at, known_at, retention_class, expires_at, superseded_by, withdrawn_at | `svc.know.memory` | internal; confidential when scoped to a case |
| `know.memory_source` | item_id, source_kind, ref, span | `svc.know.memory` | internal |
| `know.lesson` | id, statement, falsifier, support_count, independent_sources, state, review_at, valid_from, superseded_by, authorizer | `svc.know.memory` | internal; confidential when a source is |
| `know.procedure` | id, name, version, steps_ref, support_count, recorded_at | `svc.know.memory` | internal |
| `know.embedding` | item_id, model_version_id, dimensions, vector, created_at | `svc.know.memory` | internal; confidential when its item is |

## 5. Brief coverage

| The brief says | Decision |
|---|---|
| "Record successful and unsuccessful decisions." | One episode per decision of [29](29-Decision-Intelligence.md), written when it is made, its outcome linked when scored. Declined decisions are scored as counterfactuals ([10](10-Counterfactual-Intelligence.md)) |
| "Preserve negative research results." | `KEEP`: the trial ledger and registry of [33](33-Scientific-Discovery.md) are the record; memory indexes each null and never evicts it |
| "Distinguish verified facts from hypotheses and predictions." | Each item carries the standing of [25](25-Knowledge-Graph.md): an episode records what happened, a lesson is a hypothesis, a forecast is a prediction until resolved |
| "Maintain privacy protections and appropriate data access." | The writing rules on outside content, withdrawal and personal data; reads filtered by class and case; a vector takes the class of its text |

| The brief's memory type | What it is here | Today | Decision |
|---|---|---|---|
| Working memory | The context of one run | The runtime's context; gone with the run | `KEEP`; never stored. The run record keeps digests |
| Episodic memory | What happened: a decision, a run, an incident, each with its outcome | Two implementations, in memory [V] | `IMPROVE`: one, persisted |
| Semantic memory | Lessons generalised from several independent episodes | `Lesson`, read as of a date [V] | `KEEP`; add the review date |
| Procedural memory | How a task is done, versioned | `Procedure` [V]; runbooks and skills as files | `KEEP`; files stay the record for people |
| Long-term memory | Not a type: whatever is persisted under a retention class | Nothing outlives the process but the log | A property of the three stored kinds |
| Financial memory | A view: items tagged financial that reference the ledger and the paper portfolio | The paper cycle's episodes and decline counts | A tag; the numbers stay in `svc.acct.ledger` |
| Business acquisition memory | A view per case: why a deal was passed, what diligence found, what a lender said | Not built. `qip-private-markets` is where it goes | `ADD` in B: a tag and a case id; confidential |
| Engineering memory | Decision records, incident lessons, handoff notes | The repository | `KEEP` the repository as the record; index it only |
| Experiment memory | Every hypothesis, experiment and verdict, nulls included | The trial ledger [V] | `KEEP` in [33](33-Scientific-Discovery.md); memory points, never copies |
| Institutional memory | The whole, read through one query | No single reader | The search path of section 4, not an eleventh store |

Verdicts of [100](100-Technology-Selection.md), unchanged.

| Technology | Verdict | Used in | Why, for this platform | What is used instead |
|---|---|---|---|---|
| pgvector | ADOPT | A B | Embeddings stored beside the rows they describe; one database to back up and restore | — |
| Qdrant | ASSESS | C | When vector search misses a stated latency target at measured volume | pgvector |
| Milvus | HOLD | — | A distributed vector database; beyond any foreseeable need here | — |
| Hybrid retrieval | ADOPT | A B C | Full-text, vector and metadata filters fused by rank; the default reader | — |
| Retrieval-augmented generation | ADOPT | A B C | Every generated claim cites a document and a span, or it is not shown | — |

## 6. Controls and authorization

| Act | Level | Note |
|---|---|---|
| Search memory; read procedures | L1 | Filtered by class and case; as of a date |
| Record an episode or an index item; propose a lesson candidate | L2 | Class, source and retention required |
| Promote, re-confirm, supersede or retract a lesson; withdraw an item | L3 | Reversible; verified by a runner other than the proposer |
| Lower an item's class, or read case memory outside its case | Not offered in Version A | `Q-139` |

- **Financial controls:** summarising and embedding are model calls under
  the gateway's caps ([31](31-Model-Routing.md)). Memory spends nothing itself.
- **Classification:** an item takes the class of its most restricted
  source. A vector is computed only by a tier approved for its text's
  class (`OD-12`, `F57`).
- **Failure:** with memory unavailable a run proceeds without recall and
  says so. Episodes derive from events, so a failed write is replayed.

## 7. Cost and value

| | |
|---|---|
| Cost drivers | Rows and vectors in a database already paid for; tokens to summarise and embed an item (`R-25`), if a learned embedding is bought at all; the owner's minutes to promote a lesson |
| Unit | Cost per recalled item cited in an accepted output; lessons re-confirmed per review |
| Value hypothesis | A null is not paid for twice, a passed deal's reasons are found in one query, and a decision is explained by what was known then |
| Stop condition | If a learned embedding does not beat text search on the fixed question set, it is not bought. A view nobody queries for two review intervals is dropped. If lessons surviving re-test stay under the baseline of [32](32-Continuous-Learning.md), promotion stops and memory keeps episodes only |

## 8. Validation

Kept (they exist; none was run here), in `backend/crates/libs/qip-agents/tests/`:
`a_lesson_learned_tomorrow_cannot_inform_a_decision_today`,
`a_lesson_from_one_episode_is_not_promoted`,
`a_superseded_lesson_stays_readable_for_the_dates_it_governed`,
`a_regraded_episode_keeps_the_outcome_it_replaced_on_record`,
`a_memory_entry_without_a_retention_policy_is_refused_by_the_registry_learn_writes_through`.

To add: `an_item_without_a_class_a_source_or_a_retention_class_is_refused`,
`an_episode_is_written_before_its_outcome_and_the_outcome_is_linked_not_edited`,
`a_lesson_past_its_review_date_is_not_returned_as_a_lesson`,
`a_withdrawn_source_withdraws_its_items_and_names_the_decisions_that_read_them`,
`a_negative_result_is_never_evicted`,
`a_recalled_item_changes_no_confidence_and_no_limit`,
`a_reader_below_an_items_class_gets_no_row_and_no_count`,
`a_vector_is_never_computed_by_a_tier_its_class_is_not_approved_for`,
`a_restarted_memory_answers_an_as_of_query_as_it_did_before`.

| Measure | Threshold |
|---|---|
| Items with no source, class or retention class | 0 |
| Lessons past review still served as lessons | 0 |
| Experiments registered that an earlier verdict already refuted | 0 |
| Recall on a fixed question set, hybrid against text alone | A baseline first ([98](98-Performance-Metrics.md)) |

Mutations: evict by age alone (the negative-result test must fail); drop the as-of predicate from one read (the tomorrow test must fail).

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| A wrong lesson is stored (`F55`) | The error compounds | A lesson is a hypothesis with a review date; withdrawal names the decisions that read it |
| Why a decision was made cannot be recovered (`F83`) | Rework and repeated mistakes | An episode per decision, written at the time; nothing overwritten |
| Hostile content enters memory (`F36`) | Polluted recall | The guard; class and source on every item; withdrawal by source |
| A destroyed document survives as a memory | A breach of a confidentiality agreement | Case memory is withdrawn with its source (`Q-137`); a lesson survives only if it states no confidential fact |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-158 | Episodes are modelled in `qip-agents` and again in `qip-ai`, and a six-kind vocabulary sits in `qip-contracts`. Which becomes the persisted one? The proposal is the first, whose rules are the tested ones, with the second kept as its reader | Engineering, in the ADR that persists memory | Phase 11 |
| Q-159 | Is a learned embedding bought in Version A? The proposal is no: full text and the in-tree embedder first, and a learned one only if a fixed question set shows a gain, on a tier approved for the class | Owner, on engineering's measurement | Phase 11; Phase 14 for the route |
| Q-160 | How long does a lesson live before it must be re-confirmed, and by whom where no outcome can score it? The proposal is 90 days [A], by `svc.ai.evals` where an outcome exists and by the owner otherwise | Owner | Phase 11 |
