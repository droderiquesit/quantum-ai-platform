# Data model: Evidence Acquisition

Common fields are in `SD-05`. Retention: by each rights record; the register and deletion certificates permanently.

| Entity | Key fields | Rules |
|---|---|---|
| **Source** (`DE-01`) | `source_id`, `hosts[]`, `mode`, `interval`, `rate_limit`, `state`, `serves[]` | Only `active` opens the way out |
| **Rights record** (`DE-02`) | `source_id`, `permissions{12}`, `terms_digest`, `read_by`, `read_on`, `valid_to` | Default of each permission is prohibited |
| **Raw object** (`DE-03`) | `digest`, `source_id`, `fetched_at`, `bytes_ref` or `not_kept_reason`, `terms_digest`, `state` | Written before acknowledgment |
| **Check result** | `digest`, `check`, `version`, `outcome`, `action` | quarantined → released by a person, or rejected |
| **Canonical event** (`DE-05`) | `event_id`, `subject`, `attribute`, `value`, `unit`, `times{}`, `fingerprint`, `corrects`, `mapping_version` | One for each fingerprint; corrections point back |
| **Source proposal** | `gap`, `expected_value`, `cost`, `terms_digest`, `trial_ends` | Cannot change a source's state |
| **Deletion certificate** | `source_id`, `derived[]`, `rebuilt[]`, `deleted[]`, `backups_until`, `due_on` | Complete only when every derived item has an outcome |

Constrained fields, each cited by the task that enforces it: `Canonical event.corrects`, `Canonical event.fingerprint`, `Canonical event.mapping_version`, `Canonical event.times`, `Check result.action`, `Check result.outcome`, `Deletion certificate.backups_until`, `Deletion certificate.derived`, `Deletion certificate.due_on`, `Raw object.digest`, `Raw object.fetched_at`, `Raw object.not_kept_reason`, `Rights record.permissions`, `Rights record.read_by`, `Rights record.valid_to`, `Source proposal.expected_value`, `Source proposal.trial_ends`, `Source.hosts`, `Source.interval`, `Source.rate_limit`, `Source.serves`, `Source.state`.

## State changes

**Source**: proposed → approved → active → paused | lapsed | retired. Only a person moves it to approved.

**Raw object**: received → quarantined → clean | rejected → expired or deleted.
