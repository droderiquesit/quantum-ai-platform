# R12-CICD-9103: the plan-only identity can read and cannot write, and the
# pool still refuses everything but a branch of this repository.
#
# Mocked provider, `command = plan`: nothing is created. Each refusal is
# paired with the admission of the same shape.

mock_provider "google" {}

variables {
  project_id        = "cicd-plan-harness"
  environment       = "dev"
  github_repository = "example/example"
}

run "the_plan_account_holds_read_roles_only_and_is_impersonated_through_the_pool" {
  command = plan

  assert {
    condition     = length(google_project_iam_member.plan_roles) > 0
    error_message = "Premise: the plan account is granted at least one role."
  }

  assert {
    condition = alltrue([
      for role in keys(google_project_iam_member.plan_roles) :
      !can(regex("(?i)admin|editor|owner|writer|\\.user$|developer|creator|operator", role))
    ])
    error_message = "The plan account holds a role that can change what a plan describes: ${join(", ", keys(google_project_iam_member.plan_roles))}"
  }

  assert {
    condition     = contains(keys(google_project_iam_member.plan_roles), "roles/viewer")
    error_message = "The plan account cannot refresh the resources it plans without roles/viewer."
  }

  assert {
    condition     = google_service_account_iam_member.plan_impersonation.role == "roles/iam.workloadIdentityUser"
    error_message = "The plan account is reached through a role other than workloadIdentityUser."
  }
}

run "the_pool_still_admits_only_branch_refs_of_this_repository" {
  command = plan

  assert {
    condition     = google_iam_workload_identity_pool_provider.github.attribute_condition == "attribute.repository == 'example/example' && attribute.ref.startsWith('refs/heads/')"
    error_message = "The provider's condition changed; a plan identity must not widen the pool to a pull request's ref (ADR 0231)."
  }
}
