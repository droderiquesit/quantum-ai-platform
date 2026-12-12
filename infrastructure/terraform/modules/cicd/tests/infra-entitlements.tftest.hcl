# R12-GOV-10005, owner decision 33.312: the infra account's PAM role is
# exactly the verbs `google_privileged_access_manager_entitlement` calls, and
# is bound to the infra account and nobody else.
#
# Mocked provider, `command = plan`: nothing is created. Mutations that must
# fail this file: drop `entitlements.create` (the set differs); add a
# wildcard such as `privilegedaccessmanager.*` (the set differs, and the
# wildcard assertion names it); swap in `roles/privilegedaccessmanager.admin`
# for the binding's role (the binding assertion).

mock_provider "google" {
  # Shapes the provider validates on apply, so the apply run below gets as
  # far as the binding. Every account mocks to the infra account's name;
  # only the binding's member and role are read.
  mock_resource "google_service_account" {
    defaults = {
      name  = "projects/cicd-entitlements-harness/serviceAccounts/qip-infra-dev@cicd-entitlements-harness.iam.gserviceaccount.com"
      email = "qip-infra-dev@cicd-entitlements-harness.iam.gserviceaccount.com"
    }
  }
  mock_resource "google_project_iam_custom_role" {
    defaults = {
      id = "projects/cicd-entitlements-harness/roles/qipInfraEntitlements_dev"
    }
  }
}
variables {
  project_id        = "cicd-entitlements-harness"
  environment       = "dev"
  github_repository = "example/example"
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

# The binding's member and role are values Google assigns, unknown at plan,
# so this run applies against the mocked provider (as the network and
# public-edge harnesses do) with the two values fixed. Nothing real exists.
run "the_infra_entitlement_role_is_bound_to_the_infra_account_alone" {
  command = apply

  assert {
    condition     = google_project_iam_member.infra_entitlements.member == "serviceAccount:qip-infra-dev@cicd-entitlements-harness.iam.gserviceaccount.com" && google_project_iam_member.infra_entitlements.role == "projects/cicd-entitlements-harness/roles/qipInfraEntitlements_dev"
    error_message = "The PAM role is bound to someone other than the infra account, or the infra account is bound to another role in its place."
  }
}
