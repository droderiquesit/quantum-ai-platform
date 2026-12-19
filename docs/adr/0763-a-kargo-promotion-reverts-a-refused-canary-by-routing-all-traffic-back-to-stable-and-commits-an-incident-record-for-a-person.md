# ADR 0763: A Kargo promotion reverts a refused canary by routing all traffic back to stable, and commits an incident record for a person

- **Status**: **Proposed** 2026-12-19, for the owner. It adds no controller,
  no dependency and no billed resource, and amends no accepted record: ADR 0452
  decision 4 said an automatic revert "needs its own record", and this is that
  record.
- **Date**: 2026-12-19
- **Row**: R12-CICD-9115 — "automatic revert on an SLO-gate refusal", with the
  2026-11-29 owner ruling (`owner-decisions-2026-11-29.md:268`) that decides the
  design.
- **Builds on**: ADR 0452 decision 4 (rollback is one action and a person's;
  the gate is a fail-closed PostSync hook with a 600 s soak) and ADR 0121 (each
  process pushes its own series to Cloud Monitoring, which is what the gate
  reads), ADR 0504 (the release-standing check refuses a spent budget).

## Context

ADR 0452 writes a canary at `canaryPercent` of qip-api's requests and holds it
with `envs/<env>/slo-gate.yaml`, which soaks 600 s and fails the sync unless the
canary's own series show at least one request at availability of at least
0.99. A refused gate fails Argo CD's sync, so it fails the promotion's
`argocd-update`, so the promotion is marked failed. And then nothing happens:
the canary stays at its share of requests until a person reads the failure and
promotes the previous freight. That was deliberate in 0452 ("no controller and
no agent moves traffic on its own") and is the gap R12-CICD-9115 names:
`aiops::release_gate` and `Platform::release_decision` exist, nothing acts on a
refusal, and a refused canary keeps serving a tenth of production until
somebody notices.

## Decision

1. **The revert is steps of the promotion task, not a controller.** After the
   `argocd-update` that waits on the sync, `kargo/base/promotiontask.yaml` has
   seven steps that run only when the promotion has failed (Kargo's
   `failure()` condition) and only when the canary was both written
   (`api_canary` succeeded) and pushed (`push` succeeded). A promotion that
   failed before writing a canary, or before pushing it, reverts nothing,
   because there is nothing in the default branch to revert.
2. **What counts as a refusal is what already fails the sync.** The gate
   refuses on a missing series, a canary that served no request, an
   availability under the objective, an API error and an unreadable answer
   (ADR 0452 decision 3), and the sync also fails if the soak does not finish
   in the step's time. Each is a failed `argocd-update`. The revert does not
   reinterpret any of them, and it does not read the gate's reasons: it acts on
   "the canary was not shown to be good", which is the same condition the gate
   was written to fail closed on.
3. **The revert moves two percentages and chooses nothing.** `api_revert`
   writes `spec.traffic.0.percent` as 100 and `spec.traffic.1.percent` as 0 and
   no other key. Index 0 is the stable target, which the canary promotion left
   untouched, and the canary stays in the service at 0% under `standby`, the
   shape ADR 0452's "`next` is `stable`" case already writes. No revision name
   is computed, so the revert cannot route to a revision that never served.
4. **It commits a record a person is pointed at.** The task copies
   `incidents/_template.yaml` to `incidents/<stage>-<promotion>.yaml`, fills
   the stage, promotion, freight, canary revision and stable revision, commits
   the revert and the record together with `[skip ci]` (so the revert does not
   feed the promotion loop ADR 0036 closed), pushes, and has Argo CD sync that
   commit. The record is `state: open` until a person closes it; nothing reads
   it automatically.
5. **The promotion stays failed.** A last `fail` step runs after a revert, so a
   reverted canary is never reported as a success and the freight is not
   treated as having passed the stage.
6. **The spent-budget refusal is kept.** `releasetask.yaml` still refuses a
   plane whose error budget is spent, a plane with no objective, and any answer
   but an explicit 200 (ADR 0504). The revert is for a canary; that check is
   for a release, and neither replaces the other.
7. **A dev drill exercises it on purpose.** Waiting for a canary to be bad by
   accident would leave the revert untried until the day it matters. The dev
   gate has one extra branch: when `QIP_SLO_GATE_DRILL` is `refuse` it refuses
   the canary it found before the soak. The input that sets it,
   `envs/dev/drills/refuse-canary.yaml`, is committed and not listed in the
   kustomization, so it does nothing until a person adds it under `patches:`
   and is removed afterwards; no other environment has the branch or an input.
   `scripts/post-deploy/canary-revert-drill.sh` reads the result: an open
   incident record and traffic back at 100/0 on stable.

## What it costs

- **A canary that was fine is reverted when the gate cannot say so.** An idle
  dev, an unreadable Monitoring answer and a soak that outruns the step each
  revert a healthy revision. That is ADR 0452's own cost ("an idle dev rolls
  back rather than passes") with a consequence added: the revert is now a
  commit to the default branch, one per such event.
- **Commits to the default branch from a failure path.** Two commits, the
  revert and its record, land when the gate refuses, with the Kargo identity
  that already pushes promotions. A flapping gate writes records at the rate it
  flaps; the filename carries the promotion, so they do not collide.
- **No evidence a controller evaluates it.** The control plane is suspended
  (ADR 0093). The `failure()` and `status(<alias>)` functions and the `copy`
  step's `inPath` and `outPath` are read from Kargo's documentation and pinned
  by `qip-acceptance`'s `canary_revert` and `gitops` suites; no Kargo has run
  them. The first dev promotion that fails its gate is the test.
- **The revert and a person can race.** If a person promotes the previous
  freight while the revert runs, the two writes touch the same file and the
  later push fails on a conflict; the promotion then reports the failure and
  the person's promotion stands. The record may be missing in that case, which
  is why the promotion's own failure message names where it should be.

## Rejected

- *An Argo CD hook or a controller that moves traffic on a refusal.* ADR 0452
  decision 4 and ADR 0114 refuse a second actor on traffic, and the hook is the
  gate; a gate that also reverts has no independent check on its own verdict.
- *Reverting by promoting the previous freight from the task.* That needs the
  previous freight's name, which Kargo exposes through history the task cannot
  read portably; moving two percentages needs nothing it does not already hold.
- *Reading the gate's reason and reverting only on some.* Each reason is a
  canary that was not shown good, and a revert that distinguished them would
  need a list somebody had to keep true.

## What would make this wrong

A revert that ran on a promotion that was never a canary, or on a success; one
that wrote a revision name; a record that was not committed, or committed
without `[skip ci]`; a reverted canary reported as a passing promotion; or a
`failure()` that Kargo evaluates as true for a step that was merely skipped.
