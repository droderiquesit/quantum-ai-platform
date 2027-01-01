# Data model: Environments and Independent Execution Control

Common fields are in `SD-05`. Retention: orders, permits and positions 7 years; legal answers permanently.

| Entity | Key fields | Rules |
|---|---|---|
| **Environment** (`DE-103`) | `kind`, `label`, `identities[]`, `stores[]` | One of seven; required on every record |
| **Permit** (`DE-87`) | `permit_id`, `order_digest`, `checks[]`, `expires_at`, `environment`, `state` | Used once; `environment` is never production in this feature |
| **Order record** (`DE-88`) | `number`, `permit_id`, `state`, `messages[]`, `fills[]`, `environment` | One number for life; *unknown* counts as filled |
| **Position view** (`DE-94`) | `account`, `instrument`, `source`, `quantity`, `settles_at`, `as_of` | Four sources, never merged |
| **Eligibility answer** (`DE-101`) | `activity`, `product`, `venue`, `person`, `entity`, `place`, `answer`, `adviser`, `signer`, `signature`, `ends_at` | Missing or ended means no |

Constrained fields, each cited by the task that enforces it: `Eligibility answer.adviser`, `Eligibility answer.answer`, `Eligibility answer.ends_at`, `Eligibility answer.place`, `Eligibility answer.signature`, `Eligibility answer.signer`, `Environment.kind`, `Environment.label`, `Order record.fills`, `Order record.number`, `Order record.state`, `Permit.environment`, `Permit.expires_at`, `Permit.order_digest`, `Permit.state`, `Position view.quantity`, `Position view.settles_at`, `Position view.source`.

## State changes

**Order**: new → permitted → journaled → sent (and *unknown* until the venue answers) → open → part filled → filled | cancelled | refused. *Unknown* ends in any true state.

**Account**: open → difference found → no new positions → explained → open.

**Activity**: off. No other state can be recorded.
