# Data model: Competing Models and Collective Judgment

Common fields are in `SD-05`. Retention: answers, scores and weights for 7 years.

| Entity | Key fields | Rules |
|---|---|---|
| **Round** | `round_id`, `question`, `settlement_rule`, `deadline`, `state` | No round without a rule |
| **Answer** (`DE-84`) | `round_id`, `rival`, `digest`, `sealed_at`, `distribution`, `revision` | Distribution is stored only when all digests are in, or the deadline passed |
| **Score** | `answer`, `outcome`, `value`, `computed_at`, `replaces` | New scores never delete old ones |
| **Weight** | `rival`, `kind`, `share`, `effective_opinions`, `basis` | Shares of copies add up to one member's share |

Constrained fields, each cited by the task that enforces it: `Answer.digest`, `Answer.revision`, `Answer.sealed_at`, `Round.settlement_rule`, `Score.outcome`, `Score.replaces`, `Weight.basis`, `Weight.effective_opinions`, `Weight.share`.

## State changes

**Round**: open → sealed → objections → final → settled → corrected.
