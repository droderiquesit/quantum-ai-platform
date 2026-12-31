# ADR (number to be assigned): The autonomous-development pool is the agent sandbox on ephemeral hosted runners, capped by a concurrent-lane limit the lane validator enforces, and no cloud worker pool is bought

- **Status**: Proposed. Drafted by lane A13 of wave 1204 for R12-FINOPS-9189.
  The orchestrator assigns the number and the index row; this file claims
  neither.
- **Date**: 2026-12-04
- **Decided by**: the owner, in two rulings this record writes down and does
  not extend: `docs/blueprint/lanes/wave1031-owner-rulings-2026-10-31.json`
  (R12-FINOPS-9189, ADR_THEN_IMPLEMENT, which also gives this title) and
  decision 12 of `docs/blueprint/owner-decisions-2026-11-29.md` (the figure).
- **Keeps**: ADR 0117 (the agent boundary and the sandbox's egress), ADR 0124
  (what an agent may change unreviewed), owner decision 5 of 2026-10-25 (no
  new billed infrastructure without a named ceiling).
- **Implemented by**: the protected patch
  `docs/blueprint/lanes/wave1204-A13-R12-FINOPS-9189-protected.patch`, which
  the owner applies. Nothing in this record is in force until then.

## Context

R12-FINOPS-9189 asks that autonomous-development workers and build pools
scale independently, with concurrency quotas protecting source APIs and
budgets. Its check is "worker pools have max concurrency".

The platform has no agent worker pool, and the owner has ruled that it will
not buy one. Autonomous development runs in `.github/workflows/agent-sandbox.yml`
on ephemeral hosted runners. That workflow already bounds each lane:

- one run per lane at a time (`concurrency.group: agent-sandbox-${{ inputs.lane }}`);
- a time budget per lane, from the lane's own `budget.minutes`, no larger than
  `lane_limits.max_minutes` in `scripts/agent-policy.json`;
- a model-spend budget per lane (`budget.usd`, `budget.tokens`), judged by
  `agent-lanes.mjs spend`;
- an egress quota per run (`sandbox.egress_max_requests`,
  `sandbox.egress_max_bytes`), enforced by `scripts/agent-egress.mjs`.

Every one of those is a limit on a single lane. Nothing limits how many lanes
run at once. Twenty lanes, each inside its own budget, are twenty runners,
twenty model budgets and twenty sets of registry requests at the same moment.
The quota the requirement asks for is the one that is missing.

The build pool is a separate thing and is already off:
`modules/build-pool`'s `google_cloudbuild_worker_pool.pool` is planned only
when `cloud_build_private_pool_enabled` is true, behind the protected
`infrastructure/terraform/build-pool.tf`, and no environment sets it. It
shares nothing with the sandbox, so the two already scale independently; this
record changes neither that nor its switch.

## Decision

1. **The autonomous-development pool is the agent sandbox.** No cloud worker
   pool is bought for agents. `build-pool.tf` is not touched and stays off.

2. **`sandbox.max_concurrent_lanes` in `scripts/agent-policy.json` is the
   pool's concurrency quota, and it is 5.** The figure is the owner's
   (decision 12, 2026-11-29). It is the widest wave of the committed manifest,
   `scripts/lanes/round-3.json`, so it admits the plan that exists and nothing
   wider. Raising it is a change to a protected path and needs a person.

3. **`agent-lanes.mjs validate` refuses a manifest that lets more lanes than
   the cap run at once.** The sandbox workflow runs `validate` before every
   lane and CI runs it on the committed manifest, so a plan over the cap
   dispatches no lane at all.

4. **A policy with no cap admits no manifest.** A missing key, zero, a
   negative number, a fraction or a string each refuse every plan. A quota
   that reads its own absence as "no limit" is not a quota.

### How "at once" is counted

The ruling's words are "any wave holds more than 5 lanes". The patch counts
something at least as large: the largest set of lanes none of which waits,
directly or through others, for another.

The two differ, and only in the restrictive direction. `validate` places each
lane in the earliest wave its dependencies allow, but a lane starts when its
dependencies finish, not when its wave does. Take `a`, `b`, `c` waiting for
`a`, and `d` and `e` each waiting for `c`. The waves are `{a, b}`, `{c}`,
`{d, e}`, so no wave holds more than two lanes. If `b` is slow, `d` and `e`
start while it is still running, and three lanes run together. A cap on wave
width would admit that plan at a cap of 2; the patch refuses it and names
`b, d, e`.

Every wave is itself such a set, so any manifest the ruling's wording refuses,
this refuses too. The committed round-3 manifest has a widest set of exactly
5 and is admitted. This reading is listed as a proposed decision in the lane's
record (`wave1204-A13.json`) because it goes beyond the ruling's wording; if
the owner prefers the literal wave count, one line of `validate` changes and
one test goes.

## Consequences

- A sixth independent lane in a round is refused until it is made to wait for
  another. That is the intended cost.
- The cap is a property of the plan, checked before anything runs. It is not
  a runtime semaphore: GitHub's `concurrency` key cannot count to five, and a
  person who dispatches `agent-sandbox.yml` by hand for lanes of two different
  manifests is not counted together. The cap bounds what one committed
  manifest can run at once, and `lane_manifest.path` names the one manifest
  the guard reads.
- Lanes that do not go through the manifest are not bound. The fifteen
  parallel lanes of wave 1204 are cloud sessions the orchestrator starts, not
  sandbox runs, and are not in `round-3.json`. The 2026-10-31 skeptic's note
  said the same of that day's eleven. This record does not claim to bound
  them.
- `docs/ops/runbooks/development-agent-controls.md` should gain a line naming
  the cap once the patch is applied. It is not in the patch, so that the
  runbook never describes a control the tree does not hold.

## What would make this wrong

- A measured need for more than five sandbox lanes at once, with the runner
  minutes and model spend that implies stated. Then the figure changes, by a
  protected change; the mechanism stays.
- A decision to buy a worker pool after all. That needs a monthly ceiling
  under ADR 0101 C4 first, and this record's first decision would be
  superseded, not amended.

## Evidence

Recorded in `docs/blueprint/lanes/wave1204-A13.json`, row R12-FINOPS-9189:
the patch passes `git apply --check`; on the patched tree
`node --test scripts/agent-lanes.test.mjs` passes 23 tests, six of them new;
eight mutations of the cap each fail a named test; and
`node scripts/agent-lanes.mjs validate` on `round-3.json` still prints its
three waves and exits 0.
