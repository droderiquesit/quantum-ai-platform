output "folder_id" {
  description = "The platform folder's numeric id, or null in no-org mode."
  value       = local.folder_id
}

output "seed_project_id" {
  description = "The seed project, which holds this root's state and nothing that runs."
  value       = google_project.seed.project_id
}

output "state_bucket" {
  description = "This root's state bucket, in the seed project."
  value       = local.state_bucket
}

# What `scripts/bootstrap-foundation.sh` records into
# `infrastructure/environments/<env>/terraform.tfvars` and the environment's
# GitOps manifests. The number is the one value the repository cannot know
# before the project exists, and the workflows cannot authenticate without it.
output "projects" {
  description = "Each enabled environment's project id and number."
  value = {
    for name, project in google_project.environment : name => {
      project_id     = project.project_id
      project_number = project.number
    }
  }
}

output "budgets" {
  description = "The monthly budget amount held on each project, keyed by environment (and `seed`)."
  value       = { for name, budget in local.budgeted : budget.project_id => budget.amount }
}

# Said rather than inferred: in no-org mode, or without the policy-admin role,
# these controls are simply absent, and a reader of the apply should see the
# list rather than assume the folder's guarantees hold.
output "controls_not_applied" {
  description = "Organisation-level controls this apply did not set, and why."
  value = concat(
    local.org_mode ? [] : ["platform folder: no organisation (no-org mode); projects have no parent"],
    local.org_mode ? [] : ["security reader and approver groups: no Cloud Identity directory (no-org mode); the asset-change-reader entitlement keeps its placeholders and dev's plan refuses them"],
    local.policies_applied ? [] : [
      "iam.disableServiceAccountKeyCreation (the platform root still sets it per project)",
      "iam.disableServiceAccountKeyUpload (the platform root still sets it per project)",
      "storage.uniformBucketLevelAccess",
      "compute.skipDefaultNetworkCreation (projects are still created with auto_create_network = false)",
      "compute.vmExternalIpAccess",
      "compute.requireShieldedVm (the platform root still sets it per project)",
      "gcp.resourceLocations",
    ],
    local.policies_applied && length(var.allowed_policy_member_customer_ids) > 0 ? [] : ["iam.allowedPolicyMemberDomains (optional; no customer ids given)"],
    local.firewall_applied ? [] : ["hierarchical firewall policy (the platform root's network firewall policy still denies ingress per network)"],
    local.access_policy_applied ? [] : ["VPC Service Controls access policy (no environment can have a perimeter)"],
    local.access_policy_applied && var.perimeter_editors_ready ? [] : ["accesscontextmanager.policyEditor for qip-infra-<env> (the platform root cannot create its perimeter until perimeter_editors_ready is true)"],
  )
}

# What the dev tfvars hunk of decision 33.272 carries into the platform root's
# `vpc_service_controls.access_policy`: the policy's number, null where no
# policy was created. Read back with
# `terraform -chdir=infrastructure/foundation output -raw access_policy_number`.
output "access_policy_number" {
  description = "The folder-scoped access policy's number, or null where none is created."
  value       = local.access_policy_applied ? google_access_context_manager_access_policy.platform[0].name : null
}

# The exact ingress identities each environment's perimeter admits
# (decision 33.272), for the same tfvars hunk.
output "perimeter_ingress_identities" {
  description = "Per enabled environment, the two service accounts its perimeter admits: qip-ci-<env> and qip-infra-<env>."
  value       = local.perimeter_ingress
}

# The organisation the foundation was applied under, or null in no-org mode.
# Read back at release by the R12-SEC-9132 dev hunk (decision 33.300), which
# names the SCC notification service agent by this number:
# `terraform -chdir=infrastructure/foundation output -raw org_id`. It is a
# runtime input and is never committed (variables.tf says why); an output
# is the one place it can be read from without a person retyping it.
output "org_id" {
  description = "The organisation id the foundation was applied under, or null in no-org mode."
  value       = var.org_id
}

# Owner decision 33.304: the two addresses the release step copies into the
# platform root's dev `pam_entitlements["asset-change-reader"]`, in place of
# group:QIP_SECURITY_READERS and group:QIP_SECURITY_APPROVERS. Null with no
# organisation, where no group exists.
output "security_readers_group" {
  description = "The group that may request the asset-change-reader PAM entitlement, as group:<address>, or null with no organisation."
  value       = local.org_mode ? "group:${google_cloud_identity_group.security["readers"].group_key[0].id}" : null
}

output "security_approvers_group" {
  description = "The group that may approve the asset-change-reader PAM entitlement, as group:<address>, or null with no organisation."
  value       = local.org_mode ? "group:${google_cloud_identity_group.security["approvers"].group_key[0].id}" : null
}

# The folder's hierarchical firewall policy (R12-SEC-9131, decision 33.390),
# for the release step's read-only check. `name` is the policy's numeric id,
# which `gcloud compute firewall-policies rules list --firewall-policy` takes
# with `--organization`. Null where the policy was not applied
# (`controls_not_applied` says why).
output "firewall_policy_id" {
  description = "The folder firewall policy's numeric id, or null where none is applied."
  value       = local.firewall_applied ? google_compute_firewall_policy.platform[0].name : null
}

output "firewall_policy_short_name" {
  description = "The folder firewall policy's short name, or null where none is applied."
  value       = local.firewall_applied ? google_compute_firewall_policy.platform[0].short_name : null
}
