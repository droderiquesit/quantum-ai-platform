# Data model: Independent Assurance

Common fields are in `SD-05`. Retention: seals are permanent; attestations and control results 7 years; judgments as long as the candidate is in use, and 7 years after.

| Entity | Key fields | Rules |
|---|---|---|
| **Hidden set** (`DE-64`) | `family`, `cases_digest`, `exposures`, `runs_this_quarter`, `state` | At most 40 exposures and 4 runs; readable by the judge only |
| **Judgment** (`DE-65`) | `contents_digest`, `set_ref`, `totals`, `detectable_size`, `judge`, `seed` | `totals` rounded to half a point; no case identifiers |
| **Attestation** (`DE-68`) | `contents_digest`, `purpose`, `result_ref`, `signer`, `expires_at` | All required; `result_ref` must resolve |
| **Seal** (`DE-66`) | `day`, `last_position`, `digest`, `signatures[]`, `witness_receipt` | One for each day; two signatures |
| **Control test** (`DE-67`) | `control_id`, `owner`, `interval`, `last_run`, `result`, `seeded_failure` | Older than `interval` reads as failed |
| **Recovery rehearsal** (`DE-69`) | `copy_ref`, `minutes`, `checks[]`, `result` | Passed needs every check |
| **Integrity finding** (`DE-70`) | `setting`, `signed_digest`, `found_digest`, `halt_requested_at` | `halt_requested_at` is required |
| **Second check** | `proposal_ref`, `inputs_digest`, `first`, `second`, `difference` | Both answers use the same `inputs_digest`; any `difference` blocks |

Constrained fields, each cited by the task that enforces it: `Attestation.expires_at`, `Attestation.purpose`, `Attestation.result_ref`, `Attestation.signer`, `Control test.control_id`, `Control test.interval`, `Control test.last_run`, `Control test.owner`, `Control test.result`, `Control test.seeded_failure`, `Hidden set.exposures`, `Hidden set.runs_this_quarter`, `Hidden set.state`, `Integrity finding.found_digest`, `Integrity finding.halt_requested_at`, `Integrity finding.signed_digest`, `Judgment.contents_digest`, `Judgment.detectable_size`, `Judgment.judge`, `Judgment.totals`, `Recovery rehearsal.checks`, `Recovery rehearsal.minutes`, `Recovery rehearsal.result`, `Seal.day`, `Seal.last_position`, `Seal.signatures`, `Seal.witness_receipt`, `Second check.difference`, `Second check.inputs_digest`.

## State changes

**Hidden set**: new → in use → worn out → retired.

**Control test**: due → passed or failed; passed → overdue, which counts as failed.
