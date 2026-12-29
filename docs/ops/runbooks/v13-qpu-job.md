# v13: a stuck or cancelled QPU job

Companion to [the operator runbook](../RUNBOOK.md) and
[the incident playbooks](incidents.md). This page covers a QPU job that is
slow, stuck, timed out or cancelled.

## What it means

QPU work is an asynchronous research job: submit, poll, timeout, cancel, retry
with a cap, verify classically, and record quality, cost and latency. It never
blocks the reflex path, never sits in the decision core and never holds a
risk or capital decision open past its deadline. Job cost is posted to the
requesting strategy's subledger. A job whose expected value is below its cost
is not submitted, and no quantum result is used without the classical baseline
solved on the same problem; a tie goes to the classical solver.

## First actions

1. Find the job and the requesting strategy. Confirm whether it timed out,
   was cancelled or completed late, and confirm no cycle, reflex pass or risk
   decision waited on it.
2. Confirm the classical baseline or fallback produced the answer the cycle
   used. If any quantum candidate reached a decision without classical
   verification, stop its use and record a defect; candidates enter only as
   verified candidates or ensemble features.
3. Confirm the capped retry held. Do **not** raise the retry cap or resubmit
   in a loop. If the job must be retried, use one new bounded job with a
   recorded expected value above its cost.
4. Confirm the job cost posted to the requesting strategy's subledger, even
   for a failed or cancelled job. A missing posting is a Money Engine
   incident; do not treat the cost as zero.
5. Check the provider qualification record and benchmark protocol. Routing to
   hardware without a current qualification record is refused; a failed
   re-benchmark removes the provider, and a benchmark tie selects the
   classical solver.
6. Record the incident and run the v13 QPU timeout-and-cancel drill. Read the
   committed record in [`../game-days/README.md`](../game-days/README.md).

## Escalation

- **Quantum owner / on-call engineer:** immediately, for a stuck or cancelled
  QPU job.
- **Money Engine owner:** when the job cost is missing from a strategy
  subledger, or when a posting breaks reconciliation.
- **Risk owner:** when a job or its candidate affected a risk decision or a
  deadline; stop relying on that candidate until it is verified classically.
- **Owner:** to change a hardware provider or enable `v13_qpu_jobs`. The
  decision is recorded with a cost ceiling.

## Paper boundary

Nothing on this page opens a live order, moves real money or submits a
hardware job by itself. The switch `v13_qpu_jobs` is off by default, and the
paper-trading boundary is unchanged.
