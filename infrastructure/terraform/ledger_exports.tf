# The ledger's signed exports (R12-LEDGER-8141, decision 33.362).
#
# Decision 33.362: signed ledger exports go to their own retention-locked
# bucket, which the ledger owns, not under a prefix of the evidence bucket;
# only qip-ledgerd's service account may write to it, as an object creator (no
# delete and no overwrite); the retention lock matches the evidence bucket's
# seven years. The bucket is declared in Terraform with the export job's
# wiring, and nothing is created or billed until the owner deploys: every
# resource here exists only when `var.ledgerd` declares the ledger.
#
# The export job (`docs/blueprint/lanes/wave1204-B27-R12-LEDGER-8141-export-job.patch`)
# writes with create-if-absent and never replaces or deletes; the bucket's
# locked retention policy is what makes that promise hold against the people
# who run the platform.

resource "google_kms_crypto_key" "ledger_exports" {
  count = var.ledgerd == null ? 0 : 1

  name     = "qip-${var.environment}-ledger-exports"
  key_ring = module.secrets.key_ring_id

  # Ninety days, matching the platform's other keys.
  rotation_period = "7776000s"

  version_template {
    algorithm        = "GOOGLE_SYMMETRIC_ENCRYPTION"
    protection_level = var.kms_protection_level
  }

  # Destroying this key would make every export unreadable, which is a way of
  # deleting evidence that leaves the objects in place.
  lifecycle {
    prevent_destroy = true
  }

  labels = local.labels
}

# Cloud Storage encrypts with the key as its own service agent, not as the
# caller, so the agent needs the key rather than the workload.
data "google_storage_project_service_account" "ledger_exports" {
  count   = var.ledgerd == null ? 0 : 1
  project = var.project_id
}

resource "google_kms_crypto_key_iam_member" "ledger_exports_storage_agent" {
  count = var.ledgerd == null ? 0 : 1

  crypto_key_id = google_kms_crypto_key.ledger_exports[0].id
  role          = "roles/cloudkms.cryptoKeyEncrypterDecrypter"
  member        = "serviceAccount:${data.google_storage_project_service_account.ledger_exports[0].email_address}"
}

resource "google_storage_bucket" "ledger_exports" {
  count = var.ledgerd == null ? 0 : 1

  project = var.project_id

  # Named from the environment and project so `modules/ledgerd`'s startup
  # script names the same bucket without a second input; never a prefix of
  # the evidence bucket.
  name     = "qip-ledger-exports-${var.environment}-${var.project_id}"
  location = var.region

  # Per-object ACLs cannot override the bucket policy.
  uniform_bucket_level_access = true
  public_access_prevention    = "enforced"
  force_destroy               = false

  versioning {
    enabled = true
  }

  # The storage service refuses a delete inside the retention window, and the
  # lock matches the evidence bucket's seven years (decision 33.362): an
  # export is kept as long as the evidence that cites it.
  retention_policy {
    retention_period = 2557 * 24 * 60 * 60
    is_locked        = true
  }

  encryption {
    default_kms_key_name = google_kms_crypto_key.ledger_exports[0].id
  }

  labels = merge(local.labels, { component = "ledgerd" })

  lifecycle {
    prevent_destroy = true
  }

  depends_on = [google_kms_crypto_key_iam_member.ledger_exports_storage_agent]
}

# `roles/storage.objectCreator` is `storage.objects.create` alone. It carries
# no read, no list, no overwrite and no delete: the ledger can put an export
# there and cannot take one out or alter one (decision 33.362).
resource "google_storage_bucket_iam_member" "ledger_exports_writer" {
  count = var.ledgerd == null ? 0 : 1

  bucket = google_storage_bucket.ledger_exports[0].name
  role   = "roles/storage.objectCreator"
  member = "serviceAccount:${module.ledgerd[0].service_account_email}"
}

# The signing key lives in Secret Manager, created by `modules/secrets` with
# the platform's key, rotation and topic, and its first version is written by
# a person at release, never Terraform. This grants the ledger's own account
# accessor on that one secret and nothing wider.
resource "google_secret_manager_secret_iam_member" "ledger_export_key" {
  count = var.ledgerd == null ? 0 : 1

  project   = var.project_id
  secret_id = module.secrets.secret_ids["qip-ledger-export-key"]
  role      = "roles/secretmanager.secretAccessor"
  member    = "serviceAccount:${module.ledgerd[0].service_account_email}"
}
