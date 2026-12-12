# R12-GOV-10005, owner decision 33.312: the infra account's PAM role is
# exactly the verbs `google_privileged_access_manager_entitlement` calls, and
# is bound to the infra account and nobody else.
#
# Mocked provider, `command = plan`: nothing is created. Mutations that must
# fail this file: drop `entitlements.create` (the set differs); add a
# wildcard such as `privilegedaccessmanager.*` (the set differs, and the
# wildcard assertion names it); make the environment validation `true` (the
# refusal run admits `pre-prod`). The binding's member and role are values
# Google assigns, unknown at plan, and this repository's harnesses only plan;
# qip-acceptance's
# `the_infra_identity_can_create_the_pam_entitlements_an_environment_declares`
# reads the binding instead, and fails if its role is swapped.

mock_provider "google" {}
variables {
  project_id        = "cicd-entitlements-harness"
  environment       = "dev"
  github_repository = "example/example"
  # Every identity is keyed on its workflow file at this branch (33.321).
  default_branch = "main"
}

run "the_infra_entitlement_role_is_exactly_the_verbs_the_entitlement_resource_calls" {
  command = plan

  assert {
    condition = toset(google_project_iam_custom_role.infra_entitlements.permissions) == toset([
      "privilegedaccessmanager.entitlements.create",
      "privilegedaccessmanager.entitlements.delete",
      "privilegedaccessmanager.entitlements.get",
      "privilegedaccessmanager.entitlements.list",
      "privilegedaccessmanager.entitlements.update",
      "privilegedaccessmanager.operations.get",
    ])
    error_message = "The infra account's PAM role is not exactly entitlements.{create,delete,get,list,update} and operations.get: ${join(", ", google_project_iam_custom_role.infra_entitlements.permissions)}"
  }

  assert {
    condition     = length(google_project_iam_custom_role.infra_entitlements.permissions) == length(toset(google_project_iam_custom_role.infra_entitlements.permissions))
    error_message = "The infra account's PAM role lists a permission twice."
  }

  assert {
    condition     = alltrue([for permission in google_project_iam_custom_role.infra_entitlements.permissions : !strcontains(permission, "*")])
    error_message = "The infra account's PAM role carries a wildcard."
  }

  assert {
    condition     = google_project_iam_custom_role.infra_entitlements.role_id == "qipInfraEntitlements_dev"
    error_message = "The PAM role's id is not per environment."
  }

}

# The refusing half: an environment outside the four is refused by the
# variable, naming it, because it is written into every custom role id here.
run "an_environment_the_role_id_cannot_hold_is_refused" {
  command = plan

  variables {
    environment = "pre-prod"
  }

  expect_failures = [var.environment]
}
