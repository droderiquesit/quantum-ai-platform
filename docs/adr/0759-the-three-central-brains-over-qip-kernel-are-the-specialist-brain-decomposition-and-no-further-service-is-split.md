# ADR 0759: The three central brains over `qip-kernel` are the specialist-brain decomposition, and no further service is split

- **Status**: Proposed 2026-12-18, for the owner. Drafted by wave 1204
  lane B132 and numbered by the orchestrator under decision 33.370
  (2026-12-18). Proposed for acceptance under decision 33.13
  (2026-12-10, "Accept ADR splitting cognitive services out of qip-kernel").
  The accepted status line and the index row in `docs/adr/README.md` are the
  protected patch at release; this lane does not allocate the number.
- **Date**: 2026-12-18
- **Supersedes**: nothing.
- **Related**: ADR 0091 (the planes are binaries composed from library
  crates; amended by ADR 0100, which adds `qip-fabricd` and `qip-ledgerd`),
  ADR 0008 (a cell decides alone), ADR 0024 (every warm binary is a Cloud Run
  service; one execution node per region), ADR 0036 (the manifests Argo CD
  applies), ADR 0725 (an ambient brain covers a scope through a finding the
  deep brain composes), and requirements R12-ARCH-1001 and R12-ARCH-9012.

## Context

R12-ARCH-9012 asks that the intelligence platform be "decomposed into
independently scalable services rather than one global model endpoint", and
its check is an inspection: each named cognitive service is a separately
deployable binary with its own scaling settings. The tree already has the
shape; what it lacked was the record that says *this* is the decomposition and
what would reopen it.

The cognition is composed in `qip-kernel` (`backend/crates/runtime/qip-kernel`)
and served by three binaries, each its own crate under `backend/crates/apps/`
with its own `[[bin]]` and `main.rs`, each its own catalogue entry
(`binary = "qip-api"`, `"qip-fastbrain"`, `"qip-deepbrain"` in
`infrastructure/terraform/catalogue.tf`) and each its own `RunService`:

| Service | Manifest | Scaling | Limits |
|---|---|---|---|
| `qip-api` | `infrastructure/gitops/envs/dev/api.yaml` | `minInstanceCount: 0`, `maxInstanceCount: 3`, concurrency 80 | 2 CPU, 1 Gi, `cpuIdle: true` |
| `qip-fastbrain` | `infrastructure/gitops/envs/dev/fastbrain.yaml` | `minInstanceCount: 1`, `maxInstanceCount: 1`, concurrency 1 | 2 CPU, 2 Gi, `cpuIdle: false` |
| `qip-deepbrain` | `infrastructure/gitops/envs/dev/deepbrain.yaml` | `minInstanceCount: 1`, `maxInstanceCount: 1`, concurrency 1 | 4 CPU, 8 Gi, `cpuIdle: false` |

(Read from the three manifests' `scaling:` and `resources.limits` blocks on
2026-12-18; re-read them rather than quoting this table.)

The edge cell is the one plane the blueprint and this platform both make a
separate process (ADR 0008), and the two stateful writers are separate
binaries by ADR 0100. Neither is a *cognitive* service and neither is in
question here.

## Decision

1. The specialist-brain decomposition of the intelligence platform is the
   three central brains over `qip-kernel`: `qip-api` (the console and REST/SSE
   surface), `qip-fastbrain` (the fast, bounded cycle) and `qip-deepbrain`
   (the sweep, the world model and the ambient brains' findings). Each is
   separately deployable and carries its own scaling and resource settings.
2. **No further service is split.** The specialist brains the blueprint names
   (risk, world, strategy and the rest) are modules composed by the kernel,
   covered through the deep brain's findings (ADR 0725), not services.
3. No new service, no instance-count change and no new cost follow from this
   record. It is accepted on the committed configuration and changes none.
4. **Reopening.** A split reopens only through a later ADR that names a
   measured need: a module whose load, latency or failure domain cannot be
   served inside its brain's scaling bounds, with the measurement quoted.

## Check

`qip-acceptance`'s `cognitive_decomposition` suite makes the inspection
repeatable: the catalogue's binary set must equal the three; each is its own
crate composed over `qip-kernel`; each has a `RunService` with its own
`scaling` and limits, and the three do not all carry identical settings.
A fourth central service fails it until this record is amended.

The row closes on the dev deploy of the base services (decision 33.13): the
post-deploy check is the existing `deploy.yml` + `apps` proof that
`qip-dev-api`, `qip-dev-fastbrain` and `qip-dev-deepbrain` are Synced and
Healthy, which reads the committed manifests above and needs no new script.

## What it costs

Nothing new in money. No service, instance count or limit changes
(decision 3). The cost is one of omission. A specialist module that would
scale on its own shares its brain's bounds until a later ADR splits it out.
Any fourth central service must also amend this record and the
`cognitive_decomposition` suite in the same change.

## What would make this wrong

A brain that cannot keep its bounds at its settings above (the fast brain's
single instance is a deliberate sole-writer choice of its log, ADR 0748),
or a module whose failure must not take its brain down. Either is a measured
need under decision 4.
