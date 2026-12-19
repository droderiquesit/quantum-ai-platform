# The crate and deployment-bundle repositories' active cleanup, planned
# (R12-CICD-9107, decision 33.484).
#
# Versions are named for the sha256 of their bytes, so the repositories grow by
# a version per publish and nothing else shrinks them. The policy deletes a
# version nobody deployed once it is `cleanup_after_days` old and keeps every
# version a deployed release names. Planned, because the properties that matter
# are a refusal (a listed name that is not a version) and an absence (a model
# pack in the bundle repository is not reached by the delete), and neither is
# visible in the text of a block.
#
# Mocked provider and `command = plan`: no credential, no project.

mock_provider "google" {}
mock_provider "google-beta" {}

variables {
  project_id            = "registry-plan-harness"
  project_number        = "123456789"
  region                = "us-east4"
  environment           = "dev"
  labels                = { "environment" = "dev" }
  ci_service_account    = "ci@project.iam.gserviceaccount.com"
  pull_service_accounts = {}
  key_ring_id           = "projects/registry-plan-harness/locations/us-east4/keyRings/qip-dev"
}

run "cleanup_is_active_and_deletes_after_ninety_days_by_default" {
  command = plan

  assert {
    condition     = google_artifact_registry_repository.rust_packages.cleanup_policy_dry_run == false && google_artifact_registry_repository.deployment_bundles.cleanup_policy_dry_run == false
    error_message = "a cleanup policy is still in dry-run"
  }

  assert {
    condition     = [for p in google_artifact_registry_repository.rust_packages.cleanup_policies : p.id] == ["delete-unreleased"]
    error_message = "with nothing released the crate repository holds exactly one policy, the delete"
  }

  assert {
    condition     = [for p in google_artifact_registry_repository.rust_packages.cleanup_policies : one(p.condition).older_than][0] == "7776000s"
    error_message = "the delete is not at 90 days"
  }

  assert {
    condition     = google_artifact_registry_repository.images.cleanup_policy_dry_run == true
    error_message = "the container repository's cleanup left dry-run; it is not this record's"
  }
}

run "the_bundle_delete_spares_every_package_but_the_bundles" {
  command = plan

  assert {
    condition     = toset(one([for p in google_artifact_registry_repository.deployment_bundles.cleanup_policies : one(p.condition).package_name_prefixes if p.action == "DELETE"])) == toset(["deployment-bundle"])
    error_message = "the bundle repository's delete is not scoped to the deployment-bundle package, so it would age out a signed model pack"
  }
}

run "a_released_version_is_kept_in_both_repositories" {
  command = plan

  variables {
    released_versions = ["sha256-0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"]
  }

  assert {
    condition     = contains([for p in google_artifact_registry_repository.rust_packages.cleanup_policies : p.id], "keep-released") && contains([for p in google_artifact_registry_repository.deployment_bundles.cleanup_policies : p.id], "keep-released")
    error_message = "a listed version has no keep policy"
  }

  assert {
    condition     = toset(one([for p in google_artifact_registry_repository.rust_packages.cleanup_policies : one(p.condition).version_name_prefixes if p.action == "KEEP"])) == toset(["sha256-0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"])
    error_message = "the keep policy does not name the released version"
  }
}

run "a_shorter_retention_is_set_when_asked_and_stays_a_whole_number_of_days" {
  command = plan

  variables {
    cleanup_after_days = 120
  }

  assert {
    condition     = [for p in google_artifact_registry_repository.rust_packages.cleanup_policies : one(p.condition).older_than][0] == "10368000s"
    error_message = "the retention did not follow cleanup_after_days"
  }
}

run "a_name_that_is_not_a_published_version_is_refused" {
  command = plan

  variables {
    released_versions = ["sha256-"]
  }

  expect_failures = [var.released_versions]
}

run "an_uppercase_digest_is_refused_because_the_script_never_writes_one" {
  command = plan

  variables {
    released_versions = ["sha256-0123456789ABCDEF0123456789abcdef0123456789abcdef0123456789abcdef"]
  }

  expect_failures = [var.released_versions]
}

run "a_retention_under_thirty_days_is_refused" {
  command = plan

  variables {
    cleanup_after_days = 7
  }

  expect_failures = [var.cleanup_after_days]
}

run "a_fractional_retention_is_refused" {
  command = plan

  variables {
    cleanup_after_days = 90.5
  }

  expect_failures = [var.cleanup_after_days]
}
