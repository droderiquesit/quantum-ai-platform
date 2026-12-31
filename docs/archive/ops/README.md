# Operations, security and policy

* [Operator runbook](RUNBOOK.md) — what runs where (and what does not), a local start, the halt procedures, CI/CD, Terraform, secrets, cost, backup, known gaps; with [per-binary pages](runbooks/binaries.md) and [incident playbooks](runbooks/incidents.md)
* [Custody-silence game day](custody-silence-game-day.md) — withhold the simulated venue's custody statement and watch sizing narrow to 0.75 then 0.5 (R12-RES-7099); paper only. Its sibling `gcp-8060-post-deploy-check.sh` reads the deployed dev project for R12-GCP-8060.
* [Security](security/README.md) — threat model, controls, what is not covered
* [Policies](policies/README.md) — model, agent and data governance; change management
* [Observability](observability/README.md) — what is instrumented and what to watch

## Index of runbooks and records

Every page under `docs/ops/runbooks/` and every page directly under `docs/ops/`
is listed here, once. `architecture_memory_index.rs` fails when a page is added
and not listed, because a runbook nobody can find from the index does not
exist at the moment it is needed.

* [Binaries](runbooks/binaries.md) — the config keys each binary reads
* [Environment variables](runbooks/environment-variables.md) — every `QIP_*` variable Terraform sets on a workload
* [Incident playbooks](runbooks/incidents.md)
* [Break-glass](runbooks/break-glass.md) — changing a running environment when GitOps cannot
* [Development-agent controls](runbooks/development-agent-controls.md)
* [A new project, from scratch](runbooks/new-project-from-scratch.md)
* [The owner's switches](runbooks/owner-switches.md) — each setting committed off, and who turns it on
* [Dev redeploy readiness](runbooks/dev-redeploy-readiness.md) — the free agent work, the protected patches and the owner's ordered steps to bring dev back to serving, with the image and CVE status and a cost estimate (2026-10-24 draft)
* [Proving ingestion before flipping `workload_metrics_exist`](runbooks/workload-metrics-ingestion-proof.md)
* [Creating the `qip-release-standing` Secret for the release-standing check](runbooks/release-standing-secret.md)
* [v13: a poisoned or refused source](runbooks/v13-poisoned-source.md) — quarantine, reputation decay and stopping its claims at the world model
* [v13: loss of crawler egress or the scout zone](runbooks/v13-crawler-egress-loss.md) — stop the fleet and hold the isolated boundary
* [v13: model provider outage and failover](runbooks/v13-model-provider-outage.md) — gateway failover, caps and the usage ledger
* [v13: a stuck or cancelled QPU job](runbooks/v13-qpu-job.md) — timeout, cancel, capped retry and cost posting
* [v13: a loss-budget or kill-rule trip](runbooks/v13-loss-budget-trip.md) — deterministic stop and the review route
* [v13: a failed model promotion rollback](runbooks/v13-model-promotion-rollback.md) — registry version, rollback path and red-team block
* [v13: a profit-centre reconciliation break](runbooks/v13-profit-centre-reconciliation.md) — zero difference, blocked close and incident
* [Operator runbook](RUNBOOK.md)
* [M5 deployment guide](M5_DEPLOYMENT.md) and [M5 operational runbook](M5_RUNBOOK.md) — the first vertical slice
* [Provenance notes](provenance-notes.md) — creating the three Container Analysis notes the deploy attaches build provenance, an SBOM reference and the scan result to (R12-CICD-10088, R12-CICD-9108), once, by a person
* [Execution region selection](execution-region-selection.md) — measured findings
* [Execution measurements](execution-measurements.md)
* [The ECB reference rates through the loop, live (2026-09-06)](live-source-frankfurter-2026-09-06.md)
* [Hermes baseline (2026-10-04)](hermes-baseline-2026-10-04.md)

Runbooks are in [docs/operations](../operations/README.md), and the one
deployment path is [docs/operations/deployment-path.md](../operations/deployment-path.md).

Dated records of what was run against something real, and what the run does
not prove:

* [The ECB reference rates through the loop, live (2026-09-06)](live-source-frankfurter-2026-09-06.md)
* [Execution measurements](execution-measurements.md)

Both registers of what is switched off or missing were consolidated into
`docs/DELIVERY-STATUS.md` on 2026-09-07 and deleted; that file was itself removed on 2026-10-11 and is in history at `f65c2c48`.
They were "kept as a pair so that they cannot disagree about one switch",
which is the argument for one document rather than two: what the architecture
of record requires and the tree does not provide is now the §41–§46 rows of
the delivery status, and the switches held closed are a section of it.
