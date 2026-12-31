# ADR (draft, number to be assigned; claims 0231): Infrastructure is planned by a plan-only identity when a person dispatches it from the default branch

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

Amended by decisions 33.321 and 33.327 (2026-12-12). It said infrastructure
was planned on a push to any branch; that is withdrawn, because a pushed
workflow file ran from the branch's own copy and could mint the plan
identity's credential.

1. `modules/cicd` creates `qip-plan-<env>`, impersonable through the existing
   pool only, and only by a token whose `job_workflow_ref` names
   `.github/workflows/plan.yml` at `refs/heads/main` (33.321). It holds the
   viewer side of each admin role the infra account holds (compute, run,
   dns, IAM, KMS, Secret Manager, Pub/Sub, monitoring, logging, Artifact
   Registry, Binary Authorization, Container Analysis, BigQuery metadata),
   `roles/iam.securityReviewer`, `roles/cloudkms.publicKeyViewer`, one custom
   role of four get/list reads and `bigquery.jobs.create` (a create that
   starts a read's job, not a read), and the state bucket's `objectViewer`
   (granted by `scripts/bootstrap-deploy.sh`). No basic role, and no admin,
   editor, owner, writer, user, accessor or signer role;
   `modules/cicd/tests/plan-identity.tftest.hcl` refuses one.
2. `.github/workflows/plan.yml` is triggered by `workflow_dispatch` alone,
   started from `main`, with the branch to plan as its input. It has no
   `push` and no `pull_request` trigger. Before it authenticates it refuses,
   in this order:
   - an agent actor or triggering actor (the dispatch judge, read from the
     default branch);
   - a run started from any ref but `refs/heads/main`;
   - an input that is not a branch name;
   - then, having checked the branch out with no cloud credential, any
     agent-marked commit in `merge-base..HEAD` of the named branch against
     `main`.
   Only then does it take the plan identity and run `terraform plan
   -lock=false` in `dev`, with the identity derived from the default
   branch's committed tfvars.
3. The pool's `attribute_condition` is unchanged. A pull request is never
   planned with a credential, and neither is a push.

**Residual (33.321, 33.327).** `plan.yml` checks out the dispatched branch
and runs Terraform under the plan identity, which reads state. A branch
whose commits are all person-authored is planned with state read, and
planning runs code that configuration controls (providers and data
sources). That is accepted and stated, not hidden: refusing agent-marked
commits keeps an agent's code from that read, and a person dispatching a
plan of their own branch is the case the workflow exists for.

## Consequences

* Pushing a branch no longer reaches the plan identity: the account admits
  only `plan.yml` as `main` holds it, and that file is dispatched, not
  pushed. Whoever may dispatch a workflow on `main` and whose branch carries
  no agent-marked commit can read what the plan identity reads.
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
