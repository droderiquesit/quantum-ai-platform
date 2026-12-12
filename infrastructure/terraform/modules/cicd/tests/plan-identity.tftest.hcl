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
  default_branch    = "main"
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
      !can(regex("(?i)admin|editor|owner|writer|\\.user$|developer|creator|operator|accessor|signer|serviceAccountUser|objectUser|^roles/(viewer|browser)$", role))
    ])
    error_message = "The plan account holds a role that can change what a plan describes: ${join(", ", keys(google_project_iam_member.plan_roles))}"
  }

  assert {
    condition     = contains(keys(google_project_iam_member.plan_roles), "roles/compute.viewer") && contains(keys(google_project_iam_member.plan_roles), "roles/iam.securityReviewer")
    error_message = "The plan account cannot refresh the resources it plans without its viewer roles."
  }

  assert {
    condition     = alltrue([for permission in google_project_iam_custom_role.plan_reads.permissions : can(regex("\\.(get|list)$", permission)) || permission == "bigquery.jobs.create"])
    error_message = "The plan account's custom role carries a permission that writes."
  }

  assert {
    condition     = google_service_account_iam_member.plan_impersonation.role == "roles/iam.workloadIdentityUser"
    error_message = "The plan account is reached through a role other than workloadIdentityUser."
  }
}

run "the_pool_still_admits_only_branch_refs_of_this_repository" {
  command = plan

  assert {
    # The repository and branch terms come first and unchanged; every term
    # after them is one more refusal of an agent actor (ADR 0718 decision 2),
    # so the condition can only have narrowed. Until 2026-12-10 this was an
    # equality with the two terms alone.
    condition = startswith(google_iam_workload_identity_pool_provider.github.attribute_condition, "attribute.repository == 'example/example' && attribute.ref.startsWith('refs/heads/') && ") && alltrue([
      for term in slice(split(" && ", google_iam_workload_identity_pool_provider.github.attribute_condition), 2, length(split(" && ", google_iam_workload_identity_pool_provider.github.attribute_condition))) :
      startswith(term, "!attribute.actor.matches(")
    ])
    error_message = "The provider's condition changed; a plan identity must not widen the pool to a pull request's ref (ADR 0231), and every term after the repository and branch terms must refuse an agent actor."
  }
}

# The admitting runs above are paired with a refusal: a repository that is not
# owner/name is refused, so the pool's `attribute.repository` condition can
# never be built from a value that widens it.
run "a_repository_that_is_not_owner_slash_name_is_refused" {
  command = plan

  variables {
    github_repository = "example"
  }

  expect_failures = [var.github_repository]
}
