# Data model: Research Laboratory

Common fields are in `SD-05`. Retention: experiments and quantum studies 10 years, challenges 7 years, simulations 7 years when cited, proposals 5 years.

| Entity | Key fields | Rules |
|---|---|---|
| **Experiment** (`DE-21`) | `experiment_id`, `hypothesis`, `refuting_observation`, `design{}`, `stop_rule`, `lock_digest`, `data_versions[]`, `code_version`, `result`, `replicates` | Locked fields never change; results are append-only |
| **Challenge** (`DE-18`) | `target`, `blind_view`, `objections[]`, `severity`, `vindicated_by`, `provider`, `disposition` | `provider` differs from the author's; no vote field exists |
| **Simulation run** (`DE-17`) | `run_id`, `model_version`, `inputs`, `seed`, `quantiles`, `drivers[]`, `label` | `label` is V0 to V3 and limits use |
| **Quantum study** (`DE-22`) | `problem`, `circuit`, `noise`, `classical_result`, `cost`, `instances`, `verdict` | `classical_result` and `cost` required; a simulated circuit cannot have the verdict advantage |
| **Capability proposal** (`DE-23`) | `unmet_decision`, `mechanisms[]`, `cost`, `trial_result`, `review_on` | Proposed for removal when `review_on` passes without a contribution; a person decides |

Constrained fields, each cited by the task that enforces it: `Capability proposal.mechanisms`, `Capability proposal.review_on`, `Challenge.blind_view`, `Challenge.provider`, `Challenge.severity`, `Challenge.vindicated_by`, `Experiment.code_version`, `Experiment.data_versions`, `Experiment.lock_digest`, `Experiment.refuting_observation`, `Experiment.replicates`, `Experiment.result`, `Experiment.stop_rule`, `Quantum study.classical_result`, `Quantum study.cost`, `Quantum study.instances`, `Quantum study.verdict`, `Simulation run.drivers`, `Simulation run.label`, `Simulation run.quantiles`, `Simulation run.seed`.

## State changes

**Experiment**: draft → locked → unlocked data → analyzed → replicated; any state → void, with a reason.

**Challenge**: requested → blind view → full view → recorded → vindicated.
