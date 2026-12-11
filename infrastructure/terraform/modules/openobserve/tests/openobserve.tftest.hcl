# OpenObserve's access list, planned (R12-SEC-10002; owner decision 33.290).
#
# `access_principals` is who may invoke OpenObserve under the authenticated
# posture. Decision 33.290 settles its shape: `group:` for people and
# `serviceAccount:` for workloads, and `user:`, `domain:`, `principal:` and
# `principalSet:` refused. Until this harness the shape was held only by
# `identity_separation.rs` reading the regex as text; a plan reads what the
# module does with a member. Every refusal is paired with an admission, and
# the admissions assert on the output the invoker manifest reads, so a member
# the validation admitted but the module dropped is a failure too.
#
# The module declares no resource today. The provider is mocked anyway, as
# every harness here does, so a resource added to the module later is planned
# against a mock rather than a real project, and nothing is ever created.

mock_provider "google" {}

variables {
  environment = "dev"
}

# --- admitted ---------------------------------------------------------------

run "a_group_member_is_admitted_and_reaches_the_invoker_list" {
  command = plan

  variables {
    access_principals = ["group:observability-readers@example.com"]
  }

  assert {
    condition     = output.invoker_members == tolist(["group:observability-readers@example.com"])
    error_message = "a group: member was admitted but is not what the invoker manifest is told to grant"
  }
}

run "a_service_account_member_is_admitted_and_reaches_the_invoker_list" {
  command = plan

  # A workload, not a person: 33.290 keeps this shape. A service account cannot
  # stand in for a shared human login here, because key creation is refused by
  # the organisation policy iam.disableServiceAccountKeyCreation.
  variables {
    access_principals = ["serviceAccount:collector@example-project.iam.gserviceaccount.com"]
  }

  assert {
    condition     = output.invoker_members == tolist(["serviceAccount:collector@example-project.iam.gserviceaccount.com"])
    error_message = "a serviceAccount: member was admitted but is not what the invoker manifest is told to grant"
  }
}

run "the_anonymous_posture_names_no_invoker" {
  command = plan

  variables {
    access_posture    = "anonymous"
    access_principals = ["group:observability-readers@example.com"]
  }

  assert {
    condition     = length(output.invoker_members) == 0
    error_message = "the anonymous posture named an invoker; under ADR 0030 the binding is the manifest's"
  }
}

# --- refused ----------------------------------------------------------------
# One run per shape: a run stops at its first failure.

run "a_user_member_is_refused" {
  command = plan

  variables {
    access_principals = ["user:someone@example.com"]
  }

  expect_failures = [var.access_principals]
}

run "a_user_member_beside_a_group_is_refused" {
  command = plan

  variables {
    access_principals = ["group:observability-readers@example.com", "user:someone@example.com"]
  }

  expect_failures = [var.access_principals]
}

run "a_domain_member_is_refused" {
  command = plan

  variables {
    access_principals = ["domain:example.com"]
  }

  expect_failures = [var.access_principals]
}

run "a_principal_member_is_refused" {
  command = plan

  variables {
    access_principals = ["principal://iam.googleapis.com/projects/1/locations/global/workloadIdentityPools/p/subject/s"]
  }

  expect_failures = [var.access_principals]
}

run "a_principal_set_member_is_refused" {
  command = plan

  variables {
    access_principals = ["principalSet://iam.googleapis.com/projects/1/locations/global/workloadIdentityPools/p/*"]
  }

  expect_failures = [var.access_principals]
}

run "all_users_is_refused" {
  command = plan

  variables {
    access_principals = ["allUsers"]
  }

  expect_failures = [var.access_principals]
}

run "a_bare_address_is_refused" {
  command = plan

  variables {
    access_principals = ["someone@example.com"]
  }

  expect_failures = [var.access_principals]
}
