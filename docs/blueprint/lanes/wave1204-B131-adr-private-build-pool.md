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
staging bucket, reads the one Docker Hub remote repository its base images come
through (a reader grant on that repository alone, never at the project: round 10,
reader r109) and holds nothing else, and four narrow grants for the pipeline.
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
   a second switch, `cloud_build_private_pool_private_egress`, false everywhere.
   On, it creates the one Artifact Registry remote repository for Docker Hub
   (`qip-<env>-docker-hub`, the DOCKER_HUB preset), writes two egress rules in
   the Engineering network's firewall policy from the pool's reserved range
   (allow `index.crates.io`, `static.crates.io` and this region's
   `-docker.pkg.dev` on 443; deny everything else), and sets `no_external_ip`.
   The module refuses `no_external_ip = true` without the remote and the rules.
3. **There is no crates.io remote.** Artifact Registry offers remote
   repositories for Docker, Go, Maven, npm, Python and Apt/Yum, and none for
   Cargo (decision 33.466). Crates are fetched from crates.io's two hosts
   directly, under `cargo build --locked`, through the egress rule, and
   `build_pool_sources` refuses any crate source in the lockfile or the
   manifests other than crates.io. Two things stay unshown and are the first
   things the first pool build with the switch on must show: that a Cloud
   Build private pool's internet-bound traffic traverses the Engineering VPC
   (so that a rule in its firewall policy governs it at all), and that the
   build reaches crates.io through it.
4. A pool that is unavailable stops the deployment and changes nothing at
   runtime: `deploy.yml` fails naming the pool and builds nothing on a runner.
5. **The monthly ceiling** is the one decision 33.147 states: it is priced in
   the deploy brief before the pool is enabled, and the pool is off by default
   and bills per build minute with nothing standing. No figure is written
   here because no committed record states one; the deploy brief's line for
   33.147 is where it is stated, and enabling the pool in dev waits on it
   (ruling 33.460).
6. **Scope** (ruling 33.460): every build or test step that ships an artifact
   or holds the deploy identity runs in the pool, and a runner build of it is
   refused (`deploy.yml`'s refusal step, `build_pool_runner_refusal`). Pull
   request tests on hosted runners build nothing that is shipped and are
   outside this decision and the rows it serves.

## What it costs

Build minutes only, while a build runs; the peered range (a /24 reserved in the
Engineering VPC); and a staging bucket that ages its objects out after a week.
The figures follow.

The ceiling is the deploy brief's 33.147 line, "Cloud Build private pool and
the Docker Hub remote" in `docs/blueprint/deploy-brief-2026-11-29.md`, from
Google's published prices (https://cloud.google.com/build/pricing and
https://cloud.google.com/artifact-registry/pricing, read 2026-12-19): $650 a
month for the pool at most, about $110 expected, and under $1 for the remote's
storage. The figures assume 30 deploys a month and a 90-minute cap on each of
ten builds per deploy.

## What would make it wrong

The reviewed egress set is eight things and no more, on the port each uses
(`modules/build-pool/egress.tf`, with its reasons beside it): `index.crates.io`
and `static.crates.io` (a locked cargo build's crates), `registry.npmjs.org`
(the portal's and landing's `npm ci`: every package in both lockfiles resolves
from it, over https), `dl-cdn.alpinelinux.org` (the portal's final-stage
`apk add`; the pinned base's `/etc/apk/repositories`, Alpine 3.24.1, read from
the registry on 2026-12-20, is `https://dl-cdn.alpinelinux.org/alpine/v3.24/main`
and `community`, so 443 serves it and port 80 is never opened), `<region>-docker.pkg.dev` (the Docker Hub remote the base
images come through), `gcr.io` (the build step's own image,
`gcr.io/cloud-builders/docker@sha256:..`, pulled by the worker before step one),
all six on 443 by name; Google APIs (Cloud Logging for the build's
log, Cloud Storage for the staged source and the saved image) on the restricted
VIP `199.36.153.4/30`, 443, which the Engineering VPC's private `googleapis.com`
zone already answers every API name with, so no wildcard host is admitted; and
the metadata server `169.254.169.254`, 80, where a build run as a named service
account gets its token. Everything else from the pool's range is denied.

This is wrong if any of the following is found by the first pool build, which is
what the egress-on step of the release is for: a Cloud Build private pool whose
internet traffic does not traverse the Engineering VPC, which would leave the
rules governing nothing (the Cloud Build private-pool pages do not name Private
Google Access, Cloud NAT or the VIPs, so this is unshown, not assumed); a
restricted VIP that does not serve `gcr.io` or `*.pkg.dev` (the Private Google
Access page lists those domains only under the private VIP, which is why they
are allowed by host, to their public addresses, and not through the VIP), or a
registry host the build reaches that nobody listed, which tests now refuse by
reading every step image, every Dockerfile `FROM`, every install command in a
pooled Dockerfile and every host a front-end lockfile resolves a package from
(an Artifact Registry npm remote would need a build-time credential and stays a
later decision, 33.521), and every `apk`, `cargo`, `npm` and `ADD` fetch in them,
failing closed on any fetching command it does not read (`curl`, `wget`,
`apt-get`, `pip`, `go`, `git`, and the rest, decision 33.523); a base image whose
apk repositories are plain http, which a test refuses and the pool would never
reach; a metadata server the
policy does not govern, which would make its rule inert and harmless; a measured
build time long enough that the rebuild-and-compare doubles the pool's cost past
what the owner will state; or a decision that GitHub-hosted runners are
acceptable for images of record, which the 2026-10-31 ruling refused to reword
into the requirement.

## Index row

| 00NN | *Proposed 2026-12-19, for the owner* — images are built in dev's Cloud Build private pool, and its workers lose their public addresses only when two remotes serve their inputs |
