# ADR 0112 amendment (number assigned at release, decision 33.287): qip-api reads qip-ledgerd over mutual TLS as a CA Service requester

- **Status**: Proposed (wave 1204, lane B23)
- **Amends**: ADR 0112 §1, the hop table
- **Decision record**: owner decisions 33.315 (2026-12-11) and 33.339
  (2026-12-12), which settles the transport
- **Rows**: R12-CAPITAL-4086, R12-CAPITAL-4087

## Context

`qip-api` (Cloud Run) reads the ledger's obligations before every cycle.
A deployed `qip-ledgerd` (Compute Engine) serves its read API only over
mutual TLS with a CA Service workload certificate. ADR 0112's table has no
row for a Cloud Run caller reaching a Compute Engine binary's socket, and
`qip-api` held no certificate, so the link could not be made.

## Decision

1. A new row in the hop table. **Cloud Run → a Compute Engine binary's
   read API (qip-api → qip-ledgerd)**: mutual TLS 1.3 through `rustls`. The
   caller presents a CA Service workload certificate issued to its own
   service account, through the workload template, for the one SAN naming
   it. No second plaintext listener is added to the ledger.
2. `qip-api` is a certificate requester exactly when a ledger is declared
   (`security.tf` `cas_requesters`, conditional on `var.ledgerd`). It is not
   a fabric peer: `fabric_admitted_peers` excludes it.
3. `LedgerObligationsReader` accepts `https://` with this process's
   workload certificate (`QIP_TLS_MODE=cas`, or `mtls` with placed files),
   with explicit one-second timeouts. It refuses `http://` to any host that
   is not loopback. A certificate that cannot be loaded stops the process
   at start, with no plaintext fallback.

4. **Decided (33.339): origination stays in `qip-api`.** `qip-api` itself
   originates the mutual TLS through `rustls` (`qip-tls`), on a short-lived
   CA Service certificate for its own service account, its key generated in
   memory, its SAN constrained by the template to that one name, with no
   plaintext fallback. `qip-ledgerd` keeps its one listener and admits
   `qip-api`'s name as a read-only requester through
   `QIP_LEDGER_ADMITTED_PEERS` (configuration, from `fabric.tf`
   `ledger_admitted_peers`; no ledger code changes). Rejected: a second,
   read-only listener on the ledger (a second surface serving balances and
   tax lots), and origination in the egress sidecar (a second process
   holding the identity, and a hop whose TLS the binary cannot see).
   `QIP_LEDGERD_URL` stays unset until the hop is applied.

## Open before the link can carry traffic (release step)

- **Server name.** `rustls` checks the ledger's certificate against the URL
  host. The ledger's only SAN is its service-account-shaped DNS name, so
  `QIP_LEDGERD_URL` must name that host, and a private DNS record must
  resolve it to the ledger's internal address. No such record exists yet.
- **Network path.** Cloud Run must egress into the VPC that holds the
  ledger's subnet (a connector or Direct VPC egress) under the ledger
  zone's firewall. Neither is declared.
- **Trust roots on Cloud Run.** The pool's CA certificates must be mounted
  as a file for `qip-api`, as the Compute Engine binaries' startup scripts
  write theirs.

- **Where the settings live.** `qip-api`'s environment on Cloud Run is the
  committed GitOps manifest (`infrastructure/gitops/envs/<env>/api.yaml`),
  held in parity with `catalogue.tf`, and not a tfvars line. The 33.35 flip
  is therefore a manifest change beside the catalogue's: `QIP_LEDGERD_URL`,
  `QIP_TLS_MODE=cas`, the three `QIP_CAS_*` settings and
  `QIP_TLS_TRUST_ROOTS_PATH`. The roots file is mounted under a
  content-hashed directory, and its content is the pool's CA certificates,
  which exist only once the pool is applied (SEC-10054), so that line of
  the patch is generated at release rather than written ahead.
- **The firewall path.** `application-identity -> ledger` (`read`) is
  sanctioned in `modules/trust-zones`; dev's `permitted_paths` must name it
  on the ledger's read port (8090, `modules/ledgerd` `listen_port`).

Until all of these exist, `QIP_LEDGERD_URL` stays unset, and `qip-api`
says "NOT READ" in its banner.

## What it costs

`qip-api` gains a certificate it renews every few hours, and the issuance
calls that renewal makes. The pool is the one already funded (SEC-10054).
