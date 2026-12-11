# The GitOps Gateway's IAP access list, planned (R12-SEC-10002, R12-SEC-9122).
#
# `iap_members` is the whole list of people who can reach Argo CD and Kargo,
# controllers that reconcile arbitrary manifests into the cluster. Its
# validation is group-only, and until this harness existed the only thing
# holding it there was `identity_separation.rs` reading the regex as text. A
# text pin catches the regex being edited; it does not catch a regex that is
# present and wrong, nor a condition that wraps it in something that always
# holds. A plan does: each run below hands Terraform a member and reads what
# the module did with it.
#
# Every refusal is paired with the admission of the same shape. A gate proven
# only to refuse may refuse everything, and a list nobody can be put on is a
# console nobody can open.
#
# Mocked providers, `command = plan` throughout: no credential, no project,
# nothing created. `google-beta` is mocked because the module asks it for
# IAP's service agent.

mock_provider "google" {}
mock_provider "google-beta" {}

variables {
  project_id      = "gitops-gateway-plan-harness"
  project_number  = "95200532413"
  environment     = "dev"
  argocd_hostname = "argocd.example.com"
  kargo_hostname  = "kargo.example.com"
}

# --- admitted ---------------------------------------------------------------

run "an_empty_list_plans_and_grants_nobody" {
  command = plan

  variables {
    iap_members = []
  }

  assert {
    condition     = length(google_project_iam_member.iap_accessors) == 0
    error_message = "an empty iap_members produced an IAP grant; the committed state of every environment admits nobody"
  }
}

run "a_group_member_is_admitted_and_granted_the_accessor_role" {
  command = plan

  variables {
    iap_members = ["group:gitops-operators@example.com"]
  }

  assert {
    condition     = length(google_project_iam_member.iap_accessors) == 1
    error_message = "a group: member was refused or not granted; a list that admits no shape at all is a console nobody can open"
  }
  assert {
    condition     = google_project_iam_member.iap_accessors["group:gitops-operators@example.com"].member == "group:gitops-operators@example.com"
    error_message = "the grant names a member other than the group that was admitted"
  }
  assert {
    condition     = google_project_iam_member.iap_accessors["group:gitops-operators@example.com"].role == "roles/iap.httpsResourceAccessor"
    error_message = "the group was granted something other than the IAP accessor role"
  }
}

# --- refused ----------------------------------------------------------------
# One run per shape, because a list run stops at its first failure and would
# leave every later shape untested.

run "a_user_member_is_refused" {
  command = plan

  # One person's account: a grant that outlives the person's role and that no
  # group review ever sees. The shape a shared account is written in, too.
  variables {
    iap_members = ["user:someone@example.com"]
  }

  expect_failures = [var.iap_members]
}

run "a_user_member_beside_a_group_is_refused" {
  command = plan

  # A list is refused whole: one bad member beside good ones is not admitted
  # by a check that looks at any() rather than all().
  variables {
    iap_members = ["group:gitops-operators@example.com", "user:someone@example.com"]
  }

  expect_failures = [var.iap_members]
}

run "a_domain_member_is_refused" {
  command = plan

  variables {
    iap_members = ["domain:example.com"]
  }

  expect_failures = [var.iap_members]
}

run "a_service_account_member_is_refused" {
  command = plan

  variables {
    iap_members = ["serviceAccount:robot@gitops-gateway-plan-harness.iam.gserviceaccount.com"]
  }

  expect_failures = [var.iap_members]
}

run "all_users_is_refused" {
  command = plan

  variables {
    iap_members = ["allUsers"]
  }

  expect_failures = [var.iap_members]
}

run "all_authenticated_users_is_refused" {
  command = plan

  variables {
    iap_members = ["allAuthenticatedUsers"]
  }

  expect_failures = [var.iap_members]
}

run "a_bare_address_is_refused" {
  command = plan

  variables {
    iap_members = ["gitops-operators@example.com"]
  }

  expect_failures = [var.iap_members]
}

run "a_group_prefix_smuggling_a_second_principal_is_refused" {
  command = plan

  # `group:` at the front and a second member after a colon: a regex anchored
  # only at the start would admit it.
  variables {
    iap_members = ["group:a@example.com:user:b@example.com"]
  }

  expect_failures = [var.iap_members]
}
