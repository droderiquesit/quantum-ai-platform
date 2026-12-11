# ADR (draft): Amend ADR 0118 decision 1 — the foundation creates one access policy scoped to the platform folder

- **Status**: Proposed. Accepted under decision 33 (33.272, 33.296); numbered
  and indexed at the release step (33.287). Lane B83 does not claim a number.
- **Date**: 2026-12-11
- **Amends**: ADR 0118 decision 1.
- **Rows**: R12-SEC-9129, R12-SEC-10055.
- **Implemented by**: `infrastructure/foundation/main.tf`
  (`google_access_context_manager_access_policy.platform`,
  `google_access_context_manager_access_policy_iam_member.perimeter_editor`,
  `google_project_service.seed_access_context_manager`),
  `infrastructure/foundation/variables.tf` (`access_policy_enabled`,
  `perimeter_editors_ready`), `infrastructure/foundation/outputs.tf`
  (`access_policy_number`, `perimeter_ingress_identities`,
  `controls_not_applied`), `infrastructure/terraform/security.tf` (the
  perimeter's ingress precondition), their harnesses, `qip-acceptance`'s
  `tenant_foundation` suite, and three protected patches under
  `docs/blueprint/lanes/` (`wave1204-B83-R12-SEC-9129-protected.patch`,
  `wave1204-B83-R12-SEC-10055-protected.patch`,
  `wave1204-B83-R12-SEC-9129-enforce-protected.patch`).

## Context

ADR 0118 decision 1 gave the foundation root the rights that belong to the
organisation: create a folder, create projects, link billing, set
organisation policy. It did not mention VPC Service Controls. The platform
root's perimeter (`security.tf`, R12-SEC-9129) took the access policy as a
number and said why: the policy is organisation-scoped and this repository
created none. So the perimeter could only ever sit in a policy somebody else
owned, and no committed configuration named one. Every environment's
`vpc_service_controls` is null.

A policy left to the organisation is wrong in two ways. An organisation has
one unscoped policy; a perimeter there shares an object with every other
team's perimeters, and its owner is not this repository. And the number
would arrive by hand from outside the tree, which is the same failure the
project-number rule in ADR 0118 exists to stop.

## Decision

Decision 1 of ADR 0118 is amended to add:

1. **The foundation creates one access policy, scoped to the platform
   folder.** Parent `organizations/<org_id>`, scope `folders/<platform
   folder>`. A folder-scoped policy holds perimeters over that folder's
   projects only, so no perimeter written by this repository can cover a
   project it did not create. Organisation-only: in no-org mode none is
   planned and `controls_not_applied` says so. An owner without
   `roles/accesscontextmanager.policyAdmin` sets `access_policy_enabled =
   false` and is told the same way.
2. **Its number reaches the platform root by output, not by hand.**
   `access_policy_number` is read back and carried into dev's
   `vpc_service_controls.access_policy` by a protected tfvars hunk at
   release. The hunk carries a placeholder the variable's validation refuses,
   so a release that forgets to replace it plans nothing.
3. **Exactly two identities cross each perimeter**: `qip-infra-<env>`, which
   applies the platform root, and `qip-ci-<env>`, which builds, pushes and
   deploys, both in the environment's own project. The platform root refuses
   any other set at plan (a precondition on the perimeter), and the
   foundation publishes the pair as `perimeter_ingress_identities`.
4. **`qip-infra-<env>` holds `roles/accesscontextmanager.policyEditor` on the
   policy**, granted only once `perimeter_editors_ready` is true. The identity
   is created by `scripts/bootstrap-deploy.sh` after the foundation's first
   apply, and IAM refuses a grant to an account that does not exist; the
   owner re-applies the foundation with the flag on after the trust bundle
   is rendered (33.272). Until then `controls_not_applied` reports the wait.
5. **First enable in dry run, then enforced, never back** (33.296). Each
   environment's first perimeter runs in dry run for seven days; a second
   protected hunk then sets `enforced = true`. From then on 33.272's "never
   dry-run" governs: no change returns an enforced perimeter to dry run, and
   no environment's final state is dry run.
6. **Artifact Registry is restricted only beside its promotion rule**
   (R12-SEC-10055). The rule is derived in `security.tf`
   (`local.registry_in_perimeter`) from `registry_promotion_readers`, so the
   hunk that lists `artifactregistry.googleapis.com` brings the rule with it.

## What it costs

Nothing while idle: an access policy, an IAM binding and an API enablement
are free. The perimeter bills nothing either. What it can cost is a blocked
call, which is why the first enable is a dry run read from the audit log.

## What would make this wrong

- **The plan identity.** `qip-plan-<env>` (modules/cicd) runs `terraform
  plan` on branch pushes from outside the perimeter. It is neither of the two
  identities 33.272 admits, so once the perimeter is enforced its reads of
  the state bucket and of restricted services are refused, and it cannot
  read the perimeter itself without `policyReader` on the policy. The
  seven-day dry run will show it. This draft does not admit it: that would
  ease a ruling. It is raised as a decision for the owner before the
  enforcing hunk.
- **A later environment.** When test or stage is turned on, its CI account
  and Cloud Run service agent read dev's registry across the perimeter.
  `registry_promotion_readers` must name them in dev, and the later
  environment's own perimeter needs the matching egress, which no variable
  yet expresses.

## The paper-trading boundary

Untouched. The Terraform autonomy validation in `variables.tf`, the
composition roots' `AutonomyLevel::deployable`, and `qip-edge`'s `Cell`
constructors are not read or changed by anything here. A perimeter only
refuses calls.

## Gates

`terraform fmt -check`, `terraform validate` and `terraform test` in
`infrastructure/foundation` and `infrastructure/terraform`;
`cargo test -p qip-acceptance --test tenant_foundation`.
