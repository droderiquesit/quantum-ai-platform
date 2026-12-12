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
# Mocked provider, `command = plan`: nothing is created. Each member is the
# pool's name, unknown at plan, followed by its key, which the module builds in
# `local.member_keys` and `terraform_data.impersonation_is_judged` carries, so
# the keys are asserted here and qip-acceptance's workload_identity.rs holds
# that each member is the pool's name and its key and nothing else.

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
  command = plan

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

  # The members are the pool's name and then these keys; the pool's name is
  # unknown at plan, so the keys are read where the module builds them.
  # qip-acceptance's workload_identity.rs holds that each member is the
  # pool's name followed by its key and nothing else.
  assert {
    condition = alltrue([
      for key in concat(
        values(terraform_data.impersonation_is_judged.input.ci),
        values(terraform_data.impersonation_is_judged.input.infra),
        [terraform_data.impersonation_is_judged.input.plan],
      ) :
      can(regex("^attribute\\.workflow_file/[a-z-]+\\.yml$", key))
    ])
    error_message = "A workloadIdentityUser member is keyed on something other than one workflow file (attribute.workflow, attribute.repository, or a ref)."
  }

  assert {
    condition     = terraform_data.impersonation_is_judged.input.ci == { "deploy.yml" = "attribute.workflow_file/deploy.yml", "vendor.yml" = "attribute.workflow_file/vendor.yml" } && keys(terraform_data.impersonation_is_judged.input.infra) == ["drift.yml", "fleet.yml", "image.yml", "infra.yml"] && terraform_data.impersonation_is_judged.input.plan == "attribute.workflow_file/plan.yml"
    error_message = "An account is reached from a workflow file other than its own."
  }

  assert {
    condition     = toset(keys(google_service_account_iam_member.github_impersonation)) == toset(keys(terraform_data.impersonation_is_judged.input.ci)) && toset(keys(google_service_account_iam_member.infra_impersonation)) == toset(keys(terraform_data.impersonation_is_judged.input.infra))
    error_message = "A member exists for a file that has no key, or a key has no member."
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
