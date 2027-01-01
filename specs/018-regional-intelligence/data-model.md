# Data model: Regional and Local Intelligence

Common fields are in `SD-05`. Retention: brains and envelopes 7 years; beliefs 13 months.

| Entity | Key fields | Rules |
|---|---|---|
| **Brain** (`DE-83`) | `brain_id`, `question`, `region`, `horizon`, `budget`, `owner`, `version`, `trust`, `stage`, `ends` | All attributes required; one leader for each question |
| **Envelope** (`DE-100`) | `region`, `sequence`, `grant`, `loss_budget`, `venues[]`, `strategies[]`, `issued_at`, `ends_at`, `signature` | Sequence only rises; environment is part of what is signed |
| **Regional belief** (`DE-82`) | `belief_id`, `subject`, `distribution`, `horizon`, `evidence[]`, `known_at`, `ends_at`, `author` | No end, no use |
| **Time reading** | `value`, `error`, `source` | Two readings closer than their errors have no order |
| **Coverage region** | `name`, `served_from`, `stage`, `languages[]` | Eleven (§53.2); `stage` is *designed*, *simulated* or *running*, a state of delivery and not of evidence |
| **Path reading** | `from`, `to`, `delay`, `loss`, `jitter`, `measured_at` | None means *not measured* |
| **Placement proposal** | `venue`, `gain`, `value`, `cost`, `legal_answer`, `state` | Every field is needed before review |

Constrained fields, each cited by the task that enforces it: `Brain.ends`, `Brain.trust`, `Brain.version`, `Envelope.issued_at`, `Envelope.loss_budget`, `Envelope.sequence`, `Envelope.signature`, `Regional belief.author`, `Regional belief.distribution`, `Regional belief.ends_at`, `Time reading.error`.

## State changes

**Envelope**: issued → full → half (over 1 hour) → hedges and reductions only (over 4 hours) → exit plan only (over 24 hours, or expired). A new envelope starts again at full only after reconciliation.

**Region**: connected ↔ alone → returning (comparing) → connected.
