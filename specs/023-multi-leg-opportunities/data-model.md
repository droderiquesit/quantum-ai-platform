# Data model: Opportunities with Many Legs

Common fields are in `SD-05`. Retention: plans 7 years; edges 90 days with samples kept.

| Entity | Key fields | Rules |
|---|---|---|
| **Edge** (`DE-89`) | `from`, `to`, `price_by_size`, `costs{}`, `time`, `probability`, `proof`, `seen_at` | Past its age limit it is not returned; equal needs `proof` |
| **Plan** (`DE-90`) | `plan_id`, `legs[]`, `actions{}`, `expected_value`, `reserved_loss`, `leader`, `round` | An action for each partial state; reserve before start |
| **Leg** | `edge`, `size`, `place`, `deadline`, `state` | After its deadline the stored action runs |
| **Money need** (`DE-95`) | `venue`, `currency`, `amount`, `when`, `in_place` | In transit counts as zero |

Constrained fields, each cited by the task that enforces it: `Edge.costs`, `Edge.probability`, `Edge.proof`, `Edge.seen_at`, `Leg.deadline`, `Money need.in_place`, `Plan.actions`, `Plan.expected_value`, `Plan.leader`, `Plan.reserved_loss`, `Plan.round`.

## State changes

**Plan**: found → valued → refused | reserved → running → complete | exited by action → compared.

**Across regions**: offered → ready | no | silence (is no) → go → each alone → compared.
