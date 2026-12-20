# The build identity's reader grant on the Docker Hub remote (R12-CICD-10045,
# reader r109), applied against the mocked provider in memory because a plan
# leaves the created account's email, which is the grant's member, unknown.
#
# Mocked provider throughout: no credential, no project, nothing created. The
# run names the mutations of `remote.tf` that should make it fail.

mock_provider "google" {}
mock_provider "google-beta" {}

variables {
  project_id         = "pool-plan-harness"
  region             = "us-east4"
  environment        = "dev"
  peered_network_id  = "projects/pool-plan-harness/global/networks/qip-dev-engineering"
  ci_service_account = "qip-ci-dev@pool-plan-harness.iam.gserviceaccount.com"
  key_ring_id        = "projects/pool-plan-harness/locations/us-east4/keyRings/qip-dev"
}

# The build identity reads the remote it pulls through, on that repository
# alone, and only while the remote exists (R12-CICD-10045, reader r109).
# Mutations: delete the grant; make the role a writer; point it at another
# repository; drop the `count`.
run "the_build_identity_reads_the_docker_hub_remote_and_nothing_else_in_the_registry" {
  # An apply against the mocked provider, in memory: a plan leaves the created
  # account's email unknown, and the grant's member is that email.
  command = apply

  override_resource {
    target = google_service_account.build
    values = {
      email = "qip-build-dev@pool-plan-harness.iam.gserviceaccount.com"
      name  = "projects/pool-plan-harness/serviceAccounts/qip-build-dev@pool-plan-harness.iam.gserviceaccount.com"
    }
  }

  variables {
    docker_hub_remote_enabled = true
    project_number            = 123456789012
  }

  assert {
    condition     = length(google_artifact_registry_repository_iam_member.build_reads_docker_hub) == 1
    error_message = "The build identity has no reader grant on the Docker Hub remote it pulls through."
  }

  assert {
    condition     = google_artifact_registry_repository_iam_member.build_reads_docker_hub[0].role == "roles/artifactregistry.reader"
    error_message = "The build identity's grant on the remote is not reader."
  }

  assert {
    condition     = google_artifact_registry_repository_iam_member.build_reads_docker_hub[0].repository == "qip-dev-docker-hub"
    error_message = "The reader grant names a repository other than the Docker Hub remote."
  }

  assert {
    condition     = google_artifact_registry_repository_iam_member.build_reads_docker_hub[0].member == "serviceAccount:qip-build-dev@pool-plan-harness.iam.gserviceaccount.com"
    error_message = "The reader grant is not for the build identity."
  }
}
