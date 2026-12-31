# 36 — Quantum Architecture

Quantum computing as research only (`BP4-D13`): a classical baseline every
time, a simulated provider, and no claim that was not measured. The classical
methods are in [35](35-Mathematical-Intelligence.md), the experiment record in
[33](33-Scientific-Discovery.md), the verdicts in [100](100-Technology-Selection.md).

## 1. Verdict

- **Honest finding: no quantum computer has ever run a job for this platform,
  and the evidence says none should yet.** Every quantum result in the tree
  comes from a statevector simulator capped at 24 qubits, and the crate says
  itself that simulating the circuit costs more than solving the problem it
  encodes. The classical router enumerates exactly up to 22 variables, so the
  simulator can show something exact search cannot on instances of 23 and 24
  variables only [E]. The published benchmark (`R-28`) leaves "only very
  limited room" on real portfolio sizes. **DEFER hardware, PX.**
- **KEEP, P1: the discipline, which is structural and stronger than the brief
  asks.** The baseline is solved first and wins a tie (ADR 0006). The only
  usable answer is one re-scored classically. A provider is reached only
  through a gateway that never blocks. A winning quantum answer is still
  refused by pre-trade risk.
- **IMPROVE, P2: take the simulated arm out of the cycle in Version A.** With
  no provider configured the router runs classical only and records why; that
  path exists and is tested. Quantum runs become research jobs with a record.
- **Accepted ADR 0706 keeps the forecasting family, quantum research and
  accelerator substrates declined until a benefit note and a monthly ceiling
  exist.** This document designs nothing that goes around it.
- **Do not build** quantum machine learning, a second provider, an annealer
  account or accelerator simulation. And the brief's rule stands without
  exception: "Exclude cryptanalysis and attempts to weaken cryptographic
  protections."

## 2. What exists today

TESTED means a test exists; none was run here. Nothing is verified in production.

| Thing | Path | State | Note |
|---|---|---|---|
| Statevector simulator | `backend/crates/libs/qip-quantum/src/statevector.rs` | TESTED | `MAX_QUBITS` is 24 [V] |
| QAOA | `backend/crates/libs/qip-quantum/src/qaoa.rs` | TESTED | Its result is a candidate to be checked |
| Benchmark and validated solution | `backend/crates/libs/qip-quantum/src/benchmark.rs` | TESTED | The report's classical baseline is not optional; the sole constructor of a usable answer re-evaluates it classically |
| Three solvers, one trait | `backend/crates/libs/qip-quantum/src/solver.rs` | TESTED | Classical search, a quantum-inspired path-integral annealer on the same problem, and the hosted port |
| Provider port | `backend/crates/libs/qip-quantum/src/provider.rs` | TESTED | The hosted adapter refuses to return a result when the service says the backend is a simulator. No production code builds it [V] |
| Quantum gateway | `backend/crates/libs/qip-quantum/src/gateway.rs` | TESTED | The only production path to a provider: submit and poll |
| Compute router | `backend/crates/services/qip-optimization-engine/src/router.rs` | TESTED | `ComputeRouter::solve` always solves the baseline first; exact enumeration up to 22 variables [V]; a quantum answer is adopted only in a later cycle, re-scored, beyond the margin |
| Classical annealer | `backend/crates/libs/qip-numerics/src/anneal.rs` | TESTED | Simulated annealing on the same binary quadratic problem |
| Baseline suite | `backend/crates/tests/qip-acceptance/tests/arch_033_quantum_path.rs` | TESTED | `when_the_quantum_path_runs_the_classical_baseline_is_solved_first_on_the_same_problem`; `with_no_provider_configured_only_the_classical_baseline_runs_and_the_reason_is_recorded` |
| Pre-trade isolation | `backend/crates/tests/qip-acceptance/tests/quantum_pretrade.rs` | TESTED | `a_position_sized_from_a_winning_quantum_answer_is_still_refused_by_pre_trade_risk` |
| Provider boundary | `backend/crates/tests/qip-acceptance/tests/quantum_provider_boundary.rs` | TESTED | `no_production_code_calls_a_provider_except_the_gateway_and_the_simulated_only_solver` |
| Quantum-for-profit controls | `backend/crates/services/qip-quantum-profit/src/` | TESTED | Provider qualification, an asynchronous job lifecycle, a workload portfolio, experiment records for quantum machine learning and a post-quantum inventory. Unlinked [V] |
| Decision records | `docs/adr/` | DOCUMENTED | Accepted: 0006, 0134, 0150, 0190, 0275, 0704, 0705, 0706 |

Commands behind the [V] marks: `grep -n 'pub const MAX_QUBITS'` on the
simulator; `grep -n DEFAULT_EXACT_ENUMERATION_LIMIT` on the router;
`grep -rn 'HostedProvider' --include=*.rs backend/crates`, which outside the
crate and outside tests prints one doc comment;
`grep -rln 'qip-quantum-profit' --include=Cargo.toml backend`, which prints
the workspace manifest and the crate's own.

## 3. Design

```mermaid
flowchart TD
    W["Workload with a registered classical check"] --> B["Classical baseline solved first, same instance"]
    B --> S{"Beyond exact enumeration and inside the qubit ceiling?"}
    S -->|"no"| C1["Classical answer stands, reason recorded"]
    S -->|"yes"| Q["Simulated run through the gateway, off the cycle"]
    Q --> V["Answer re-scored classically"]
    V --> M{"Better than the baseline by more than the margin?"}
    M -->|"no"| C2["A tie or worse goes to classical"]
    M -->|"yes"| R["Candidate recorded, then replicated on new instances"]
    R --> E{"Entry test: four conditions, each quarter"}
    E -->|"any fails"| H["Hardware stays closed"]
    E -->|"all hold"| O["The owner decides one hardware run under a ceiling"]
```

**The entry test** of v14.0 section 56.3 is the only door to a real decision.

| Condition | Evidence the record must hold |
|---|---|
| It beats the best ordinary method on the same problem, with the same time and money; a tie goes to the ordinary method | Baseline and candidate values on one instance digest, with wall time and cost for both |
| The gain disappears when the quantum part is replaced by a meaningless one | An ablation run; a gain that survives it came from somewhere else (`F12`) |
| The gain in dollars is larger than the cost | Net value after job cost, queue delay and failure rate |
| It happens again on new data | Replication on instances not used before ([33](33-Scientific-Discovery.md)) |

**Isolation.** "Keep experimental quantum workloads isolated from critical
financial execution." Six boundaries, five of which exist.

| Boundary | Mechanism | Held by |
|---|---|---|
| Time | The arm is submit and poll; a pending job changes nothing and a late one is discarded | The gateway and the router |
| Authority | A quantum or quantum-inspired result is typed as an advisory candidate | `quantum_evidence.rs` |
| Risk | Position sizing from any solver passes the deterministic pre-trade check | `quantum_pretrade.rs` |
| Network and credential | One gateway identity alone may hold a connected provider, its token and its egress (accepted ADR 0275) | `arch_033_quantum_path.rs` |
| Knowledge | A quantum result cannot validate a hypothesis (accepted ADR 0705) | The decision record; promotion criteria in `quantum_promotion.rs` |
| Process, to add | In Version A the cycle configures no provider; quantum runs are research jobs of `svc.qnt.lab` | The no-provider path, already tested |

**What stays declined**, by accepted record.

| Record | What it holds | What reopens it |
|---|---|---|
| ADR 0150 | Solver scope is the portfolio problem and the bounded in-tree constraint solver; no other quantum family without a measured benefit | A measured benefit |
| ADR 0190 | The benefit gates stand; parked research families stay parked | The same |
| ADR 0704 | Four family rows stay declined | A benefit note naming the instance sizes |
| ADR 0705 | Kernel, reservoir and ensemble selection stay declined | An ADR |
| ADR 0706 | The forecasting family, quantum research and accelerator substrates stay declined | A committed note showing posed sizes above the exact-enumeration limit and at or below a provider's qubit ceiling; for a substrate, a measured need from a committed run and a monthly ceiling the owner holds |

v14.0 section 56.6 counts one real hardware job as done-when. That job waits
on the last row.

**Post-quantum cryptography is defence, not a quantum workload.** The
inventory in `pqc.rs` names long-lived secrets and signing keys with a
migration target; it claims no deployed scheme. It belongs to the security
documents and runs no quantum job.

| Version | What runs |
|---|---|
| A | The cycle solves classically with no provider configured. Simulator runs are research jobs started by hand, each a registered experiment with its baseline. No hosted provider, no spend. Tables wait on `OD-19` |
| B | The quantum-inspired solver competes each quarter as an ordinary solver on instances from real work. The entry test gives a recorded verdict each quarter |
| C | At most one hardware run, only if the entry test and the terms of ADR 0706 are met, through the one identity of ADR 0275 |

## 4. Contracts

There is no schema for quantum; its records live in `res`.

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.res.quantum-run-recorded.v1` | `svc.qnt.lab` | run id, experiment id, workload, instance digest and size, solver kind, provider kind (simulated or hardware), baseline value, candidate value, margin, verdict, cost, wall time | `svc.res.lab`, `svc.obs.audit`, `svc.acct.finops` |
| `evt.res.quantum-entry-test-decided.v1` | `svc.qnt.lab` | quarter, workload, the four condition results, decision, decided by | `svc.obs.audit`, `svc.ctl.command` |

| Path | Purpose | Level | Fields |
|---|---|---|---|
| `GET /v1/res/quantum-runs` | List runs with their baselines | L1 | workload, period, provider kind; rows |
| `POST /v1/res/quantum-runs` | Start a simulated run for a registered experiment | L2 | experiment id, workload, instance digest, solver kind; run id |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `res.quantum_run` | id, experiment_id, workload, instance_digest, variables, solver_kind, provider_kind, baseline_value, candidate_value, margin, verdict, cost, wall_ms, ran_at | `svc.qnt.lab` | internal |
| `res.quantum_entry_test` | id, quarter, workload, beats_baseline, ablation_passed, net_gain, replicated, decision, decided_by | `svc.qnt.lab` | internal |

The experiment and trial rows are [33](33-Scientific-Discovery.md)'s. No path
starts a hardware run: that is an owner act outside the interface.

## 5. Brief coverage

| Directive (brief section 15) | Decision | Where |
|---|---|---|
| "Require measured comparisons against optimized classical approaches." | KEEP: structural in the router and the benchmark type | Sections 2 and 3 |
| "Exclude cryptanalysis and attempts to weaken cryptographic protections." | KEEP as an absolute refusal at every level | Sections 1 and 6 |
| "Keep experimental quantum workloads isolated from critical financial execution." | KEEP five boundaries, ADD the sixth | Section 3 |

| Opportunity (brief section 15) | Decision | What measurement would change it |
|---|---|---|
| Hybrid quantum-classical computing | KEEP as the only form allowed: the classical router owns every run and the quantum arm supplies a candidate | None; it is the control, not a bet |
| Quantum machine learning | HOLD: declined by accepted ADR 0705 and ADR 0706 | An ADR with out-of-time calibration for the quantum model beside a strong classical model chosen without sight of the quantum result |
| Quantum-inspired optimization | KEEP as an ordinary solver with no special standing (v14.0 section 56.5) | It loses to the classical searches on instances from real work for four quarters: retire it |
| Portfolio optimization | KEEP classical; the quantum arm is HOLD (`R-28`) | The entry test, on an instance above 22 variables that classical search fails in its time budget |
| Business resource allocation | HOLD for quantum; integer programming first ([35](35-Mathematical-Intelligence.md)) | A posed instance from an owned business that the classical solver cannot close in time |
| Financial simulation | HOLD: sampling on one processor is not a measured bottleneck | A committed timing that shows simulation time limits a decision |
| Scheduling optimization | HOLD for quantum; the constraint solver and integer programming first | As for resource allocation |
| Quantum annealing | HOLD: the simulated annealer and the path-integral annealer in the tree are the baselines it must beat | The entry test |

The verdict column below quotes [100](100-Technology-Selection.md) unchanged.

| Compared (brief section 15) | Verdict | Why, and what is used instead |
|---|---|---|
| IBM Quantum | ASSESS | Only through the entry test of v14.0 section 56.3. Instead: the classical baseline (ADR 0006). The hosted port in the tree targets it and nothing builds it |
| Amazon Braket | HOLD | Needs an estate that does not exist |
| Azure Quantum | HOLD | The same |
| D-Wave | HOLD | The published benchmark leaves little room (`R-28`). Instead: a classical solver |
| PennyLane | HOLD | Quantum machine learning has no case here |
| Qiskit | ASSESS | Sandbox, only if the entry test authorizes a hardware run. Instead: `qip-quantum` |
| Cirq | HOLD | The same slot as the row above |
| Classical simulators | KEEP | The in-tree statevector simulator, in every version |
| GPU-accelerated alternatives | ASSESS | Listed in [100](100-Technology-Selection.md) as GPU alternatives: when a classical baseline is the measured bottleneck, and it is not. Instead: one processor |

## 6. Controls and authorization

| Action | Level | Control |
|---|---|---|
| Read runs, baselines and entry-test verdicts | L1 | None |
| Start a simulated run inside the processor ceiling | L2 | A registered experiment; the baseline first; a trial charged |
| Record a candidate as better than its baseline | L3 | Classical re-evaluation by the validator and replication on new instances |
| Let a quantum-informed candidate reach a paper decision | L4 | The promotion seam after a recorded simulation or paper trial (accepted ADR 0436); pre-trade checks still apply |
| Connect a hosted provider, mount its credential, open its egress or pay for a job | L5 | The owner, every time, under the terms of ADR 0706 and the one identity of ADR 0275 |
| Any work on breaking or weakening cryptography | Refused | No level authorizes it; no such workload is in the eligible portfolio |

- **Protected:** the baseline rule, the margin, the entry test and the
  provider boundary. Changing any is a change to an independent evaluation
  control.
- **Financial control:** the platform is paper trading; nothing here places a
  live order or moves money. A hardware minute is real money and is the
  owner's act. Every job cost is posted.
- **Data:** run records are internal. An instance built from confidential
  holdings never leaves the process in Version A, because no provider is
  connected.
- **Failure handling:** noise reported as benefit (`F12`): the margin, the
  ablation and replication. A stalled queue: the job is abandoned and its
  answer discarded. A circuit above 24 qubits: refused. A hosted backend that
  is a simulator: its result is refused as hardware evidence.

## 7. Cost and value

- **Drivers:** developer hours first. The two quantum crates hold 4,875 and
  1,643 lines of source [V] that must keep compiling and passing. Then
  simulator time. Hardware minutes last, and only by owner decision.
- **Unit of cost:** developer hours a quarter; dollars per hardware run. The
  price of a hardware minute is not in [112](112-Research-References.md) and
  is unknown here [U] (`Q-194`).
- **Value hypothesis [A]:** v14.0 section 56.1 calls this an option that is
  cheap to hold, not a source of income. On `R-28` the option is worth little
  for portfolio problems. Its present value is the baseline discipline, which
  [30](30-Advanced-AI.md) generalizes to every approach.
- **Stop condition:** four quarterly entry tests in a row that fail move the
  test to once a year and leave the hosted adapter switched off. No quantum family is
  added without the note ADR 0706 names. No spend occurs before `Q-192` and
  `Q-194` are answered.

## 8. Validation

Existing tests are in section 2. The design adds:

| Test | A mutation that must fail it |
|---|---|
| `a_quantum_run_without_a_baseline_on_the_same_instance_cannot_be_recorded` | Making the baseline value optional in the record |
| `a_gain_that_survives_a_meaningless_circuit_is_recorded_as_not_quantum` | Skipping the ablation run |
| `the_cycle_in_version_a_is_composed_with_no_quantum_provider` | Passing the simulated provider to the cycle's router |
| `a_workload_naming_a_cryptographic_target_is_refused_as_ineligible` | Adding such a workload to the portfolio |
| `an_entry_test_verdict_cannot_be_recorded_with_fewer_than_four_condition_results` | Defaulting a missing condition to passed |

| Measure | Threshold | Why |
|---|---|---|
| Quantum runs with a baseline on the same instance | 100% | ADR 0006 |
| Adopted answers re-scored classically | 100% | The validated-solution rule |
| Hardware spend before an owner decision | 0 | L5 |
| Entry-test verdicts recorded | One per quarter from Version B | v14.0 section 56.6 |

## 9. Risks and open questions

| Risk | Consequence | Mitigation |
|---|---|---|
| A simulated result is read as evidence about hardware | A false claim of benefit (`F12`) | The provider kind is on every record; simulated results are never hardware evidence |
| The quantum crates cost more to keep than they return | Hours taken from work that earns | The stop condition; `Q-193` |
| A vendor claim pulls spend forward | Money for no measured gain | The entry test; `R-28`; L5 for any paid minute |
| The exclusion is eroded by a "research" label | Reputational and legal harm | Refused at every level; a test on the eligible portfolio |

| Id | Question | Who answers | Blocks |
|---|---|---|---|
| Q-192 | Does a posed problem exist whose size lies above the exact-enumeration limit and inside a provider's qubit ceiling, as the note of ADR 0706 requires? | The engineer, by a committed note | Any hardware run; Phase 24 |
| Q-193 | How is `qip-quantum-profit` connected: folded into the linked path, or kept as a research library? The owner ruled out freezing or removing it | An ADR, with [106](106-Repository-Structure.md)'s owner | The crate count; Phase 24 |
| Q-194 | What does a hardware minute cost today and what free allowance exists? The figures in v14.0 section 56.4 have no reference row | The owner, from the provider's published terms | The monthly ceiling; Phase 24 |
| Q-195 | Is the simulated arm removed from the cycle in Version A, as recommended here? | The owner, on the engineer's recommendation | The Version A composition; Phase 1 |
