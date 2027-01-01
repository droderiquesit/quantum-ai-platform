# Data model: Company Acquisition

Common fields are in `SD-05`. Retention: deals, valuations and structures 7 years; documents as each agreement says; parties 7 years; listings outside the mandate 1 year.

| Entity | Key fields | Rules |
|---|---|---|
| **Deal** (`DE-34`) | `deal_id`, `stage`, `evidence_for_stage[]`, `ceiling_ref`, `walk_away[]`, `reason` | A stage needs its evidence; versioned |
| **Earnings line** | `label`, `claimed`, `accepted`, `grade`, `document` | `accepted` is zero without `document` |
| **Valuation** (`DE-35`) | `evidence_version`, `cases{}`, `methods[]`, `ceiling`, `binding_limit`, `next_limit`, `second_result` | Immutable; equal to `second_result` to the dollar |
| **Structure** (`DE-36`) | `sources[]`, `uses[]`, `coverage{}`, `guarantees[]`, `balloon` | Sources equal uses to the cent; `guarantees` is stated even when empty |
| **Document and finding** (`DE-37`) | `deal_id`, `digest`, `page`, `amount`, `severity`, `state`, `adviser` | Readable only inside its deal; a finding needs a page |
| **Counterparty** (`DE-43`) | `roles[]`, `facts[]`, `screened_at`, `match`, `contact_history[]` | Each fact has a source and date; an unresolved `match` blocks proposals |

Constrained fields, each cited by the task that enforces it: `Counterparty.contact_history`, `Counterparty.facts`, `Counterparty.match`, `Counterparty.screened_at`, `Deal.ceiling_ref`, `Deal.evidence_for_stage`, `Deal.reason`, `Deal.stage`, `Deal.walk_away`, `Document and finding.adviser`, `Document and finding.deal_id`, `Document and finding.page`, `Earnings line.accepted`, `Earnings line.document`, `Structure.balloon`, `Structure.coverage`, `Structure.guarantees`, `Structure.sources`, `Valuation.binding_limit`, `Valuation.evidence_version`, `Valuation.second_result`.

## State changes

**Deal**: candidate → qualified → briefed → researched → structured → offered → diligence → financed → closed | passed. Each step back is allowed; each step forward needs evidence.

**Finding**: open → explained | mitigated | accepted | fatal.
