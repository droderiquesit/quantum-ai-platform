# Data model: Institutional Memory

Common fields are in `SD-05`. Retention: observations by their source's rights; lineage for the life of what it describes; memories by their half-life.

| Entity | Key fields | Rules |
|---|---|---|
| **Observation** (`DE-04`) | `subject`, `attribute`, `value`, `event_time`, `published_at`, `ingested_at`, `available_at`, `corrected_at`, `effective_from`, `effective_to`, `recorded_at`, `source_event`, `corrects`, `removed` | Only added. `removed` leaves a marker |
| **Input definition** (`DE-06`) | `name`, `version`, `inputs[]`, `tolerance`, `staleness` | A changed rule is a new version |
| **Input value** | `subject`, `definition`, `event_time`, `available_at`, `value` or `missing_reason` | Every version kept. Four reasons for missing |
| **Entity** (`DE-07`) | `entity_id`, `kind`, `identifiers[]`, `merged_from[]`, `state` | Identifiers that conflict block a merge |
| **Edge** (`DE-08`) | `from`, `to`, `kind`, `valid_from`, `valid_to`, `source_event`, `contradicts` | No edge without a source |
| **Memory** (`DE-09`) | `kind`, `statement`, `source_event`, `strength`, `half_life`, `uses`, `helped`, `protected` | Fifteen kinds. Five protected classes do not fade |
| **Passage** | `document_digest`, `span`, `span_digest`, `company`, `rights`, `available_at` | Exact text only |
| **Lineage record** (`DE-11`) | `output_digest`, `input_digests[]`, `process`, `version` | Written with the output or the output is refused |
| **Dataset version** (`DE-77`) | `dataset_id`, `version`, `members_digest`, `owner`, `purpose`, `rights` | Never changes |

Constrained fields, each cited by the task that enforces it: `Dataset version.members_digest`, `Dataset version.owner`, `Edge.contradicts`, `Edge.source_event`, `Edge.valid_to`, `Entity.identifiers`, `Entity.merged_from`, `Entity.state`, `Input definition.tolerance`, `Input definition.version`, `Input value.available_at`, `Input value.missing_reason`, `Lineage record.input_digests`, `Memory.kind`, `Memory.protected`, `Memory.source_event`, `Memory.strength`, `Observation.corrects`, `Observation.published_at`, `Observation.removed`, `Passage.available_at`, `Passage.company`, `Passage.rights`, `Passage.span_digest`.

## State changes

**Entity**: single → merged → single again after an undo. An undo lists what relied on the merge.

**Memory**: proposed → active → weakened → expired; removed with its source at any time. A protected memory leaves only by a person or a lawful deletion.
