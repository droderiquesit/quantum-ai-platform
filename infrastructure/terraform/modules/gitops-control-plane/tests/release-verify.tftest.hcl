# Terraform test: the release-standing Job's Workload Identity binding
# (decision 33.413, R12-OBS-9156). The Kubernetes service account
# `qip/qip-release-verify` may act as one Google account: one member, one role,
# and nothing when the root names no account. A malformed account name is
# refused. Mocked provider, `command = plan`.
mock_provider "google" {}
mock_provider "google-beta" {}

variables {
  project_id               = "test-project"
  project_number           = 123456789012
  region                   = "us-east4"
  environment              = "dev"
  labels                   = {}
  network_id               = "projects/test-project/global/networks/default"
  management_subnet_id     = "projects/test-project/regions/us-east4/subnetworks/management"
  management_subnet_cidr   = "10.0.35.0/24"
  management_network_tag   = "qip-dev-tz-management"
  master_ipv4_cidr_block   = "10.0.36.0/28"
  key_ring_id              = "projects/test-project/locations/us-east4/keyRings/test"
  infra_service_account    = "infra@test-project.iam.gserviceaccount.com"
  registry_repository_name = "qip-dev"
  argocd_app_secret_id     = "argocd-app"
  kargo_app_secret_id      = "kargo-app"
}

run "a_named_account_gets_one_workload_identity_member_in_one_role" {
  command = plan

  variables {
    release_verify_service_account_id = "projects/test-project/serviceAccounts/qip-dev-release-verify@test-project.iam.gserviceaccount.com"
  }

  assert {
    condition     = length(google_service_account_iam_member.release_verify_workload_identity) == 1 && google_service_account_iam_member.release_verify_workload_identity[0].role == "roles/iam.workloadIdentityUser"
    error_message = "the release-verify account does not get exactly one workloadIdentityUser binding."
  }

  assert {
    condition     = google_service_account_iam_member.release_verify_workload_identity[0].member == "serviceAccount:test-project.svc.id.goog[qip/qip-release-verify]"
    error_message = "the member is not the qip-release-verify Kubernetes service account in namespace qip."
  }
}

run "no_named_account_means_no_binding" {
  command = plan

  assert {
    condition     = length(google_service_account_iam_member.release_verify_workload_identity) == 0
    error_message = "a binding exists though the root named no release-verify account."
  }
}

run "a_malformed_account_name_is_refused" {
  command = plan

  variables {
    release_verify_service_account_id = "qip-dev-release-verify"
  }

  expect_failures = [var.release_verify_service_account_id]
}
