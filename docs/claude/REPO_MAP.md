# Repository map

The stack and the layout of this repository, as measured in the tree. These
two sections were part of `CLAUDE.md` until 2026-12-30. They moved here
unchanged so that the file every session and every subagent loads stays
short; this page is read when the detail is needed. `CLAUDE.md` keeps a
summary and points here.

Every count on this page carries its command. Run the command in the tree you
are about to change; do not quote the figure.

## Stack, as found in the tree

- **Rust 2024**, resolver 3, one workspace, 66 crates under `backend/crates/*/*` on 2026-10-17
  (`ls -d backend/crates/*/* | wc -l`; recount, do not quote). `unsafe_code = "forbid"`;
  `todo!`/`unimplemented!`/`panic_in_result_fn` denied; no `unwrap()` outside
  tests.
- **Dependencies by allow-list** (ADR 0109, accepted 2026-10-11). Crates come
  from `scripts/dependency-allowlist.txt`, pinned, each line naming the ADR that
  admitted it; the lockfile no longer holds only `serde`, `serde_json` and their
  closure: `./scripts/check-dependencies.sh` printed "42 third-party package(s),
  all permitted" on 2026-10-17 (recount; do not quote the figure). `tokio` is the one async runtime, kept off the
  decision core and the cell's pass unless a committed measurement justifies it;
  explicit timeouts on every call that leaves the process.
- **Next.js + TypeScript** in `frontend/portal/` and `frontend/landing/`
  (their own toolchains — see `frontend/CLAUDE.md`).
- **Google Cloud**: workloads run on Cloud Run (every warm binary) and
  Compute Engine (one execution node per region, ADR 0024, never yet
  applied). The only GKE cluster is ADR 0036's GitOps control plane, which
  runs Argo CD, Kargo and Config Connector and no trading binary. Secrets mounted
  as files from Secret Manager, KMS, Binary Authorization, Workload Identity
  Federation. Terraform 1.9.8, `hashicorp/google ~> 6.12`.
- **GitHub Actions**: `ci.yml` (gate), `deploy.yml` (build/sign/attest/deploy),
  `infra.yml` (plan/up/down).
- **Quantum path** (as of 2026-10-17): QAOA runs against `SimulatedProvider`
  (`qip-kernel/src/platform.rs`, `router.with_quantum(Arc::new(SimulatedProvider::new(..)))`).
  `HostedProvider` (`qip-quantum/src/provider.rs`, `connected` at `:441`) is the
  HTTP seam for a hosted vendor but has no production caller, and no Qiskit
  code is in the tree (`grep -rli qiskit backend --include=*.rs` finds only
  mentions in comments and tests). Nothing in the tree submits an IBM Quantum job. The local steepest-descent fallback and the classical
  baseline computed every time (ADR 0006) are real.

## Layout

Four top-level domains, plus the repo-wide concerns (ADR 0016):

| Path | What lives there |
|---|---|
| `backend/` | The entire Rust workspace — `Cargo.toml`, `Cargo.lock`, toolchain pins |
| `backend/crates/libs/` | Shared, dependency-light, no I/O side effects, except that `qip-transport` owns sockets under ADR 0100 (see `.claude/rules/architecture/00-boundaries.md`) |
| `backend/crates/services/` | Domain engines — ingestion, risk, portfolio, execution |
| `backend/crates/runtime/` | `qip-kernel`: the cycle and the composition of everything |
| `backend/crates/apps/` | Deployable binaries: api, fastbrain, deepbrain, edge-node, web, cli, fabricd, ledgerd |
| `backend/crates/edge/` | Regional cell: routing, order book, sequencing, envelopes |
| `backend/crates/tests/` | `qip-acceptance` — cross-cutting suites |
| `frontend/portal/` | The authenticated Next.js console and installed PWA |
| `frontend/landing/` | The public landing application — the front door |
| `frontend/mobile/` | The mobile channel — see its README: the phone app is the portal PWA |
| `frontend/packages/` | Shared browser packages (brand, design tokens, …) |
| `data/` | Data domain: local run state, datasets and catalogues when they exist |
| `infrastructure/` | Terraform root and modules, per-environment tfvars, the egress bootstrap, Dockerfile, the GitOps manifests — no workload on Kubernetes; the one GKE cluster is ADR 0036's Argo CD/Kargo control plane |
| `vendor/templates/` | Licensed template packages — reference assets (ADR 0015) |
| `docs/adr/` | Architecture decisions. Read before proposing a change one covers |
| `docs/ops/` | Threat model, policies, observability notes |
