# 33 — Scientific Discovery

How a claim becomes a tested claim: hypotheses, experiments, the trial ledger
and the contract for a Python research sandbox. The loop these feed is
[32](32-Continuous-Learning.md); causal claims and refutation runs are in
[09](09-Causal-Intelligence.md); the methods are in
[35](35-Mathematical-Intelligence.md) and strategy tests in [38](38-Backtesting.md).

## 1. Verdict

- **Honest finding: the discipline exists and the record does not.** The tree
  already counts trials per strategy family for life, refuses a falsifier
  evaluated on data knowable before the claim, recomputes a deflated statistic
  instead of trusting a submitted one, and keeps null results. These are
  spread over the nine crates of section 2 with four representations of a
  hypothesis, cover market strategies only, and nothing ties a run to a plan
  written before the data was read. After the testing gate nothing is built:
  the kernel's own module says of itself that it "does not promote a
  surviving hypothesis" [V]. **CONSOLIDATE, P1.**
- **ADD, P1: one experiment record, registered before the run.** Measure,
  baseline, sample rule, stopping rule and data cut-off are fixed first; the
  trial is charged before the result is read; the conclusion is appended.
- **ADD, P1: independent replication.** No type in the tree records one. A
  supported result is usable only after a second run on later data.
- **RESEARCH, P2: a Python research sandbox** (`BP4-D09`). A recommendation
  the owner must decide (`OD-17`), because it contradicts accepted ADR 0001
  and the standing "everything in Rust" half of ADR 0011. Section 3 gives the
  contract it would have to meet. Refused, the libraries of
  [35](35-Mathematical-Intelligence.md) are simply not used.
- **Do not build** an experiment-tracking server, a feature platform, or an
  unmetered hypothesis generator. Trials are the scarce resource: a generator
  that proposes faster than the ledger can afford produces false discoveries,
  not knowledge. **DEFER, PX.**

## 2. What exists today

TESTED means a test exists; none was run for this review. Nothing here is
verified in production.

| Thing | Path | State | Note |
|---|---|---|---|
| Hypothesis type | `backend/crates/services/qip-reasoning-engine/src/hypothesis.rs` | TESTED | Must state claim, mechanism, horizon, evidence and a falsifier; a stated confidence that departs from the arithmetic over its evidence is rejected, not corrected |
| Research registry | `backend/crates/libs/qip-agents/src/research.rs` | TESTED | Verdicts open, null and supported, each kept as a numbered version; a proposal is screened against recorded nulls before an experiment is scheduled |
| Trial ledger | `backend/crates/services/qip-lifecycle/src/trials.rs` | TESTED | Lifetime count per strategy family, hash-chained, only rises; an unopened family is refused, not counted as zero; 500 trials per family per quarter by default [V]; durable when opened on a store |
| Overfitting corrections | `backend/crates/libs/qip-numerics/src/validation.rs` | TESTED | `DeflatedSharpe`, `PurgedSplit`, `WalkForward`, `assess_overfitting` |
| Gates that recompute | `backend/crates/services/qip-lifecycle/src/gates.rs` | TESTED | One failing check fails the gate; the statistic is re-derived from the return series |
| Falsification at LEARN | `backend/crates/runtime/qip-kernel/src/falsification.rs` | TESTED | The falsifier is the claim's own mirror, evaluated once per cycle and charged to the family's trial budget; refutations are registered. Promotion of a survivor is not built [V] |
| Held-out rule | `backend/crates/services/qip-world-model/src/falsification.rs` | TESTED | `a_record_knowable_before_the_hypothesis_was_formed_is_refused_as_in_sample` |
| Experiment pack | `backend/crates/libs/qip-contracts/src/expansion.rs` | TESTED | `ExperimentPack`: hypothesis, dataset digest, sample count, improvement on data not fitted on, findings, proposal; refused without a digest |
| Gap signals | `backend/crates/services/qip-expansion/src/gap.rs` | TESTED | Seven triggers and nine gap classes, with no default class |
| Evidence records | `backend/crates/libs/qip-evidence/src/` | TESTED | Evidence, its fabric and signatures |

Searched and not found [V]:

- A replication record. `grep -rnE 'pub struct Replication' --include=*.rs backend/crates`
  prints nothing.
- A `research/` directory: `ls research` reports none.
- A Python dependency manifest or lockfile: `git ls-files` filtered for
  requirements, project and lock files prints nothing.

Python itself is present: `git ls-files '*.py'` lists 23 files, none under
`backend/` [V]. They are hooks, repository scripts, a scraper under
`scripts/scraper/` and this set's own tool. The owner's question is therefore
not whether any Python exists, but whether research code with third-party
scientific libraries may.

## 3. Design

```mermaid
flowchart TD
    G["Gap, surprise or a person's question"] --> H["Hypothesis registered with its falsifier"]
    H --> S{"Matches a recorded null?"}
    S -->|"yes"| N["Earlier result shown, no experiment"]
    S -->|"no"| P["Experiment registered: measure, baseline, sample rule, stopping rule, data cut-off"]
    P --> C{"Trial budget left for the family?"}
    C -->|"no"| R["Refused, nothing charged"]
    C -->|"yes"| X["Run: in-tree, or in the sandbox"]
    X --> E["Evidence files with digests"]
    E --> V["Compared with the baseline, deflated by lifetime trials"]
    V --> I["Replication by a second runner on later data"]
    I --> K["Conclusion kept: supported, null or inconclusive"]
    K --> L["Supported only: a candidate for the learning loop"]
```

**Seven rules of an experiment.** Each closes one way a result flatters itself.

| Rule | What it prevents | Held by |
|---|---|---|
| Registered before the run | A measure or stopping point chosen after seeing the answer | The experiment record's registration instant precedes its data cut-off |
| Every run is a trial | A sweep split into small runs to shrink the correction | The existing ledger: charge first, lifetime count, quarterly budget |
| A baseline every time | A method that beats nothing it was compared with | The simplest method on the same data, named at registration (ADR 0006's discipline, generalized) |
| Data by digest and knowable instant | A result nobody can recompute; look-ahead (`F07`) | The partition manifest of [23](23-Data-Architecture.md) is cited by content hash; nothing knowable after the cut-off is read |
| Negative results are kept | Paying for the same null twice | The research registry; a null is a version, never an overwrite |
| Replication before use | One lucky sample | A second run, another runner and seed, on a later slice |
| A result is evidence, never code | Research code on a decision path | Output is files read by `svc.res.lab`; an adopted method is implemented in-tree or admitted under ADR 0109 |

**Families beyond strategies.** The ledger counts per strategy family. The
same count is needed wherever many variants are tried against one outcome:
forecasting methods per target, screening rules per deal type, prompt or
route variants per task class ([31](31-Model-Routing.md)). What a family is
for these is `Q-182`; until it is answered such runs are recorded as
exploratory and cannot support a decision.

**Hypothesis generation, bounded.** Three sources: a gap signal, a person,
and a model asked to propose. All three register through the same door, are
screened against recorded nulls, and cost a trial when run. A generated
hypothesis without a falsifier is refused, as the type already requires.

**The sandbox contract** (`svc.res.sandbox`, only if `OD-17` is accepted).

| Term | Rule | Why |
|---|---|---|
| Place | `research/` at the repository root, with its own lockfile pinned by hash. Nothing under `backend/` reads it and no workspace build depends on it | The money core stays one language and one dependency policy |
| Credentials | None: no secret mount, no cloud identity, no token in the environment | A research library is the likeliest place for a compromised package (`R-24`, `F61`) |
| Network | None while running. Packages are installed beforehand, from the lockfile, as a separate reviewed step | Nothing read can leave; nothing unreviewed can arrive |
| Inputs | Read-only dataset partitions named by content hash. Public and internal classes; confidential only by the owner, per dataset; personal and secret never | Classification follows the data ([24](24-Data-Governance.md)) |
| Outputs | Evidence files only: a result manifest, tables and figures, each with a digest. No executable artefact is loaded by the runtime | Evidence in, never behaviour |
| Manifest | Code commit, lockfile digest, dataset digests, seed, package versions, processor time | A second run must reproduce the figures within a stated tolerance |
| Trial | Charged before the run starts | The sandbox is where sweeps are cheapest and so most tempting |
| Ceiling | Processor time per run and per month | A budget stops work ([93](93-FinOps.md)) |

The superseding ADR has to state four things the rules do not have today: the
scope (research only), how a Python package is admitted (the allow-list of
ADR 0109 covers crates and no rule names Python), the isolation above, and
what would make the decision wrong.

| Version | What runs |
|---|---|
| A | In-tree experiments in Rust, with the record and the replication rule. Tables are designed and wait on `OD-19`; until then the records are journal entries. If `OD-17` is accepted: the sandbox on one machine, run by hand |
| B | Scheduled sandbox runs; replication by a second runner; dataset partitions in the object store |
| C | Experiments shared across owned companies under classification rules |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.res.hypothesis-registered.v1` | `svc.res.lab` | hypothesis id, family, statement, falsifier, source (gap, person, generator), screening result | `svc.know.memory`, `svc.obs.audit` |
| `evt.res.experiment-registered.v1` | `svc.res.lab` | experiment id, hypothesis id, primary measure, baseline, sample rule, stopping rule, data cut-off, trial sequence | `svc.obs.audit`, `svc.risk.challenge` |
| `evt.res.experiment-concluded.v1` | `svc.res.lab` | experiment id, verdict, effect and interval, baseline result, lifetime trials, evidence digests, replication id | `svc.ai.evals`, `svc.know.memory`, `svc.fin.strategies` |
| `evt.res.sandbox-run-completed.v1` | `svc.res.sandbox` | run id, experiment id, code commit, lockfile digest, dataset digests, seed, exit status, manifest digest, processor time | `svc.res.lab`, `svc.acct.finops` |

| Path | Purpose | Level | Fields |
|---|---|---|---|
| `POST /v1/res/hypotheses` | Register a hypothesis and return its screening | L2 | statement, mechanism, falsifier, family; id, screening result |
| `GET /v1/res/hypotheses` | List hypotheses with current verdicts, nulls included | L1 | family, verdict; rows with verdict versions |
| `POST /v1/res/experiments` | Register an experiment and charge its trial | L2 | hypothesis id, measure, baseline, sample rule, stopping rule, cut-off; id, trial sequence |
| `POST /v1/res/experiments/{id}/conclusion` | Append the conclusion with its evidence | L2 | verdict, effect, interval, evidence digests, replication of; the row |
| `GET /v1/res/trials` | Read the trial ledger | L1 | family, quarter; lifetime and quarter counts, budget, chain status |
| `POST /v1/res/sandbox-runs` | Start a sandbox run for a registered experiment | L2 | experiment id, code commit, dataset digests, seed, ceiling; run id |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `res.hypothesis` | id, family, statement, mechanism, falsifier, source, formed_at, verdict, verdict_version | `svc.res.lab` | internal |
| `res.experiment` | id, hypothesis_id, primary_measure, baseline, sample_rule, stopping_rule, data_cutoff, registered_at, verdict, effect, interval_low, interval_high, replication_of | `svc.res.lab` | internal |
| `res.trial` | family, sequence, experiment_id, charged_at, lifetime_after, quarter, quarter_count, previous_hash, hash | `svc.res.lab` | internal |
| `res.sandbox_run` | id, experiment_id, code_commit, lockfile_digest, dataset_digests, seed, processor_seconds, exit_status, manifest_digest | `svc.res.sandbox` | internal |

Dataset versions are not redeclared: the dataset and partition manifest tables
belong to [23](23-Data-Architecture.md). The refutation run belongs to
[09](09-Causal-Intelligence.md). An experiment row takes the class of its
most restricted input when that is above internal.

## 5. Brief coverage

| Capability (brief section 13) | Decision | Where |
|---|---|---|
| Automated hypothesis generation | IMPROVE, bounded: gaps, people and a model propose through one door; each proposal is screened and each run charged | Section 3 |
| Experiment design | ADD: registration before the run fixes measure, baseline, sample and stopping rule | Sections 3 and 4 |
| Experiment tracking | CONSOLIDATE into the experiment record and the trial ledger. No tracking server; the doc-100 verdict on MLflow is quoted in [30](30-Advanced-AI.md) | Section 4 |
| Reproducible research | KEEP in-tree determinism; ADD the manifest for sandbox runs | Section 3 |
| Dataset versioning | KEEP by citation: the partition manifest's content hash | [23](23-Data-Architecture.md) |
| Negative result retention | KEEP: the research registry versions every verdict and screens repeats | Section 2 |
| Champion/challenger testing | IMPROVE | [82](82-Model-Evolution.md) |
| Independent replication | ADD: nothing in the tree records one | Section 3 |
| Concept drift detection | IMPROVE | [32](32-Continuous-Learning.md) |
| Catastrophic forgetting prevention | ADD | [32](32-Continuous-Learning.md) |
| Model degradation detection | IMPROVE | [32](32-Continuous-Learning.md), [82](82-Model-Evolution.md) |

The lifecycle and the sources of learning are covered in
[32](32-Continuous-Learning.md).

## 6. Controls and authorization

| Action | Level | Control |
|---|---|---|
| Read hypotheses, experiments and the ledger | L1 | The reader's own data class |
| Register a hypothesis or an experiment; run inside the trial and processor budgets | L2 | Screening, charge before run, ceiling |
| Record a verdict of supported | L3 | Valid only with a replication by another runner; verified by `svc.risk.challenge`, not by the proposer |
| Lower a family's trial budget | L3 | Reversible; recorded |
| Admit a package to the sandbox lockfile | L4 | Independent authorizer; hash pinned; the review is the change |
| Raise a trial budget, change a deflation rule or a replication rule | L5 | A change to an independent evaluation control: the owner, every time |
| Give the sandbox a confidential dataset | L5 | The owner, per dataset |

- **Protected:** the trial count, which has no decrement; the baseline rule;
  the replication rule. A runner cannot clear its own result.
- **Financial control:** no experiment places an order, posts an entry or
  moves money. The platform stays paper trading, and a supported result
  changes nothing until it passes [32](32-Continuous-Learning.md)'s
  authorization step.
- **Failure handling:** a run that fails leaves its trial charged and a
  conclusion of inconclusive. A manifest that does not reproduce is
  inconclusive, never supported. A broken ledger chain stops new charges.

## 7. Cost and value

- **Drivers:** processor time, the owner's review minutes, and trials. A
  trial is a cost even when the processor is free, because each one lowers
  what the next result is worth.
- **Unit of cost:** dollars and trials per concluded experiment, and trials
  per supported result that later replicated.
- **Value hypothesis [A]:** screening against nulls and requiring replication
  removes more false discoveries than any new method adds true ones. It is
  measurable: the share of supported results that survive replication.
- **Sandbox cost [U]:** no price is known. It is one more toolchain to patch
  and one more supply chain to watch, paid in the single developer's hours.
- **Stop condition:** if no sandbox result has changed a decision within two
  quarters of first use, the lockfile is frozen and no package is added. If
  fewer than half of supported results replicate, generation stops until the
  registration rules are tightened.

## 8. Validation

Existing tests are named in section 2. The design adds:

| Test | A mutation that must fail it |
|---|---|
| `an_experiment_registered_after_its_data_cut_off_cannot_be_concluded` | Comparing the two instants the wrong way round |
| `a_run_is_charged_to_its_family_before_its_result_can_be_read` | Charging on conclusion instead of on start |
| `a_supported_verdict_without_a_replication_by_another_runner_is_refused` | Accepting a replication whose runner equals the original's |
| `a_null_verdict_is_never_overwritten_by_a_later_version` | Replacing the registry entry instead of appending |
| `a_sandbox_run_with_a_network_route_or_a_credential_is_refused_at_start` | Dropping either pre-flight check |
| `a_manifest_that_does_not_reproduce_is_recorded_as_inconclusive` | Widening the tolerance to always pass |
| `nothing_under_backend_reads_a_path_under_research` | Adding one such read |

| Measure | Threshold | Why |
|---|---|---|
| Concluded experiments registered before their cut-off | 100% | Anything else is a story told afterwards |
| Supported results with a replication before first use | 100% | The rule has no partial form |
| Supported results that replicate | Baseline first; below 50% stops generation [A] | The rate of false discovery, measured |
| Null verdicts retained | The count never falls | Negative results are the cheap half of knowledge |
| Ledger chain verification on open | Passes, or charging stops | A count that can be lowered is not a count |

## 9. Risks and open questions

| Risk | Consequence | Mitigation |
|---|---|---|
| Trials outside the ledger (a notebook, a sweep run by hand) | Understated correction, overstated results (`F02`) | Only registered runs can be cited; the sandbox charges at start |
| The sandbox becomes a second runtime | Research code reaches a decision | Evidence files only; the acceptance test above; no import from `backend/` |
| A compromised Python package (`R-24`, `F61`) | Data read by hostile code | No network and no credentials while running; hash-pinned lockfile |
| Replication is a formality for one developer | False confidence | Later data and a different seed at minimum; `Q-183` |
| Generated hypotheses exhaust the budget | Real questions cannot be tested | Per-source share of the quarterly budget |

| Id | Question | Who answers | Blocks |
|---|---|---|---|
| Q-181 | If `OD-17` is accepted, where does the sandbox run in Version A, and who patches its interpreter and lockfile? | The owner | The sandbox; Phase 9 |
| Q-182 | What is a family for forecasts, deal screens and route variants, so that a lifetime trial count means something outside strategies? | The engineer, by an ADR | Experiments beyond strategies; Phase 9 |
| Q-183 | What counts as independent replication with one developer: another runner, a later slice, or both? | The owner, on [85](85-Independent-Challenge.md)'s rules | The supported verdict; Phase 9 |
| Q-184 | Which rule admits a Python package, and who reviews it? | The ADR that follows `OD-17` | Every library in [35](35-Mathematical-Intelligence.md); Phase 9 |
