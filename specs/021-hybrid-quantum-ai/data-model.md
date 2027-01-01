# Data model: One Laboratory for AI and Quantum Methods

Common fields are in `SD-05`. Retention: problems, runs and verdicts permanently.

| Entity | Key fields | Rules |
|---|---|---|
| **Problem** | `digest`, `goal`, `limits`, `data_version`, `budget`, `deadline` | The digest covers everything a method may see |
| **Run** (`DE-86`) | `problem`, `method`, `computation`, `versions`, `settings`, `repeats`, `seed`, `cost`, `result`, `imitates` | `computation` is one of four; missing conditions refuse the record |
| **Verdict** | `problems[]`, `baseline`, `total_costs`, `repeated_by`, `rule_fixed_at`, `result` | `repeated_by` is not the author; equal means classical |
| **Method record** | `kind`, `method`, `wins`, `ties`, `losses`, `reasons[]` | Losses are kept |

Constrained fields, each cited by the task that enforces it: `Method record.losses`, `Method record.reasons`, `Problem.budget`, `Problem.deadline`, `Problem.digest`, `Run.computation`, `Run.imitates`, `Run.repeats`, `Run.seed`, `Run.settings`, `Run.versions`, `Verdict.repeated_by`, `Verdict.rule_fixed_at`, `Verdict.total_costs`.

## State changes

**Run**: planned → running → finished | not finished | refused.

**Verdict**: proposed → repeated → confirmed | withdrawn.
