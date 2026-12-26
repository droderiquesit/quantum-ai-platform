# R12-LEDGER-8141 (decision 33.362): the ledger machine is told its own
# retention-locked export bucket and the mounted signing-key file. The bucket
# and secret themselves are planned in the root (`ledger_exports.tf` and
# `modules/secrets`); this harness holds the module's half: the startup script
# names the same bucket and secret, fetches the key to a 0400 file and writes
# both settings to the binary's environment file.
#
# Mocked provider, `command = plan` throughout: no credential, nothing created.

mock_provider "google" {}

variables {
  project_id       = "test-project"
  environment      = "dev"
  zone             = "us-east4-a"
  network_id       = "projects/test-project/global/networks/service"
  subnet_id        = "projects/test-project/regions/us-east4/subnetworks/qip-dev-tz-ledger"
  network_tags     = ["qip-dev-tz-ledger"]
  internal_address = "10.0.21.10"
  boot_image       = "projects/test-project/global/images/qip-ledgerd-20261011"

  ledger_database = {
    project  = "test-project"
    instance = "qip-dev-global"
    database = "positions"
  }

  google_tls_roots_path = "/etc/qip/trust/google-roots.pem"

  fabric_url             = "https://10.0.30.10:9200"
  fabric_stream          = "reflex-outcomes.local"
  fabric_partitions      = 1
  fabric_token_secret_id = "qip-fabric-token-ledgerd-dev"
  egress_bootstrap       = file("../../../egress/envoy-ledgerd.yaml")

  admitted_peers = ["qip-dev-api.test-project.iam.gserviceaccount.com"]

  workload_certificates = {
    ca_pool              = "projects/test-project/locations/us-east4/caPools/qip-dev-internal"
    certificate_template = "projects/test-project/locations/us-east4/certificateTemplates/qip-dev-workload"
    lifetime_secs        = 86400
    trust_roots_pem      = "-----BEGIN CERTIFICATE-----\nMIIB\n-----END CERTIFICATE-----\n"
  }
}

run "the_ledger_is_told_its_own_locked_bucket_and_the_mounted_signing_key_file" {
  command = plan

  assert {
    condition = alltrue([
      for line in [
        "\nQIP_LEDGER_EXPORT_BUCKET=qip-ledger-exports-dev-test-project\n",
        "\nQIP_LEDGER_EXPORT_KEY_FILE=/etc/qip/export-key\n",
      ] : strcontains(google_compute_instance.ledgerd.metadata["startup-script"], line)
    ])
    error_message = "The ledger's environment file lacks the export bucket or the key-file path, so the signed-export arm (R12-LEDGER-8141) has no input."
  }

  assert {
    condition     = !strcontains(google_compute_instance.ledgerd.metadata["startup-script"], "QIP_LEDGER_EXPORT_KEY=")
    error_message = "The export signing key is written as an environment value; a secret reaches the process only as a file."
  }

  assert {
    condition     = strcontains(google_compute_instance.ledgerd.metadata["startup-script"], "/usr/local/bin/qip-fetch-secret \"test-project\" \"qip-ledger-export-key-dev\" /etc/qip/export-key")
    error_message = "The startup script does not fetch the export signing key from its own Secret Manager secret to /etc/qip/export-key."
  }

  assert {
    condition = (
      strcontains(google_compute_instance.ledgerd.metadata["startup-script"], "chown qip-ledger:qip-ledger /etc/qip/export-key")
      && strcontains(google_compute_instance.ledgerd.metadata["startup-script"], "chmod 0400 /etc/qip/export-key")
    )
    error_message = "The fetched export signing key is not owned by the qip-ledger user and readable by that user alone."
  }
}

run "the_export_bucket_is_the_ledgers_own_and_not_a_prefix_of_the_evidence_bucket" {
  command = plan

  assert {
    condition     = strcontains(google_compute_instance.ledgerd.metadata["startup-script"], "\nQIP_LEDGER_EXPORT_BUCKET=qip-ledger-exports-dev-test-project\n")
    error_message = "The export bucket name is not qip-ledger-exports-<environment>-<project>."
  }

  assert {
    condition     = !strcontains(google_compute_instance.ledgerd.metadata["startup-script"], "qip-evidence-")
    error_message = "The export bucket names the evidence bucket; decision 33.362 gives exports their own locked bucket."
  }
}

run "stage_names_the_stage_export_secret" {
  command = plan

  variables {
    environment = "stage"
  }

  assert {
    condition     = strcontains(google_compute_instance.ledgerd.metadata["startup-script"], "/usr/local/bin/qip-fetch-secret \"test-project\" \"qip-ledger-export-key-stage\" /etc/qip/export-key")
    error_message = "The stage ledger does not fetch the stage export signing-key secret that modules/secrets creates."
  }

  assert {
    condition     = strcontains(google_compute_instance.ledgerd.metadata["startup-script"], "\nQIP_LEDGER_EXPORT_BUCKET=qip-ledger-exports-stage-test-project\n")
    error_message = "The stage ledger is not told the stage export bucket."
  }
}

run "a_project_id_carrying_shell_syntax_is_refused" {
  command = plan

  variables {
    project_id = "test-project$(reboot)"
  }

  expect_failures = [var.project_id]
}
