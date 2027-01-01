# Data model: Learning from Outcomes

Common fields are in `SD-05`. Retention: outcomes, lessons and contracts 7 years; agent working memory ends with the run.

| Entity | Key fields | Rules |
|---|---|---|
| **Outcome record** | `decision`, `believed`, `done`, `happened`, `versions`, `environment`, `state` | Facts after the decision are kept apart |
| **Lesson** (`DE-102`) | `claim`, `evidence[]`, `conditions`, `sample`, `tries`, `environment`, `state`, `promise`, `review_on` | Below the minimum sample it waits; never loosens |
| **Adaptation** | `value`, `start`, `bounds`, `signer`, `history[]` | At a bound it returns to `start` |
| **Agent contract** | `family`, `purpose`, `tools[]`, `data[]`, `budget`, `output`, `judge`, `ends_at` | The judge is not the agent; all required |
| **Agent run** | `contract`, `starter`, `budget`, `steps[]`, `result`, `score` | Rights are the smallest of contract, starter and envelope |

Constrained fields, each cited by the task that enforces it: `Adaptation.bounds`, `Adaptation.signer`, `Adaptation.start`, `Agent contract.budget`, `Agent contract.ends_at`, `Agent contract.family`, `Agent contract.judge`, `Agent contract.tools`, `Agent run.starter`, `Lesson.environment`, `Lesson.promise`, `Lesson.review_on`, `Lesson.sample`, `Lesson.tries`, `Outcome record.believed`, `Outcome record.environment`, `Outcome record.state`, `Outcome record.versions`.

## State changes

**Lesson**: proposed → waiting for sample → accepted → candidate in `ALG-EVOLVE` → effective → confirmed | withdrawn. Or refused.

**Agent run**: as drawn in §57.4 (`DG-48`).
