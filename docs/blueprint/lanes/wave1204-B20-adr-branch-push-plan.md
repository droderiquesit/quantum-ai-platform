# ADR (draft, number to be assigned; claims 0231): Infrastructure is planned on every branch push by a plan-only identity

Status: Proposed

Row: R12-CICD-9103. Ruling: `owner-decisions-2026-10-31.md`, R12-CICD-9103 ADR_THEN_IMPLEMENT.

## Context

CI runs `terraform fmt`, `validate` and `terraform test` against mocked
providers. A configuration whose real plan refuses passes all three, so the
first real plan of a change is the apply an operator dispatches from
`infra.yml`. The workload identity pool admits only `refs/heads/` of this
repository; that bound exists so that a pull request's ref never obtains a
Google credential.

## Decision

1. `modules/cicd` creates `qip-plan-<env>`, impersonable through the existing
   pool only. It holds the viewer side of each admin role the infra account
   holds (compute, run, dns, IAM, KMS, Secret Manager, Pub/Sub, monitoring,
   logging, Artifact Registry, Binary Authorization, Container Analysis,
   BigQuery metadata), `roles/iam.securityReviewer`,
   `roles/cloudkms.publicKeyViewer`, one custom role of four get/list reads and
   `bigquery.jobs.create` (a create that starts a read's job, not a read), and the state bucket's `objectViewer` (granted by
   `scripts/bootstrap-deploy.sh`). No basic role, and no admin, editor, owner,
   writer, user, accessor or signer role; `modules/cicd/tests/plan-identity.tftest.hcl`
   refuses one.
2. `.github/workflows/plan.yml` runs `terraform plan -lock=false` on a
   `push` to any branch but `main` that touches `infrastructure/**`, in
   `dev`, with the identity derived from the committed tfvars.
3. The pool's `attribute_condition` is unchanged. A pull request is not
   planned with a credential; its branch push is.

## Consequences

* A branch pusher can read what the plan identity reads. They could already
  impersonate the deploy and infra accounts through the same pool, so this
  adds no reach and removes none. The plan workflow choosing the read-only
  account is a convention its acceptance suite holds, not a boundary.
* The state bucket's `objectViewer` is a read of everything in state, and state
  holds values Terraform generated: a Redis auth string, interconnect pairing
  keys, and the pre-shared key an HA VPN reads through a data source. The plan
  account can read those. Every one is off in every committed environment
  today; enabling one turns this grant into a secrets read and needs this ADR
  revisited.
* `-lock=false` is required because taking the lock writes an object. Two
  concurrent plans are harmless; an apply still takes the lock.
* A plan that reads a Secret Manager payload at plan time (a
  `google_secret_manager_secret_version` data source) fails for this identity
  by design; no committed environment declares one.
* Nothing is applied by this ADR. The owner applies the identity (`terraform
  apply` of `modules/cicd`), runs the bootstrap script for the bucket grant,
  and applies the `plan.yml` patch.

## What would make this wrong

A plan that needs a write role to read. That would be a configuration that
mutates during plan, which is the defect to fix rather than the role to add.
