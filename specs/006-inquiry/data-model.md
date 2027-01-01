# Data model: Inquiry

Common fields are in `SD-05`. Retention: content of model calls 30 days; call records, questions and calculations 7 years; traces 13 months, 7 years when cited; tokens 30 days.

| Entity | Key fields | Rules |
|---|---|---|
| **Question** (`DE-12`) | `question_id`, `serves`, `origin`, `worth`, `budget`, `stop_rule`, `state`, `reason` | `serves` is required; rejected ones stay |
| **Research run** (`DE-13`) | `run_id`, `plan_digest`, `steps[]`, `checkpoint`, `limits{}`, `cost`, `complete` | The plan digest is set before any untrusted read |
| **Brief** | `run_id`, `claims[]`, `gaps[]`, `objection`, `cost` | Without an objection it says none was found and where it looked |
| **Model call** (`DE-14`) | `call_id`, `route`, `version`, `labels`, `reserved`, `used`, `digests{}`, `outcome` | Version is exact, never an alias |
| **Calculation record** (`DE-15`) | `calc_id`, `function`, `version`, `inputs[]`, `result`, `unit`, `second_result`, `tolerance` | Immutable; a money result for a decision of class D2 or above needs the second |
| **Tool token** (`DE-25`) | `run_id`, `tools[]`, `argument_classes`, `labels`, `expires_at` | At most one hour; a child's token is never wider |

Constrained fields, each cited by the task that enforces it: `Calculation record.inputs`, `Calculation record.second_result`, `Calculation record.tolerance`, `Calculation record.unit`, `Model call.labels`, `Model call.reserved`, `Model call.version`, `Question.reason`, `Question.serves`, `Question.state`, `Research run.checkpoint`, `Research run.complete`, `Research run.limits`, `Research run.plan_digest`, `Tool token.argument_classes`, `Tool token.expires_at`, `Tool token.labels`, `Tool token.tools`.

## State changes

**Question**: candidate → admitted → answered | retired; or candidate → rejected.

**Research run**: planned → running → complete | incomplete | failed. Incomplete may resume within its budget.
