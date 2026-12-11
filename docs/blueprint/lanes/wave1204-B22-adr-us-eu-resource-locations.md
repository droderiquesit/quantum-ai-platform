# ADR (number to be assigned): Resources are created only in the United States and the European Union: the platform folder enforces gcp.resourceLocations and compute.requireShieldedVm, and each environment's project narrows to the locations its own tfvars name

- **Status**: Proposed. Drafted by wave 1204 lane B22 on 2026-12-10. The
  orchestrator numbers it; a lane does not claim an ADR number.
- **Follows**: the owner's ruling of 2026-10-31 on R12-GOV-10004
  (ADR_THEN_IMPLEMENT, `docs/blueprint/owner-decisions-2026-10-31.md`
  decision 14; verbatim ruling, closure and skeptic in
  `docs/blueprint/lanes/wave1031-owner-rulings-2-2026-10-31.json`). Where the
  skeptic corrected the ruling, this record follows the skeptic.
- **Rows**: R12-GOV-10004.

## Context

R12-GOV-10004 asks that Organization Policy hold the platform's guardrails
where no project-level actor can remove them. The key-creation and key-upload
policies and the external-address policy already sit on the platform folder
(`infrastructure/foundation/main.tf`). Two were missing at the folder:
`compute.requireShieldedVm`, which existed only on the project, where a
project owner can delete it, and `gcp.resourceLocations`, which existed at no
scope.

The ruling set the residency to the United States and the European Union, the
two places the committed environments name: dev runs in `us-east4`; test,
stage and prod in `europe-west2`; buckets default to the `EU` multi-region.
The skeptic found that three committed resources use `global`, which is in
neither set:

1. `modules/observability/logging.tf` `google_logging_project_bucket_config.workloads`,
   which held every environment's workload logs;
2. `security.tf` the PAM entitlement;
3. `modules/public-edge/main.tf` the Certificate Manager map.

## Decision

1. **The folder enforces the set.** `infrastructure/foundation/main.tf`
   declares `google_org_policy_policy.resource_locations` on the platform
   folder with `allowed_values = ["in:us-locations", "in:eu-locations"]`
   (the variable's default, and nothing else), and `compute.requireShieldedVm`
   is a member of the folder's boolean set. Both are gated on
   `local.policies_applied` and named in `controls_not_applied` in no-org
   mode.
2. **`global` is admitted only for configuration that cannot be regional.**
   The PAM entitlement and the Certificate Manager map hold configuration,
   not data, and have no regional form. Nothing that holds data may name
   `global`.
3. **The workload log bucket moves into the set.** It takes the
   environment's region (`log_bucket_location = var.region`), and its id
   carries the location, because a deleted log bucket's id stays reserved for
   seven days. The first apply after this change replaces the `global`
   bucket; its logs are lost once Google's deletion window passes. That is
   the move the ruling ordered, stated here so it is not a surprise.
4. **A test refuses data outside the set.**
   `qip-acceptance` `infrastructure.rs::no_data_bearing_resource_sits_in_global_or_outside_the_united_states_and_european_union`
   reads every storage bucket, log bucket, BigQuery dataset, Spanner
   instance, Artifact Registry repository, Cloud SQL and Memorystore instance
   under `infrastructure/`, refuses `global` or any location outside the set,
   refuses an unreviewed location expression, and checks every committed
   value the reviewed expressions take.
5. **Each project narrows further.** A project-scope
   `gcp.resourceLocations` names the locations the environment's own tfvars
   list: dev both groups (it runs in the US and its buckets are EU); test,
   stage and prod `in:eu-locations`. It lives in protected paths
   (`infrastructure/terraform/variables.tf`, the tfvars), so it ships as
   `docs/blueprint/lanes/wave1204-B22-R12-GOV-10004-protected.patch` for a
   person to apply.

## What this does not do

- It applies nothing. The folder policies take effect when the owner runs
  `scripts/bootstrap-foundation.sh`; until then a plan of the foundation root
  is the evidence, and the row stays open.
- It does not relax any policy, add a dependency, or touch a paper-trading
  layer.

## What would make this wrong

A data-bearing service the platform needs that Google offers only in
`global` or outside the set. Then this record is amended with that service
named, not bypassed with a wider folder list.
