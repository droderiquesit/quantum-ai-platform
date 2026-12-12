# Decision 33.321: every account the pipeline's pool can reach is reached
# only from its own workflow file, as the default branch holds it.
#
# The members were keyed on the token's `workflow` claim, which is the file's
# `name:` line. A branch push of a new file declaring `name: infra` and
# `id-token: write` therefore minted the infrastructure account
# (secretmanager.admin, projectIamAdmin) with no guard step anywhere in it,
# and the plan account was bound to the whole repository and read the state
# bucket.
#
# Mocked provider, `command = apply`: nothing real is created. Applying the
# mock gives the pool a name, so the members can be read whole.

mock_provider "google" {
  mock_resource "google_service_account" {
    defaults = {
      name = "projects/cicd-binding-harness/serviceAccounts/qip-mock@cicd-binding-harness.iam.gserviceaccount.com"
    }
  }
  mock_resource "google_iam_workload_identity_pool" {
    defaults = {
      name = "projects/123456789/locations/global/workloadIdentityPools/qip-github-dev"
    }
  }
}
variables {
  project_id        = "cicd-binding-harness"
  environment       = "dev"
  github_repository = "example/example"
  default_branch    = "main"
}

run "every_member_is_keyed_on_a_workflow_file_at_the_default_branch" {
  command = apply

  assert {
    condition     = !contains(keys(google_iam_workload_identity_pool_provider.github.attribute_mapping), "attribute.workflow")
    error_message = "The token's workflow claim (the file's `name:`) is mapped, so a member could be keyed on a name whoever pushes a file chooses."
  }

  assert {
    condition = google_iam_workload_identity_pool_provider.github.attribute_mapping["attribute.workflow_file"] == join("", concat(
      [for file in ["deploy.yml", "vendor.yml", "drift.yml", "fleet.yml", "image.yml", "infra.yml", "plan.yml"] :
        "assertion.job_workflow_ref == 'example/example/.github/workflows/${file}@refs/heads/main' ? '${file}' : "
      ],
      ["'none'"],
    ))
    error_message = "attribute.workflow_file is not the bound file at refs/heads/main read from job_workflow_ref, and none otherwise: ${google_iam_workload_identity_pool_provider.github.attribute_mapping["attribute.workflow_file"]}"
  }

  assert {
    condition = alltrue([
      for member in concat(
        [for binding in google_service_account_iam_member.github_impersonation : binding.member],
        [for binding in google_service_account_iam_member.infra_impersonation : binding.member],
        [google_service_account_iam_member.plan_impersonation.member],
      ) :
      can(regex("^principalSet://iam\\.googleapis\\.com/[^ ]+/attribute\\.workflow_file/[a-z-]+\\.yml$", member))
    ])
    error_message = "A workloadIdentityUser member is keyed on something other than one workflow file (attribute.workflow, attribute.repository, or a ref)."
  }

  assert {
    condition     = toset([for binding in google_service_account_iam_member.github_impersonation : regex("[^/]+$", binding.member)]) == toset(["deploy.yml", "vendor.yml"]) && toset([for binding in google_service_account_iam_member.infra_impersonation : regex("[^/]+$", binding.member)]) == toset(["drift.yml", "fleet.yml", "image.yml", "infra.yml"]) && endswith(google_service_account_iam_member.plan_impersonation.member, "/attribute.workflow_file/plan.yml")
    error_message = "An account is reached from a workflow file other than its own."
  }
}

# The refusing half: a default branch that is a pattern or carries a quote is
# refused, because it is written into the CEL literal the members rest on.
run "a_default_branch_that_is_a_pattern_or_could_close_the_literal_is_refused" {
  command = plan

  variables {
    default_branch = "main' || true || '"
  }

  expect_failures = [var.default_branch]
}
