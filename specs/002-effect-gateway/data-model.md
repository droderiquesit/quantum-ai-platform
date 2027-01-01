# Data model: Effect Gateway

Common fields are in `SD-05`. Retention: effects and receipts 7 years; probe results 2 years.

| Entity | Key fields | Rules |
|---|---|---|
| **Effect** (`DE-55`) | `effect_id`, `warrant_id`, `kind`, `parameters_digest`, `provider_key`, `state`, `intended_at` | One for each warrant. `kind` is a closed list without live finance |
| **Receipt** (part of `DE-55`) | `receipt_id`, `effect_id`, `outcome`, `provider_ref`, `provider_answer_digest`, `observed_at`, `supersedes` | `outcome` ∈ done, not-done, unknown. A later receipt never replaces an earlier one |
| **Adapter** | `kind`, `mode`, `credential_ref`, `lookup` | `mode` ∈ stand-in, draft, real. Irreversible kinds need `lookup` |
| **Contact record** | `person_ref`, `last_contact`, `purpose`, `do_not_contact` | `do_not_contact` is never cleared by software |
| **Probe result** | `environment`, `looked_for`, `found[]`, `ran_at` | Five things looked for every time; a partial probe is a failure |

Constrained fields, each cited by the task that enforces it: `Adapter.credential_ref`, `Adapter.lookup`, `Adapter.mode`, `Contact record.do_not_contact`, `Effect.kind`, `Effect.parameters_digest`, `Effect.provider_key`, `Effect.state`, `Probe result.found`, `Probe result.looked_for`, `Probe result.ran_at`, `Receipt.observed_at`, `Receipt.outcome`, `Receipt.provider_ref`, `Receipt.supersedes`.

## State changes

**Effect**: intended → sent → done | not-done | unknown; unknown → done | not-done by the reconciler or by the owner with evidence. Done and not-done are final; a provider reversal adds a receipt.

**Order of checks**: known kind → signature → halt state → expiry → parameters → not consumed or revoked → quota and contact history → consume and record intent → act.
