# R12-SEC-10201, ADR 0718 decisions 2 and 3: the pipeline's federation
# refuses a token whose actor is an agent, and each write-capable account is
# reachable only from the named workflows that run the dispatch judge.
#
# Mocked provider, `command = plan`: nothing is created. The terms are read
# off the provider resource, not the locals, so a condition that dropped them
# fails here.

mock_provider "google" {}
variables {
  project_id        = "cicd-actor-harness"
  environment       = "dev"
  github_repository = "example/example"
  default_branch    = "main"
}

run "the_provider_refuses_every_agent_actor_pattern_and_keeps_the_repository_and_branch_terms" {
  command = plan

  assert {
    # The repository and branch terms first, the actor refusals last; a
    # term another change adds between them is not this test's to pin.
    condition     = startswith(google_iam_workload_identity_pool_provider.github.attribute_condition, "attribute.repository == 'example/example' && attribute.ref.startsWith('refs/heads/') && ") && endswith(google_iam_workload_identity_pool_provider.github.attribute_condition, " && !attribute.actor.matches('(?i)^.*[[]bot[]]$') && !attribute.actor.matches('(?i)^claude.*$')")
    error_message = "The provider's condition is not the repository term, the branch term and one refusal per agent actor pattern in scripts/agent-policy.json: ${google_iam_workload_identity_pool_provider.github.attribute_condition}"
  }

  assert {
    condition     = google_iam_workload_identity_pool_provider.github.attribute_mapping["attribute.actor"] == "assertion.actor"
    error_message = "attribute.actor is not mapped from the token's actor claim; a condition naming an unmapped attribute is refused at apply."
  }
}

# Each binding's member is built from the pool's computed name, unknown at
# plan; qip-acceptance's workload_identity.rs holds the member text.
run "each_write_capable_account_is_bound_to_named_judged_workflows_only" {
  command = plan

  assert {
    condition     = toset(keys(google_service_account_iam_member.github_impersonation)) == toset(["deploy.yml", "vendor.yml"])
    error_message = "The CI account is bound to workflows other than deploy and vendor."
  }

  assert {
    condition     = toset(keys(google_service_account_iam_member.infra_impersonation)) == toset(["drift.yml", "fleet.yml", "image.yml", "infra.yml"])
    error_message = "The infrastructure account is bound to workflows other than drift, fleet, image and infra."
  }
}

# The refusing half the plan harness requires of every file: the repository
# the condition's first term is built from is validated, so a value carrying
# a quote, which could close the CEL literal and append its own disjunct past
# every actor refusal, stops the plan.
run "a_repository_that_could_close_the_condition_literal_is_refused" {
  command = plan

  variables {
    github_repository = "example/example' || true || '"
  }

  expect_failures = [var.github_repository]
}
