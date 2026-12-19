# Terraform test: the release-standing check's identity (decision 33.413,
# R12-OBS-9156). One Google service account, one Workload Identity binding to
# the Kargo Job's Kubernetes service account in namespace `qip`, both only where
# the control plane that runs Kargo exists. The invoker grant on qip-api is the
# catalogue's `invokers`, held by qip-acceptance's `release_verify_identity`.
mock_provider "google" {}
mock_provider "google-beta" {}

override_module {
  target = module.gitops_control_plane
  outputs = {
    cluster_name                 = "qip-dev-control-plane"
    cluster_location             = "us-east4"
    kcc_service_account_email    = "qip-dev-kcc@release-verify-harness.iam.gserviceaccount.com"
    argocd_service_account_email = "qip-dev-argocd@release-verify-harness.iam.gserviceaccount.com"
    kargo_service_account_email  = "qip-dev-kargo@release-verify-harness.iam.gserviceaccount.com"
    etcd_key_id                  = "projects/release-verify-harness/locations/us-east4/keyRings/harness/cryptoKeys/etcd"
  }
}

variables {
  project_id        = "release-verify-harness"
  project_number    = 123456789012
  environment       = "dev"
  owner             = "platform"
  github_repository = "example/example"
  region            = "us-east4"

  trust_zones = {
    "application-identity" = { region = "us-east4", subnet_cidr = "10.0.32.0/24" }
    "cognition"            = { region = "us-east4", subnet_cidr = "10.0.33.0/24" }
    "intelligence"         = { region = "us-east4", subnet_cidr = "10.0.34.0/24" }
    "management"           = { region = "us-east4", subnet_cidr = "10.0.35.0/24" }
  }
}

run "with_a_control_plane_the_check_has_an_account_bound_to_the_kargo_jobs_service_account_alone" {
  command = plan

  variables {
    gitops_enabled                = true
    gitops_master_ipv4_cidr_block = "10.0.36.0/28"
  }

  assert {
    condition     = length(google_service_account.release_verify) == 1 && google_service_account.release_verify[0].account_id == "qip-dev-release-verify"
    error_message = "the control plane has no release-verify account of the expected name."
  }

  assert {
    condition     = length(google_service_account_iam_member.release_verify_workload_identity) == 1 && google_service_account_iam_member.release_verify_workload_identity[0].role == "roles/iam.workloadIdentityUser"
    error_message = "the release-verify account is not bound by exactly one workloadIdentityUser member."
  }

  assert {
    condition     = google_service_account_iam_member.release_verify_workload_identity[0].member == "serviceAccount:${var.project_id}.svc.id.goog[qip/qip-release-verify]"
    error_message = "the Workload Identity member is not the qip-release-verify Kubernetes service account in namespace qip."
  }
}

run "without_a_control_plane_there_is_no_release_verify_account" {
  command = plan

  variables {
    gitops_enabled = false
  }

  assert {
    condition     = length(google_service_account.release_verify) == 0 && length(google_service_account_iam_member.release_verify_workload_identity) == 0
    error_message = "a release-verify account exists with no control plane to run its Job."
  }
}
