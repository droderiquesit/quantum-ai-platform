# ADR (number to be assigned by the orchestrator): images are built in dev's Cloud Build private pool, and its workers lose their public addresses only when two remotes serve their inputs

- **Status**: Proposed 2026-12-19, for the owner. Drafted by wave 1204 lane
  B131 (round 5); the orchestrator numbers it (decision 33.287) and writes the
  index row and the `Accepted` line.
- **Derives from**: owner decision 33.40 (fund the Cloud Build private pool:
  dev's `cloud_build_private_pool_enabled = true` and `no_external_ip = true`,
  both protected), decision 33.147 (the root's `no_external_ip` patch), ADR
  0115 Amendment 1 item 1 (the pool is approved for dev; the approval is for
  that apply and is not standing), and the 2026-10-31 ruling that the row
  closes on a deploy run that builds in the pool, not on the patch.
- **Rows**: R12-CICD-10045, R12-CICD-8008, R12-CICD-10160 (and the pool half
  of R12-CICD-9097, whose second-build comparison is already in the tree).

## Context

`modules/build-pool` creates a Cloud Build private pool `qip-dev-build`,
peered into the Engineering VPC, a build identity that writes one prefix of a
staging bucket and nothing else, and four narrow grants for the pipeline.
`deploy.yml` reads `cloud_build_private_pool_enabled` from the build
environment's committed tfvars and, when it is true, submits every build and
its uncached rebuild to the pool and never falls back to a runner. The line has
been `false` because no record states what the pool costs.

The workers' public addresses are a separate question. A worker with no
address cannot reach Docker Hub, where the base image is pulled by digest, or
crates.io, where `cargo build --locked` fetches the crates, and Cloud NAT does
not translate a peered producer network. Setting `no_external_ip = true`
therefore makes a pool that cannot build.

## Decision

1. dev's `cloud_build_private_pool_enabled` is `true`. test, stage and prod
   stay unset: only the build environment builds (`BUILD_ENVIRONMENT: dev`)
   and every later environment is promoted that digest.
2. The pool's workers keep their public addresses at first. Dropping them is
   a second switch, `cloud_build_private_pool_private_egress`, false everywhere,
   and the module refuses `no_external_ip = true` unless
   `pull_through_remotes` names a Docker Hub remote and a crates.io remote, in
   this project and region, as two different repositories.
3. Before that second switch is turned on, three things must be true, and
   nothing in this repository makes any of them so: (a) an Artifact Registry
   remote repository for Docker Hub exists as `qip-dev-docker-hub`; (b) a
   remote for crates.io exists as `qip-dev-crates-io`, which assumes Artifact
   Registry can mirror crates.io at all — **not verified by this lane, and
   the first thing to read before accepting this record**; if it cannot, the
   alternative is a design with the crates vendored into the build's source
   and is a different decision; (c) the Dockerfile's base-image reference and
   cargo's source configuration read from the two remotes in the pool build.
4. A pool that is unavailable stops the deployment and changes nothing at
   runtime: `deploy.yml` fails naming the pool and builds nothing on a runner.
5. **The monthly ceiling is not stated here.** No record in the tree prices
   the pool: it bills per build minute on an e2-standard-8 worker plus the
   peering and the staging bucket, nothing standing. The owner states the
   figure in this record before it is Accepted; `OWNER-FILLS-monthly-ceiling`
   marks the place, and the deploy brief prices the line (decision 33.40).

## What it costs

Build minutes only, while a build runs; the peered range (a /24 reserved in the
Engineering VPC); and a staging bucket that ages its objects out after a week.
No figure is asserted.

## What would make it wrong

A crates.io mirror that Artifact Registry does not offer, which would leave
private egress unreachable by this design; a measured build time long enough
that the rebuild-and-compare doubles the pool's cost past what the owner will
state; or a decision that GitHub-hosted runners are acceptable for images of
record, which the 2026-10-31 ruling refused to reword into the requirement.

## Index row

| 00NN | *Proposed 2026-12-19, for the owner* — images are built in dev's Cloud Build private pool, and its workers lose their public addresses only when two remotes serve their inputs |
