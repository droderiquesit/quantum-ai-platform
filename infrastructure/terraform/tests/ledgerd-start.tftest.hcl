# R12-LEDGER-5011/5013/5018 and 10041: the root hands the ledger module
# every setting the binary requires. The module's own harness
# (modules/ledgerd/tests) asserts the rendered environment file; this one
# proves the root's side of the seam plans: the ledger's token secret is
# created, the module is instantiated with a fabric URL, stream, partition
# count and its own one-host bootstrap, and the plan is not refused.
#
# Harness as ledger-spanner.tftest.hcl's. Mocked providers, `command = plan`.

mock_provider "google" {}
mock_provider "google-beta" {}

override_module {
  target = module.ai
  outputs = {
    training_bucket         = "harness-training"
    metadata_store_id       = "projects/ledger-plan-harness/locations/us-east4/metadataStores/harness"
    serving_endpoint_id     = null
    reachable_by_this_build = false
  }
}

override_module {
  target = module.evidence
  outputs = {
    bucket_name       = "harness-evidence"
    bucket_url        = "gs://harness-evidence"
    encryption_key_id = "projects/ledger-plan-harness/locations/us-east4/keyRings/harness/cryptoKeys/evidence"
  }
}

override_module {
  target = module.registry
  outputs = {
    repository_id   = "projects/ledger-plan-harness/locations/us-east4/repositories/harness"
    repository_name = "harness"
    image_prefix    = "us-east4-docker.pkg.dev/ledger-plan-harness/harness"
  }
}


variables {
  project_id        = "ledger-plan-harness"
  project_number    = 123456789012
  environment       = "dev"
  region            = "us-east4"
  regions           = ["us-east4"]
  owner             = "platform"
  github_repository = "example/example"

  trust_zones = {
    "application-identity" = { region = "us-east4", subnet_cidr = "10.0.32.0/24" }
    "cognition"            = { region = "us-east4", subnet_cidr = "10.0.33.0/24" }
    "intelligence"         = { region = "us-east4", subnet_cidr = "10.0.34.0/24" }
    "management"           = { region = "us-east4", subnet_cidr = "10.0.35.0/24" }
    "control-fabric"       = { region = "us-east4", subnet_cidr = "10.0.36.0/24" }
    "ledger"               = { region = "us-east4", subnet_cidr = "10.0.38.0/24" }
  }

  # Both machines own their sockets and speak mutual TLS on CA Service
  # certificates (ADR 0112), with the pinned Google roots baked beside the
  # binary; set for every run so each refusal below fails on its own check,
  # and nulled by the run proving that one.
  certificate_authority = {
    location     = "us-east4"
    organization = "Algorik"
  }
  google_tls_roots_file = "infrastructure/terraform/tests/fixtures/harness-roots.pem"
}


run "a_ledger_is_planned_with_every_setting_the_binary_requires" {
  command = plan

  variables {
    enable_spanner = true
    ledgerd = {
      zone             = "us-east4-a"
      boot_image       = "projects/ledger-plan-harness/global/images/qip-ledgerd-20261011"
      internal_address = "10.0.38.10"
      account_id       = "paper-book"
    }
  }

  assert {
    condition     = length(module.ledgerd) == 1
    error_message = "A declared ledger is not instantiated with the fabric, token and egress inputs the module now requires."
  }

  assert {
    condition     = contains(keys(module.secrets.secret_ids), "qip-fabric-token-ledgerd")
    error_message = "The ledger's own broker-token secret is not created, so its startup fetch has nothing to read."
  }

  # The stream is chosen from the committed catalogue by its QoS class, so a
  # catalogue edit cannot point the ledger at a stream it does not book. Until
  # this assertion the run passed with the filter changed to the control
  # stream's class: nothing pinned which stream the ledger was handed.
  assert {
    condition     = local.ledger_fabric_stream == "reflex-outcomes.local"
    error_message = "The ledger is handed a stream other than the catalogue's one P1 outcomes stream, reflex-outcomes.local."
  }

  # R12-LEDGER-8141, decision 33.362: signed exports go to the ledger's own
  # retention-locked bucket, written only by the ledger's account, and the
  # signing key is a Secret Manager secret the ledger reads as a file.
  assert {
    condition = (
      length(google_storage_bucket.ledger_exports) == 1
      && google_storage_bucket.ledger_exports[0].name == "qip-ledger-exports-dev-ledger-plan-harness"
    )
    error_message = "A declared ledger has no export bucket, or it is not named qip-ledger-exports-<environment>-<project>."
  }

  assert {
    condition = (
      google_storage_bucket.ledger_exports[0].retention_policy[0].is_locked == true
      && google_storage_bucket.ledger_exports[0].retention_policy[0].retention_period == 2557 * 24 * 60 * 60
      && google_storage_bucket.ledger_exports[0].uniform_bucket_level_access == true
      && google_storage_bucket.ledger_exports[0].public_access_prevention == "enforced"
      && google_storage_bucket.ledger_exports[0].versioning[0].enabled == true
    )
    error_message = "The ledger export bucket is not locked for seven years with uniform access, enforced public-access prevention and versioning (decision 33.362)."
  }

  assert {
    condition = (
      length(google_kms_crypto_key.ledger_exports) == 1
      && length(google_storage_bucket.ledger_exports[0].encryption) == 1
      && length(google_kms_crypto_key_iam_member.ledger_exports_storage_agent) == 1
    )
    error_message = "The ledger export bucket has no customer-managed key or the Cloud Storage service agent is not granted encrypter/decrypter on it."
  }

  assert {
    condition = (
      google_storage_bucket_iam_member.ledger_exports_writer[0].role == "roles/storage.objectCreator"
      && google_storage_bucket_iam_member.ledger_exports_writer[0].bucket == google_storage_bucket.ledger_exports[0].name
    )
    error_message = "The ledger's account is not an objectCreator on its export bucket alone; it must hold no read, delete or overwrite there."
  }

  assert {
    condition     = contains(keys(module.secrets.secret_ids), "qip-ledger-export-key")
    error_message = "The ledger's export signing-key secret is not created while a ledger is declared."
  }

  assert {
    condition = (
      google_secret_manager_secret_iam_member.ledger_export_key[0].role == "roles/secretmanager.secretAccessor"
      && google_secret_manager_secret_iam_member.ledger_export_key[0].secret_id == module.secrets.secret_ids["qip-ledger-export-key"]
    )
    error_message = "The ledger's account is not granted accessor on its one export signing-key secret."
  }
}

run "no_ledger_token_secret_exists_without_a_ledger" {
  command = plan

  assert {
    condition     = !contains(keys(module.secrets.secret_ids), "qip-fabric-token-ledgerd")
    error_message = "A ledger token secret exists in an environment that declares no ledger."
  }

  assert {
    condition = (
      !contains(keys(module.secrets.secret_ids), "qip-ledger-export-key")
      && length(google_storage_bucket.ledger_exports) == 0
      && length(google_kms_crypto_key.ledger_exports) == 0
    )
    error_message = "The export bucket, its key or its signing-key secret exists in an environment that declares no ledger; decision 33.362 creates nothing until the owner deploys."
  }
}

# The refusal half (terraform_plan.rs: every plan harness proves a refusal
# and an admission). The start-up settings above include a fabric URL the
# ledger dials over mutual TLS (ADR 0112); a ledger declared where the
# environment holds no pinned Google roots file could only refuse to start,
# so the root refuses the plan instead. Every other input is the admitted
# run's, so this fails on that one check alone.
run "a_ledger_without_the_pinned_roots_its_fabric_client_needs_is_refused" {
  command = plan

  variables {
    enable_spanner        = true
    google_tls_roots_file = null
    ledgerd = {
      zone             = "us-east4-a"
      boot_image       = "projects/ledger-plan-harness/global/images/qip-ledgerd-20261011"
      internal_address = "10.0.38.10"
      account_id       = "paper-book"
    }
  }

  expect_failures = [terraform_data.ledgerd_is_placed]
}
