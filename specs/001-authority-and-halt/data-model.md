# Data model: Authority and Halt

Common fields are in `SD-05`. Retention: authority records 7 years, rules, limits and halt history permanently (Appendix C).

| Entity | Key fields | Rules |
|---|---|---|
| **Proposal** (`DE-47`) | `proposal_id`, `effect_type`, `parameters`, `digest`, `purpose_ref`, `baseline`, `amount_at_risk {currency, minor}`, `reversibility`, `counterparty_ref`, `created_by`, `expires_at`, `state` | Immutable after submission. Digest covers every field a person sees. No level or class field from the proposer |
| **Policy decision** | `decision_id`, `proposal_digest`, `answer`, `level`, `class`, `rule_id`, `rule_version`, `missing[]` | `answer` ∈ allow, deny, needs-person |
| **Risk decision** (`DE-48`) | `decision_id`, `proposal_digest`, `results[] {limit_id, version, value, threshold, input_ref, input_age, outcome}` | One result for each applicable limit. A missing input gives breach |
| **Limit** (`DE-51`) | `limit_id`, `scope`, `value` or *unset*, `unit`, `source` (owner, design, contract), `version`, `effective_from`, `expires_at`, `author`, `reason`, `prior_version` | *Unset* is a value of its own, not zero |
| **Reservation** (`DE-53`) | `reservation_id`, `against` (limit or budget), `amount`, `state`, `expires_at` | held → spent, released or expired. Never back to held |
| **Budget** | `budget_id`, `parent`, `period`, `limit`, `reserved`, `spent` | reserved + spent ≤ limit at every level |
| **Approval** (`DE-49`) | `approval_id`, `proposal_digest`, `person`, `role`, `credential`, `assertion_digest`, `at`, `conditions` | Append-only. Built only from a verified assertion |
| **Envelope** | `envelope_id`, `purpose`, `payee_classes`, `per_item_cap`, `total_cap`, `effect_types`, `expires_at`, `remaining` | At most 12 months. Narrow only |
| **Warrant** (`DE-50`) | fields of blueprint §45.6 | Signed. Single use |
| **Halt** (`DE-52`) | `level` 0–4, `sequence`, `since`, `set_by`, `cause`, `technical`, `acknowledgments[]`, `release_approval` | One current row, all changes kept. Sequence only rises |
| **Objective set** (`DE-54`) | `version`, `text`, `parameters`, `digest`, `signers`, `amendment_steps[]` | No software writer |
| **Standing authorization** | `authorization_id`, `kind`, `targets[]`, `content_digest`, `rate`, `expires_at`, `approval_ref` | `kind` is notice, return or standard change; never money, and never a message to an outsider |

Constrained fields, each cited by the task that enforces it: `Approval.assertion_digest`, `Approval.role`, `Budget.limit`, `Budget.parent`, `Budget.reserved`, `Budget.spent`, `Cargo.lock`, `Envelope.effect_types`, `Envelope.expires_at`, `Envelope.per_item_cap`, `Envelope.remaining`, `Envelope.total_cap`, `Halt.acknowledgments`, `Halt.level`, `Halt.release_approval`, `Halt.sequence`, `Halt.technical`, `Limit.author`, `Limit.effective_from`, `Limit.prior_version`, `Limit.source`, `Limit.value`, `Objective set.amendment_steps`, `Objective set.digest`, `Objective set.signers`, `Policy decision.answer`, `Policy decision.missing`, `Policy decision.rule_version`, `Proposal.amount_at_risk`, `Proposal.baseline`, `Proposal.digest`, `Proposal.state`, `Reservation.expires_at`, `Reservation.state`, `Risk decision.results`, `Warrant.state`, `Standing authorization.content_digest`, `Standing authorization.rate`, `Standing authorization.targets`.

## State changes

**Proposal**: draft → submitted → denied | needs-person | allowed → approved → warranted → consumed | expired. Any change of parameters is a new proposal.

**Warrant**: issued → consumed | expired | revoked | void; issued ↔ suspended while `H2` or above holds. Consumed is final.

**Halt**: raising sets the higher of the two levels. Lowering:

| From | To | By | Needs |
|---|---|---|---|
| `H1` | `H0` | Owner; or automatically | Automatically only if the cause was technical, cleared and re-tested |
| `H2` | `H1`, `H0` | Owner | Approval on the console |
| `H3` | lower | Owner | The same, after the integrity review |
| `H4` | lower | Owner | Approval on the console |
| `H4` | `H2` | Registered successor | Approval on the console, on day 30 or later, 72 hours after the request, with no answer from the owner |

**Limit change**: proposed → in force at once if tighter; otherwise → waiting 24 h → second confirmation → in force. The old value governs until then.
