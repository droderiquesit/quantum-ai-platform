# The one remote repository the private pool's base image can come from
# (decision 33.466): Docker Hub, through Artifact Registry's DOCKER_HUB preset.
#
# Off by default and read by nothing here. Moving the Dockerfiles' base images
# onto it is a release act, because a build must show the image id still
# agrees; this creates the place they would move to. There is no crates.io
# counterpart: Artifact Registry has no Cargo remote, which is why the
# egress rule in egress.tf names crates.io instead.
# Under a key of the environment's ring, as every other store here (SEC-046):
# what the remote caches is the build's own base images, and a key nobody
# here can disable or audit is the gap `security_controls.rs` refuses for
# every other store. The service agent, not the caller, uses the key.
resource "google_kms_crypto_key" "docker_hub_remote" {
  count = var.docker_hub_remote_enabled ? 1 : 0

  name            = "qip-${var.environment}-docker-hub"
  key_ring        = var.key_ring_id
  rotation_period = "7776000s"

  version_template {
    algorithm        = "GOOGLE_SYMMETRIC_ENCRYPTION"
    protection_level = var.kms_protection_level
  }

  # A key cannot be deleted, only have its versions destroyed, and a key of
  # the same name cannot then be made again.
  lifecycle {
    prevent_destroy = true
  }

  labels = var.labels
}

resource "google_project_service_identity" "artifact_registry" {
  count = var.docker_hub_remote_enabled ? 1 : 0

  provider = google-beta
  project  = var.project_id
  service  = "artifactregistry.googleapis.com"
}

resource "google_kms_crypto_key_iam_member" "artifact_registry_agent" {
  count = var.docker_hub_remote_enabled ? 1 : 0

  crypto_key_id = google_kms_crypto_key.docker_hub_remote[0].id
  role          = "roles/cloudkms.cryptoKeyEncrypterDecrypter"
  member        = "serviceAccount:service-${var.project_number}@gcp-sa-artifactregistry.iam.gserviceaccount.com"

  depends_on = [google_project_service_identity.artifact_registry]
}

resource "google_artifact_registry_repository" "docker_hub" {
  count = var.docker_hub_remote_enabled ? 1 : 0

  project       = var.project_id
  location      = var.region
  repository_id = "qip-${var.environment}-docker-hub"
  description   = "Pull-through remote for Docker Hub: the private build pool's base images, by digest."
  format        = "DOCKER"
  mode          = "REMOTE_REPOSITORY"
  kms_key_name  = google_kms_crypto_key.docker_hub_remote[0].id
  labels        = var.labels

  remote_repository_config {
    description = "Docker Hub"

    docker_repository {
      public_repository = "DOCKER_HUB"
    }
  }

  depends_on = [google_kms_crypto_key_iam_member.artifact_registry_agent]
}
