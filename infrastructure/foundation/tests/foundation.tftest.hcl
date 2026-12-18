# The tenant foundation, planned (ADR 0118).
#
# Mocked provider, `command = plan`: no credential, no organisation, nothing
# created. The committed `terraform.tfvars` beside the root is loaded, so these
# runs plan the values the owner will apply — dev on, test/stage/prod off —
# and only the three runtime inputs below are invented.
#
# What each run guards, and the failure it is there for:
#   * a project without a budget is spend nobody is told about;
#   * a project without its labels is a line in the billing export nobody can
#     attribute;
#   * a folder without the key-creation policy lets the one credential this
#     repository forbids be minted in the seed, which no platform-root policy
#     covers;
#   * prod switched on by default would give the one environment every
#     workflow refuses a billing project of its own.

mock_provider "google" {
  mock_resource "google_project" {
    defaults = {
      number = "123456789012"
    }
  }
  mock_resource "google_folder" {
    defaults = {
      folder_id = "987654321098"
      name      = "folders/987654321098"
    }
  }
}

variables {
  org_id             = "111122223333"
  billing_account_id = "0A1B2C-3D4E5F-6A7B8C"
  prefix             = "qip-harness"
}

run "dev_is_the_only_environment_with_a_project_and_prod_is_off" {
  command = plan

  assert {
    condition     = keys(google_project.environment) == ["dev"]
    error_message = "The committed tfvars should create exactly one environment project, dev; got ${jsonencode(keys(google_project.environment))}."
  }

  assert {
    condition     = google_project.environment["dev"].project_id == "qip-harness-dev"
    error_message = "dev's project id is not <prefix>-dev."
  }

  assert {
    condition     = !contains(keys(google_project.environment), "prod") && var.environments["prod"].enabled == false
    error_message = "prod has a project by default. It is declared and off until a person turns it on."
  }

  assert {
    condition     = google_project.environment["dev"].deletion_policy == "PREVENT" && google_project.seed.deletion_policy == "PREVENT"
    error_message = "A project this root holds can be deleted by a plan; its id could never be reused."
  }

  assert {
    condition     = google_project.environment["dev"].auto_create_network == false
    error_message = "dev would be created with a default VPC."
  }

  # The folder's id is unknown until it exists, so membership is asserted
  # through what is known at plan time: one folder, under the organisation,
  # and no project left at the organisation's top level.
  assert {
    condition     = length(google_folder.platform) == 1 && google_folder.platform[0].parent == "organizations/111122223333"
    error_message = "In org mode exactly one platform folder is planned, under the organisation."
  }

  assert {
    condition     = google_project.environment["dev"].org_id == null && google_project.seed.org_id == null
    error_message = "A project is planned at the organisation's top level instead of in the platform folder."
  }
}

run "every_project_carries_the_four_labels" {
  command = plan

  assert {
    condition = alltrue([
      for project in concat(values(google_project.environment), [google_project.seed]) :
      alltrue([for key in ["owner", "environment", "cost-center", "managed-by"] : contains(keys(project.labels), key)])
    ])
    error_message = "A project is missing one of owner, environment, cost-center, managed-by."
  }

  assert {
    condition     = google_project.environment["dev"].labels["environment"] == "dev" && google_project.seed.labels["environment"] == "seed"
    error_message = "The environment label does not name the project's environment."
  }

  assert {
    condition     = google_project.environment["dev"].labels["managed-by"] == "terraform"
    error_message = "managed-by is not terraform."
  }

  assert {
    condition     = google_project.environment["dev"].labels["owner"] == "research-desk" && google_project.environment["dev"].labels["cost-center"] == "qip-platform"
    error_message = "owner/cost-center do not carry the committed values."
  }
}

run "every_project_has_its_own_budget_at_fifty_ninety_and_one_hundred_percent" {
  command = plan

  # Premise: there is more than one project, so "one budget each" is not
  # satisfied by a single budget across the account.
  assert {
    condition     = length(google_project.environment) + 1 == 2
    error_message = "Premise: the seed and dev are the two projects planned."
  }

  assert {
    condition     = toset(keys(google_billing_budget.project)) == toset(["seed", "dev"])
    error_message = "Budgets planned for ${jsonencode(keys(google_billing_budget.project))}; every project needs exactly one."
  }

  assert {
    condition = alltrue([
      for budget in values(google_billing_budget.project) :
      [for rule in budget.threshold_rules : rule.threshold_percent] == [0.5, 0.9, 1.0]
    ])
    error_message = "A budget does not alert at 50/90/100%."
  }

  assert {
    condition = alltrue([
      for budget in values(google_billing_budget.project) :
      length(budget.budget_filter[0].projects) == 1
    ])
    error_message = "A budget is filtered to more or fewer than one project, so its alert cannot name who spent."
  }

  assert {
    condition     = google_billing_budget.project["dev"].amount[0].specified_amount[0].units == "100"
    error_message = "dev's budget is not the committed 100."
  }
}

run "the_folder_refuses_service_account_keys_and_the_other_baseline_policies" {
  command = plan

  # Every control this root owns switched on, so the one line left in
  # `controls_not_applied` is the optional domain restriction. The committed
  # value of `perimeter_editors_ready` is false (it waits on the platform
  # identities); the run below holds what that reports.
  variables {
    perimeter_editors_ready = true
  }

  assert {
    condition     = google_org_policy_policy.boolean["iam.disableServiceAccountKeyCreation"].spec[0].rules[0].enforce == "TRUE"
    error_message = "The folder does not enforce iam.disableServiceAccountKeyCreation."
  }

  assert {
    condition     = google_org_policy_policy.boolean["storage.uniformBucketLevelAccess"].spec[0].rules[0].enforce == "TRUE"
    error_message = "The folder does not enforce uniform bucket-level access."
  }

  assert {
    condition     = google_org_policy_policy.vm_external_ip[0].spec[0].rules[0].deny_all == "TRUE"
    error_message = "The folder does not deny external IPs on VMs."
  }

  assert {
    condition     = google_org_policy_policy.boolean["compute.requireShieldedVm"].spec[0].rules[0].enforce == "TRUE"
    error_message = "The folder does not require Shielded VMs."
  }

  assert {
    condition     = length(google_org_policy_policy.resource_locations) == 1 && toset(google_org_policy_policy.resource_locations[0].spec[0].rules[0].values[0].allowed_values) == toset(["in:us-locations", "in:eu-locations"])
    error_message = "The folder does not restrict resource locations to the US and EU groups."
  }

  assert {
    condition     = length(google_org_policy_policy.allowed_member_domains) == 0
    error_message = "Domain-restricted sharing is set without any customer id; it is optional and off by default."
  }

  assert {
    condition     = length(output.controls_not_applied) == 1
    error_message = "With an organisation and the policies on, only the optional domain restriction should be listed as not applied: ${jsonencode(output.controls_not_applied)}."
  }
}

run "domain_restricted_sharing_is_set_when_a_customer_id_is_named" {
  command = plan

  variables {
    allowed_policy_member_customer_ids = ["C0abc1234"]
  }

  assert {
    condition     = google_org_policy_policy.allowed_member_domains[0].spec[0].rules[0].values[0].allowed_values == tolist(["C0abc1234"])
    error_message = "The named customer id is not the policy's allowed value."
  }
}

run "no_org_mode_creates_no_folder_and_says_which_controls_are_missing" {
  command = plan

  variables {
    org_id = null
  }

  assert {
    condition     = length(google_folder.platform) == 0 && length(google_org_policy_policy.boolean) == 0 && length(google_org_policy_policy.vm_external_ip) == 0
    error_message = "No-org mode planned a folder or an organisation policy, neither of which has a parent to live on."
  }

  assert {
    condition     = google_project.environment["dev"].folder_id == null
    error_message = "No-org mode gave dev a folder."
  }

  # Admission half: the projects and budgets are still planned.
  assert {
    condition     = length(google_project.environment) == 1 && length(google_billing_budget.project) == 2
    error_message = "No-org mode stopped planning the project or its budgets."
  }

  assert {
    condition     = contains(output.controls_not_applied, "iam.disableServiceAccountKeyCreation (the platform root still sets it per project)")
    error_message = "No-org mode does not say the folder's key-creation policy is absent."
  }
}

run "an_owner_without_policy_admin_can_turn_the_policies_off_and_is_told" {
  command = plan

  variables {
    org_policies_enabled = false
  }

  assert {
    condition     = length(google_org_policy_policy.boolean) == 0 && length(google_folder.platform) == 1
    error_message = "org_policies_enabled = false should keep the folder and drop only the policies."
  }

  assert {
    condition     = contains(output.controls_not_applied, "compute.vmExternalIpAccess")
    error_message = "The missing external-IP policy is not reported."
  }
}

run "a_prefix_that_would_overflow_a_project_id_is_refused" {
  command = plan

  variables {
    # 25 characters: `<prefix>-stage` would be 31, one over Google's limit.
    prefix = "abcdefghijklmnopqrstuvwxy"
  }

  expect_failures = [var.prefix]
}

run "a_prefix_ending_in_a_hyphen_is_refused" {
  command = plan

  variables {
    prefix = "qip-"
  }

  expect_failures = [var.prefix]
}

run "an_environment_the_platform_does_not_know_is_refused" {
  command = plan

  variables {
    environments = {
      dev        = { enabled = true, budget_amount = 100 }
      test       = { enabled = false, budget_amount = 100 }
      stage      = { enabled = false, budget_amount = 100 }
      production = { enabled = false, budget_amount = 100 }
    }
  }

  expect_failures = [var.environments]
}

run "a_zero_budget_is_refused" {
  command = plan

  variables {
    environments = {
      dev   = { enabled = true, budget_amount = 0 }
      test  = { enabled = false, budget_amount = 100 }
      stage = { enabled = false, budget_amount = 100 }
      prod  = { enabled = false, budget_amount = 100 }
    }
  }

  expect_failures = [var.environments]
}

run "a_billing_account_in_the_wrong_shape_is_refused" {
  command = plan

  variables {
    billing_account_id = "billingAccounts/0A1B2C-3D4E5F-6A7B8C"
  }

  expect_failures = [var.billing_account_id]
}

run "a_label_carrying_an_address_is_refused" {
  command = plan

  variables {
    labels = {
      owner       = "someone@example.com"
      cost_center = "qip-platform"
    }
  }

  expect_failures = [var.labels]
}

# R12-SEC-9131: a hierarchical firewall policy on the folder, evaluated before
# any project's VPC rules, denying internet ingress and handing private and
# Google front-end ranges on to the project.
run "the_folder_carries_a_hierarchical_firewall_policy_that_denies_internet_ingress" {
  command = plan

  # The folder's id is computed, so under a mocked plan the policy's parent
  # and the association's target are unknown; their references to
  # google_folder.platform are held by qip-acceptance's infrastructure suite,
  # which reads the file. Here: both are planned, once each.
  assert {
    condition     = length(google_compute_firewall_policy.platform) == 1 && length(google_compute_firewall_policy_association.platform) == 1
    error_message = "The platform folder carries no hierarchical firewall policy and association (R12-SEC-9131)."
  }

  assert {
    condition = (
      google_compute_firewall_policy_rule.deny_internet_ingress_ipv4[0].action == "deny" &&
      contains(flatten([for m in google_compute_firewall_policy_rule.deny_internet_ingress_ipv4[0].match : m.src_ip_ranges]), "0.0.0.0/0") &&
      google_compute_firewall_policy_rule.deny_internet_ingress_ipv6[0].action == "deny" &&
      contains(flatten([for m in google_compute_firewall_policy_rule.deny_internet_ingress_ipv6[0].match : m.src_ip_ranges]), "::/0")
    )
    error_message = "The folder policy does not deny ingress from every IPv4 and IPv6 source."
  }

  # The delegation is evaluated first and never allows: it hands traffic to
  # the project's own rules, and covers none of the public internet.
  assert {
    condition = (
      google_compute_firewall_policy_rule.delegate_private_and_google[0].action == "goto_next" &&
      google_compute_firewall_policy_rule.delegate_private_and_google[0].priority < google_compute_firewall_policy_rule.deny_internet_ingress_ipv4[0].priority &&
      !contains(flatten([for m in google_compute_firewall_policy_rule.delegate_private_and_google[0].match : m.src_ip_ranges]), "0.0.0.0/0")
    )
    error_message = "The delegation rule must be goto_next, ahead of the deny, and must not cover 0.0.0.0/0."
  }
}

run "an_owner_without_firewall_policy_admin_can_turn_it_off_and_is_told" {
  command = plan

  variables {
    hierarchical_firewall_enabled = false
  }

  assert {
    condition     = length(google_compute_firewall_policy.platform) == 0 && length(google_compute_firewall_policy_association.platform) == 0 && length(google_folder.platform) == 1
    error_message = "hierarchical_firewall_enabled = false should keep the folder and drop only the firewall policy."
  }

  assert {
    condition     = contains(output.controls_not_applied, "hierarchical firewall policy (the platform root's network firewall policy still denies ingress per network)")
    error_message = "The missing hierarchical firewall policy is not reported."
  }
}

run "no_org_mode_plans_no_hierarchical_firewall_policy" {
  command = plan

  variables {
    org_id = null
  }

  assert {
    condition     = length(google_compute_firewall_policy.platform) == 0 && length(google_project_service.seed_compute) == 0
    error_message = "No-org mode planned a hierarchical firewall policy with no folder to hold it."
  }
}

# --- R12-SEC-9129, decision 33.272: the folder-scoped access policy ----------
#
# A perimeter needs a policy to live in. Without one created here, the
# platform root's `vpc_service_controls.access_policy` could only name a
# policy this repository did not create — an organisation-wide one another
# team may own — and the perimeter would sit in somebody else's object.

run "the_committed_foundation_plans_one_access_policy_scoped_to_the_platform_folder" {
  command = plan


  # Premise: org mode, the committed tfvars, nothing overridden.
  assert {
    condition     = length(google_folder.platform) == 1 && var.access_policy_enabled
    error_message = "Premise: the committed foundation is not in org mode with the access policy on."
  }

  assert {
    condition     = length(google_access_context_manager_access_policy.platform) == 1
    error_message = "The committed foundation plans no access policy, so no environment's perimeter has a policy of this repository's to sit in."
  }

  assert {
    condition     = google_access_context_manager_access_policy.platform[0].parent == "organizations/111122223333"
    error_message = "The access policy is not parented on the organisation."
  }

  # Scoped: an unscoped policy is the organisation's one policy, and a
  # perimeter there could cover projects this repository did not create.
  # The folder's id is assigned at apply, so a plan sees one scope whose
  # value is unknown; which folder it names is held by qip-acceptance's
  # tenant_foundation suite, which reads the expression.
  assert {
    condition     = length(google_access_context_manager_access_policy.platform[0].scopes) == 1
    error_message = "The access policy is not scoped to exactly one folder."
  }

  assert {
    condition     = length(google_project_service.seed_access_context_manager) == 1 && google_project_service.seed_access_context_manager[0].service == "accesscontextmanager.googleapis.com"
    error_message = "The Access Context Manager API is not enabled on the seed the root bills its calls to."
  }

  # 33.272: the ingress identities are exactly qip-ci-<env> and
  # qip-infra-<env>, and only for enabled environments.
  assert {
    condition = output.perimeter_ingress_identities == {
      dev = [
        "serviceAccount:qip-ci-dev@qip-harness-dev.iam.gserviceaccount.com",
        "serviceAccount:qip-infra-dev@qip-harness-dev.iam.gserviceaccount.com",
      ]
    }
    error_message = "The perimeter ingress identities are not exactly qip-ci-dev and qip-infra-dev: ${jsonencode(output.perimeter_ingress_identities)}."
  }

  # Committed: the editor grant waits on the identity existing, and the
  # wait is reported rather than inferred.
  assert {
    condition     = length(google_access_context_manager_access_policy_iam_member.perimeter_editor) == 0 && contains(output.controls_not_applied, "accesscontextmanager.policyEditor for qip-infra-<env> (the platform root cannot create its perimeter until perimeter_editors_ready is true)")
    error_message = "The committed foundation grants the editor role before the identity exists, or does not report the wait."
  }
}

run "once_the_platform_identities_exist_only_qip_infra_edits_the_policy" {
  command = plan


  variables {
    perimeter_editors_ready = true
  }

  assert {
    condition     = tolist(keys(google_access_context_manager_access_policy_iam_member.perimeter_editor)) == tolist(["dev"])
    error_message = "The editor grant is not exactly one, for dev: ${jsonencode(keys(google_access_context_manager_access_policy_iam_member.perimeter_editor))}."
  }

  assert {
    condition = (
      google_access_context_manager_access_policy_iam_member.perimeter_editor["dev"].member == "serviceAccount:qip-infra-dev@qip-harness-dev.iam.gserviceaccount.com"
      && google_access_context_manager_access_policy_iam_member.perimeter_editor["dev"].role == "roles/accesscontextmanager.policyEditor"
    )
    error_message = "The policy editor is someone other than qip-infra-dev, or holds another role."
  }
}

run "an_owner_without_policy_admin_can_turn_the_access_policy_off_and_is_told" {
  command = plan

  variables {
    access_policy_enabled   = false
    perimeter_editors_ready = true
  }

  assert {
    condition     = length(google_folder.platform) == 1 && length(google_access_context_manager_access_policy.platform) == 0 && length(google_access_context_manager_access_policy_iam_member.perimeter_editor) == 0
    error_message = "access_policy_enabled = false should keep the folder and drop the policy and every grant on it."
  }

  assert {
    condition     = contains(output.controls_not_applied, "VPC Service Controls access policy (no environment can have a perimeter)") && output.access_policy_number == null
    error_message = "A missing access policy is not reported, or a number is reported for a policy that does not exist."
  }
}

run "no_org_mode_plans_no_access_policy" {
  command = plan

  variables {
    org_id                  = null
    perimeter_editors_ready = true
  }

  assert {
    condition     = length(google_access_context_manager_access_policy.platform) == 0 && length(google_project_service.seed_access_context_manager) == 0 && length(google_access_context_manager_access_policy_iam_member.perimeter_editor) == 0
    error_message = "No-org mode planned an access policy, which has no organisation to live on."
  }

  assert {
    condition     = contains(output.controls_not_applied, "VPC Service Controls access policy (no environment can have a perimeter)")
    error_message = "No-org mode does not say the access policy is absent."
  }
}

# Decision 33.300: the R12-SEC-9132 release step reads the organisation's
# number from this output rather than from a person.
run "the_organisation_id_is_an_output_and_null_without_one" {
  command = plan

  assert {
    condition     = output.org_id == "111122223333"
    error_message = "org_id does not report the organisation the foundation was planned under."
  }
}

run "no_org_mode_reports_no_organisation_id" {
  command = plan

  variables {
    org_id = null
  }

  assert {
    condition     = output.org_id == null
    error_message = "No-org mode reports an organisation id."
  }
}

# Owner decision 33.304: the foundation creates the asset-change readers'
# two groups under the organisation's directory, named from its domain, and
# exports the addresses the release step copies into dev's PAM entitlement.
run "the_security_reader_and_approver_groups_are_created_and_exported" {
  command = plan

  override_data {
    target = data.google_organization.this[0]
    values = {
      domain                = "example.org"
      directory_customer_id = "C0harness"
    }
  }

  assert {
    condition = (
      keys(google_cloud_identity_group.security) == ["approvers", "readers"]
      && google_cloud_identity_group.security["readers"].parent == "customers/C0harness"
      && google_cloud_identity_group.security["approvers"].parent == "customers/C0harness"
      && google_cloud_identity_group.security["readers"].group_key[0].id == "qip-security-readers@example.org"
      && google_cloud_identity_group.security["approvers"].group_key[0].id == "qip-security-approvers@example.org"
    )
    error_message = "the foundation must create qip-security-readers and qip-security-approvers under the organisation's directory, named from its domain"
  }

  assert {
    condition = (
      output.security_readers_group == "group:qip-security-readers@example.org"
      && output.security_approvers_group == "group:qip-security-approvers@example.org"
    )
    error_message = "the foundation must export both group addresses as group:<address>, the form the PAM entitlement takes"
  }

  # A security group is one only Cloud Identity admins can change the
  # membership of, and the label is what makes it one; the API the groups
  # are created through is the seed's to enable.
  assert {
    condition = alltrue([
      for key in ["readers", "approvers"] :
      contains(keys(google_cloud_identity_group.security[key].labels), "cloudidentity.googleapis.com/groups.security")
    ])
    error_message = "each asset-change group must carry the cloudidentity.googleapis.com/groups.security label"
  }

  assert {
    condition     = google_project_service.seed_cloudidentity[0].service == "cloudidentity.googleapis.com"
    error_message = "the seed must enable cloudidentity.googleapis.com for the groups"
  }
}

run "no_organisation_creates_no_group_and_exports_null" {
  command = plan

  variables {
    org_id = null
  }

  assert {
    condition     = length(google_cloud_identity_group.security) == 0 && output.security_readers_group == null && output.security_approvers_group == null
    error_message = "with no organisation the foundation must create no group and export null addresses"
  }

  assert {
    condition     = length([for control in output.controls_not_applied : control if startswith(control, "security reader and approver groups")]) == 1
    error_message = "with no organisation controls_not_applied must say the security groups were not created"
  }
}

# Decision 33.323: each enabled environment's project grants PAM's
# organisation-level service agent its role, and nothing else does. Mutations:
# make the member `service-${var.org_id}@...` (a project-level form PAM does
# not use) or the role `roles/privilegedaccessmanager.admin`; each fails here.
run "each_enabled_project_grants_pam_its_organisation_level_service_agent" {
  command = plan

  assert {
    condition     = keys(google_project_iam_member.pam_service_agent) == ["dev"]
    error_message = "The PAM service agent is granted on a project other than the enabled ones: ${join(", ", keys(google_project_iam_member.pam_service_agent))}"
  }

  assert {
    condition     = google_project_iam_member.pam_service_agent["dev"].member == "serviceAccount:service-org-111122223333@gcp-sa-pam.iam.gserviceaccount.com"
    error_message = "The PAM grant names someone other than the organisation-level PAM service agent."
  }

  assert {
    condition     = google_project_iam_member.pam_service_agent["dev"].role == "roles/privilegedaccessmanager.serviceAgent"
    error_message = "The PAM service agent is granted a role other than roles/privilegedaccessmanager.serviceAgent."
  }
}

run "no_org_mode_grants_no_pam_service_agent" {
  command = plan

  variables {
    org_id = null
  }

  assert {
    condition     = length(google_project_iam_member.pam_service_agent) == 0
    error_message = "Without an organisation there is no organisation-level PAM agent to grant."
  }
}

# R12-SEC-9131, the egress half: the same folder policy carries a floor under
# every project's own egress rules. A rule that denied everything would pass
# the deny assertions alone, and one that delegated 0.0.0.0/0 would pass the
# delegation assertions alone, so each run checks both sides: the delegate
# rule names what the platform reaches and no wildcard, and the denies come
# after it and log.
run "the_folder_denies_and_logs_egress_outside_the_platform_allowlist" {
  command = plan

  assert {
    condition = (
      google_compute_firewall_policy_rule.deny_other_egress_ipv4[0].action == "deny" &&
      google_compute_firewall_policy_rule.deny_other_egress_ipv4[0].direction == "EGRESS" &&
      google_compute_firewall_policy_rule.deny_other_egress_ipv4[0].enable_logging == true &&
      contains(flatten([for m in google_compute_firewall_policy_rule.deny_other_egress_ipv4[0].match : m.dest_ip_ranges]), "0.0.0.0/0") &&
      google_compute_firewall_policy_rule.deny_other_egress_ipv6[0].action == "deny" &&
      google_compute_firewall_policy_rule.deny_other_egress_ipv6[0].enable_logging == true &&
      contains(flatten([for m in google_compute_firewall_policy_rule.deny_other_egress_ipv6[0].match : m.dest_ip_ranges]), "::/0")
    )
    error_message = "The folder does not deny and log egress to every other IPv4 and IPv6 destination (R12-SEC-9131)."
  }

  assert {
    condition = (
      google_compute_firewall_policy_rule.delegate_egress_to_the_platform_allowlist[0].action == "goto_next" &&
      google_compute_firewall_policy_rule.delegate_egress_to_the_platform_allowlist[0].direction == "EGRESS" &&
      google_compute_firewall_policy_rule.delegate_egress_to_the_platform_allowlist[0].priority < google_compute_firewall_policy_rule.deny_other_egress_ipv4[0].priority &&
      !contains(flatten([for m in google_compute_firewall_policy_rule.delegate_egress_to_the_platform_allowlist[0].match : m.dest_ip_ranges]), "0.0.0.0/0") &&
      !contains(flatten([for m in google_compute_firewall_policy_rule.delegate_egress_to_the_platform_allowlist[0].match : m.dest_ip_ranges]), "::/0")
    )
    error_message = "The egress delegation is not a goto_next ahead of the deny, or it names the whole internet."
  }

  assert {
    condition = alltrue([
      for range in ["10.0.0.0/8", "199.36.153.4/30", "140.82.112.0/20", "185.199.108.0/22"] :
      contains(flatten([for m in google_compute_firewall_policy_rule.delegate_egress_to_the_platform_allowlist[0].match : m.dest_ip_ranges]), range)
    ])
    error_message = "The egress delegation omits a range the platform reaches (private space, the Google API VIP, a GitHub block); the folder would deny a path the project rules allow."
  }
}

run "a_recorded_external_destination_is_delegated_and_nothing_else_is_added" {
  command = plan

  variables {
    hierarchical_firewall_egress_allowed_cidrs = {
      "venue-feed" = { cidr = "203.0.113.16/28", note = "a recorded venue range" }
    }
  }

  assert {
    condition     = contains(flatten([for m in google_compute_firewall_policy_rule.delegate_egress_to_the_platform_allowlist[0].match : m.dest_ip_ranges]), "203.0.113.16/28")
    error_message = "A recorded external egress range is not delegated by the folder."
  }

  assert {
    condition     = length(flatten([for m in google_compute_firewall_policy_rule.delegate_egress_to_the_platform_allowlist[0].match : m.dest_ip_ranges])) == 10
    error_message = "The delegation holds more than the five private/Google ranges, the four GitHub blocks and the one recorded destination."
  }
}

run "an_egress_allowance_wider_than_a_slash_24_is_refused" {
  command = plan

  variables {
    hierarchical_firewall_egress_allowed_cidrs = {
      "everything" = { cidr = "0.0.0.0/0", note = "the whole internet" }
    }
  }

  expect_failures = [var.hierarchical_firewall_egress_allowed_cidrs]
}

run "a_slash_16_egress_allowance_is_refused_too" {
  command = plan

  variables {
    hierarchical_firewall_egress_allowed_cidrs = {
      "wide" = { cidr = "203.0.0.0/16", note = "a range typed by hand" }
    }
  }

  expect_failures = [var.hierarchical_firewall_egress_allowed_cidrs]
}

# R12-SEC-9131 (decision 33.390): the release step's read-only check takes its
# policy id and name from these outputs, so they must exist where the policy
# does and be null where it does not.
run "the_firewall_policy_is_exported_for_the_post_deploy_check_and_null_when_off" {
  command = plan

  assert {
    condition     = output.firewall_policy_short_name == "qip-harness-platform"
    error_message = "The firewall policy's short name is not exported as <prefix>-platform."
  }
}

run "no_firewall_policy_exports_null_outputs" {
  command = plan

  variables {
    hierarchical_firewall_enabled = false
  }

  assert {
    condition     = output.firewall_policy_id == null && output.firewall_policy_short_name == null
    error_message = "A foundation without the firewall policy exports a policy id or name."
  }
}
