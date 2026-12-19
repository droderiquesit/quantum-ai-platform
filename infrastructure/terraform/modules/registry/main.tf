# The container registry.
#
# The images have to live somewhere, and where they live decides who can
# replace what runs in production. Three properties matter here and each is a
# line below:
#
#   * CI can push and cannot delete. A pipeline that can delete a tag can
#     delete the evidence of what it shipped.
#   * Tags are immutable. The image a deployment pulled is the image the
#     pipeline pushed, not whatever was moved onto the tag afterwards.
#   * Nothing is public. A private registry that anyone can pull from tells an
#     attacker exactly what is running and lets them read it.
#
# No customer-managed key on the image repository, deliberately. A container
# image is not secret material — it is the output of a build anyone with the
# repository can reproduce. What matters is that it cannot be replaced or
# removed, which is what immutable tags and the absence of a delete
# permission give. `security_controls.rs` records it as an open SEC-046 gap,
# not an accepted one. The two GENERIC repositories further down are keyed;
# the key and its grant are declared beside them.

resource "google_artifact_registry_repository" "images" {
  project       = var.project_id
  location      = var.region
  repository_id = "qip-${var.environment}"
  description   = "Container images for the qip ${var.environment} platform."
  format        = "DOCKER"

  docker_config {
    # A tag cannot be moved to a different digest. Without this, "the image we
    # tested" and "the image we deployed" can be different bytes under the
    # same name, and nothing in the deployment would show it.
    immutable_tags = true
  }

  # Cleanup policies never actually delete. If a retention policy is added
  # later it reports what it would have removed and removes nothing, so the
  # first time anyone learns a policy is too aggressive is from a log line
  # rather than from a missing image during a rollback.
  cleanup_policy_dry_run = true

  labels = var.labels
}

# The pipeline pushes.
#
# `artifactregistry.writer` grants upload and tag creation. It does not grant
# `artifactregistry.versions.delete` or `artifactregistry.packages.delete` —
# that is `repoAdmin`, which is deliberately granted to nobody here.
resource "google_artifact_registry_repository_iam_member" "ci_push" {
  project    = var.project_id
  location   = google_artifact_registry_repository.images.location
  repository = google_artifact_registry_repository.images.name
  role       = "roles/artifactregistry.writer"
  member     = "serviceAccount:${var.ci_service_account}"
}

# The cluster pulls.
#
# The image pull is performed by the node's identity rather than the pod's, so
# the node service account is the one that needs this. The workload accounts
# are listed as well because a workload reading its own image digest — for the
# provenance an audit asks for — reads it through the same API.
# Cloud Run's own service agent pulls, and nothing grants it here by accident.
#
# This binding did not exist and its absence is what stopped the first
# deployment after ADR 0036. `infra.yml` run 70's Argo CD diagnostic printed
# the same line for all four services:
#
#   Error 403: Permission 'artifactregistry.repositories.downloadArtifacts'
#   denied on resource '.../repositories/qip-dev'
#
# The comment in the root module said "Cloud Run pulls as its own service
# agent, which the project grants without a line here". That was true while
# **Terraform** created the services: deploying through the ordinary path is
# what causes Google to add the binding. ADR 0036 moved the services to
# `RunService` manifests Config Connector reconciles, and the 2026-09-13
# teardown destroyed this repository and left a new one behind — so there was
# no automatic grant on it, and nothing in code supplied one. An assumption
# that was true of the old delivery path outlived the path.
#
# Narrow deliberately, per `.claude/rules/domains/infrastructure.md`: one
# role, on this one repository, to the one principal the refusal names.
# `roles/artifactregistry.reader` is the role containing
# `artifactregistry.repositories.downloadArtifacts` and nothing that writes.
resource "google_artifact_registry_repository_iam_member" "cloud_run_agent" {
  project    = var.project_id
  location   = google_artifact_registry_repository.images.location
  repository = google_artifact_registry_repository.images.name
  role       = "roles/artifactregistry.reader"
  member     = "serviceAccount:service-${var.project_number}@serverless-robot-prod.iam.gserviceaccount.com"
}

resource "google_artifact_registry_repository_iam_member" "pull" {
  for_each = var.pull_service_accounts

  project    = var.project_id
  location   = google_artifact_registry_repository.images.location
  repository = google_artifact_registry_repository.images.name
  role       = "roles/artifactregistry.reader"
  member     = "serviceAccount:${each.value}"
}

# The key for the two GENERIC repositories (SEC-046).
#
# A deployment bundle carries the configuration a deployment ran under and
# the policy it was bound by, and the Rust packages are what a reproducible
# build is reproduced from. Under Google's default key nobody here could
# disable either when it mattered, and no audit log of this platform's would
# record the key's use. Ninety-day rotation and the root's protection level,
# as every other key in the ring.
resource "google_kms_crypto_key" "registry" {
  name            = "qip-${var.environment}-registry"
  key_ring        = var.key_ring_id
  rotation_period = "7776000s"

  version_template {
    algorithm        = "GOOGLE_SYMMETRIC_ENCRYPTION"
    protection_level = var.kms_protection_level
  }

  # Destroying the key leaves every package and bundle listed and unreadable,
  # which is deletion that no delete permission was needed for.
  lifecycle {
    prevent_destroy = true
  }

  labels = var.labels
}

# Artifact Registry encrypts and decrypts as its own service agent, not as
# the caller, so the agent holds the key and nothing else does. The agent is
# created lazily; the identity forces it to exist before the grant names it.
resource "google_project_service_identity" "artifact_registry" {
  provider = google-beta
  project  = var.project_id
  service  = "artifactregistry.googleapis.com"
}

resource "google_kms_crypto_key_iam_member" "artifact_registry_agent" {
  crypto_key_id = google_kms_crypto_key.registry.id
  role          = "roles/cloudkms.cryptoKeyEncrypterDecrypter"
  member        = "serviceAccount:service-${var.project_number}@gcp-sa-artifactregistry.iam.gserviceaccount.com"

  depends_on = [google_project_service_identity.artifact_registry]
}

# Rust package repository for Cargo-published crates.
#
# The platform's Rust libraries are published as a private registry for
# reproducible builds and auditability. Immutable tags ensure a published
# version cannot be replaced. CI can push but not delete, following the same
# discipline as the container registry.
resource "google_artifact_registry_repository" "rust_packages" {
  project       = var.project_id
  location      = var.region
  repository_id = "qip-rust-${var.environment}"
  description   = "Rust packages for the qip ${var.environment} platform."
  format        = "GENERIC"

  # Customer-managed, from the environment's ring. The grant comes first: a
  # repository created before its agent can use the key is refused.
  kms_key_name = google_kms_crypto_key.registry.id

  # Active (decision 33.484): keep every version a deployed release names, and
  # delete the rest once they are `cleanup_after_days` old. A deploy marks what
  # it published by publishing the same version again under a `released-`
  # package once the release is deployed. Artifact Registry keeps a version
  # that matches both policies (docs.cloud.google.com/artifact-registry/docs/
  # repositories/cleanup-policy: "If an artifact matches the criteria in both
  # the delete policy and the keep policy, the artifact is kept."), so the copy
  # is what saves it.
  cleanup_policy_dry_run = !var.cleanup_policies_active

  cleanup_policies {
    id     = "keep-released"
    action = "KEEP"
    condition {
      package_name_prefixes = [var.released_package_prefix]
    }
  }

  cleanup_policies {
    id     = "delete-unreleased"
    action = "DELETE"
    condition {
      older_than = "${var.cleanup_after_days * 86400}s"
    }
  }

  labels = var.labels

  depends_on = [google_kms_crypto_key_iam_member.artifact_registry_agent]
}

# CI can push Rust packages.
resource "google_artifact_registry_repository_iam_member" "rust_packages_ci_push" {
  project    = var.project_id
  location   = google_artifact_registry_repository.rust_packages.location
  repository = google_artifact_registry_repository.rust_packages.name
  role       = "roles/artifactregistry.writer"
  member     = "serviceAccount:${var.ci_service_account}"
}

# Services can pull Rust packages.
resource "google_artifact_registry_repository_iam_member" "rust_packages_cloud_run_agent" {
  project    = var.project_id
  location   = google_artifact_registry_repository.rust_packages.location
  repository = google_artifact_registry_repository.rust_packages.name
  role       = "roles/artifactregistry.reader"
  member     = "serviceAccount:service-${var.project_number}@serverless-robot-prod.iam.gserviceaccount.com"
}

resource "google_artifact_registry_repository_iam_member" "rust_packages_pull" {
  for_each = var.pull_service_accounts

  project    = var.project_id
  location   = google_artifact_registry_repository.rust_packages.location
  repository = google_artifact_registry_repository.rust_packages.name
  role       = "roles/artifactregistry.reader"
  member     = "serviceAccount:${each.value}"
}

# OCI deployment-bundle repository for versioned deployment artifacts.
#
# A deployment bundle encodes the complete state needed to reproduce a past
# deployment: the exact versions of the binaries, the configuration they ran
# under, the policy they were bound by, and attestations covering all of it.
# Bundles are stored as generic artifacts and versioned like any other release.
resource "google_artifact_registry_repository" "deployment_bundles" {
  project       = var.project_id
  location      = var.region
  repository_id = "qip-deployments-${var.environment}"
  description   = "Deployment bundles for the qip ${var.environment} platform."
  format        = "GENERIC"

  # The same key as the Rust packages, behind the same grant.
  kms_key_name = google_kms_crypto_key.registry.id

  # Active (decision 33.484): keep every version a deployed release names, and
  # delete the rest once they are `cleanup_after_days` old. A deploy marks what
  # it published with a `released-` tag once the release is deployed. Artifact
  # Registry applies a KEEP policy over a DELETE policy for a version both
  # match (https://cloud.google.com/artifact-registry/docs/repositories/cleanup-policy,
  # "If a version matches both a delete policy and a keep policy, the keep
  # policy takes precedence"), so the tag is what saves it.
  cleanup_policy_dry_run = !var.cleanup_policies_active

  cleanup_policies {
    id     = "keep-released"
    action = "KEEP"
    condition {
      package_name_prefixes = [var.released_package_prefix]
    }
  }

  cleanup_policies {
    id     = "delete-unreleased"
    action = "DELETE"
    condition {
      older_than = "${var.cleanup_after_days * 86400}s"
      # A signed model pack lives in this repository under its own package
      # (R12-MODEL-10084) and is never deleted by age; only the bundles are.
      package_name_prefixes = ["deployment-bundle"]
    }
  }

  labels = var.labels

  depends_on = [google_kms_crypto_key_iam_member.artifact_registry_agent]
}

# CI can push deployment bundles.
resource "google_artifact_registry_repository_iam_member" "deployment_bundles_ci_push" {
  project    = var.project_id
  location   = google_artifact_registry_repository.deployment_bundles.location
  repository = google_artifact_registry_repository.deployment_bundles.name
  role       = "roles/artifactregistry.writer"
  member     = "serviceAccount:${var.ci_service_account}"
}

# The model-pack publisher can push signed packs into this one repository
# (R12-MODEL-10084). Writer, not admin: it creates versions and cannot delete
# them. It is bound here and nowhere else in this module, so a publisher that
# was talked into pushing an image or a crate has no permission to. The
# repository is named by its id, which is known at plan, so the test can tell
# this binding from one on a sibling repository.
resource "google_artifact_registry_repository_iam_member" "deployment_bundles_pack_publisher" {
  count = var.pack_publisher_service_account == null ? 0 : 1

  project    = var.project_id
  location   = google_artifact_registry_repository.deployment_bundles.location
  repository = google_artifact_registry_repository.deployment_bundles.repository_id
  role       = "roles/artifactregistry.writer"
  member     = "serviceAccount:${var.pack_publisher_service_account}"
}

# Services can pull deployment bundles.
resource "google_artifact_registry_repository_iam_member" "deployment_bundles_cloud_run_agent" {
  project    = var.project_id
  location   = google_artifact_registry_repository.deployment_bundles.location
  repository = google_artifact_registry_repository.deployment_bundles.name
  role       = "roles/artifactregistry.reader"
  member     = "serviceAccount:service-${var.project_number}@serverless-robot-prod.iam.gserviceaccount.com"
}

resource "google_artifact_registry_repository_iam_member" "deployment_bundles_pull" {
  for_each = var.pull_service_accounts

  project    = var.project_id
  location   = google_artifact_registry_repository.deployment_bundles.location
  repository = google_artifact_registry_repository.deployment_bundles.name
  role       = "roles/artifactregistry.reader"
  member     = "serviceAccount:${each.value}"
}
