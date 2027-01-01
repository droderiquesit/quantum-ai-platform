# Data model: Capability Evolution

Common fields are in `SD-05`. Retention: candidates, judgments and builds 7 years; items 5 years; checkpoints 90 days.

| Entity | Key fields | Rules |
|---|---|---|
| **Candidate** | `candidate_id`, `contents_digest`, `lineage[]`, `change_class`, `stage`, `judgment_ref`, `predecessor`, `triggers` | `judgment_ref` must carry the same `contents_digest`; its signer is not in `lineage` |
| **Capability** (`DE-56`) | `purpose`, `users[]`, `evidence_refs[]`, `monthly_cost`, `contribution`, `state`, `review_by` | `active` needs a user and evidence younger than `review_by` allows |
| **Improvement item** (`DE-57`) | `measure`, `threshold`, `registered_at`, `alternatives[]`, `way_back`, `attempts`, `realized_value` | `registered_at` precedes the first attempt; three alternatives or more; `attempts` at most 3 |
| **Radar entry** (`DE-58`) | `technology`, `area`, `ring`, `own_result_ref`, `review_by` | Adopt and Trial need `own_result_ref` |
| **Model version** (`DE-61`) | `seller`, `licence`, `terms_ref`, `retires_on`, `successor`, `state` | `serving` needs every field |
| **Dataset version** (`DE-77`, defined in `ALG-MEMORY`; only the training checks are added here) | `items_digest`, `rights_checked_at`, `overlap_result`, `frozen` | Checked when built and again when a job starts |
| **Build record** (`DE-62`) | `source_commit`, `contents_digest`, `materials`, `signature` | No start without all four |

Constrained fields, each cited by the task that enforces it: `Build record.materials`, `Build record.signature`, `Build record.source_commit`, `Candidate.change_class`, `Candidate.contents_digest`, `Candidate.judgment_ref`, `Candidate.lineage`, `Candidate.predecessor`, `Candidate.stage`, `Candidate.triggers`, `Capability.evidence_refs`, `Capability.review_by`, `Capability.state`, `Capability.users`, `Dataset version.frozen`, `Dataset version.overlap_result`, `Dataset version.rights_checked_at`, `Improvement item.alternatives`, `Improvement item.attempts`, `Improvement item.measure`, `Improvement item.registered_at`, `Model version.retires_on`, `Model version.state`, `Model version.successor`, `Model version.terms_ref`, `Radar entry.own_result_ref`.

## State changes

**Candidate**: draft → judged → shadow → canary → promoted → (returned); any state → rejected. No step is skipped.

**Capability**: proposed → trial → active → degraded or obsolete → retired. Retiring is decided by a person.
