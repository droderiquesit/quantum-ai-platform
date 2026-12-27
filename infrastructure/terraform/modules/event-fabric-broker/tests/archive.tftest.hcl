# R12-FABRIC-1027, R12-FABRIC-8092, decision 33.273: the broker's archive target
# is rendered into its environment file, with the proxy the broker reaches
# Cloud Storage through. Planned rather than read. With no bucket archive the
# file names the directory target on the journal disk (R12-FABRIC-7034) so
# qip-fabricd still has exactly one archive target; with one, the landing and
# the retention-locked bucket are two names.

mock_provider "google" {}

variables {
  project_id                = "test-project"
  region                    = "us-central1"
  enabled                   = true
  network_id                = "projects/test-project/global/networks/default"
  subnet_id                 = "projects/test-project/regions/us-central1/subnetworks/default"
  machine_type              = "c4-standard-4"
  boot_image                = "projects/test-project/global/images/qip-broker-image"
  service_account_email     = "qip-broker@test-project.iam.gserviceaccount.com"
  dns_zone_name             = "event-fabric.internal"
  managed_zone              = "projects/test-project/managedZones/event-fabric-internal"
  broker_internal_addresses = ["10.0.1.10"]
  qip_events_config         = "base64encodedconfig"
  partitions                = 1
  # Required since the FABRIC-9182 zone-loss headroom check: the archive
  # suite was written before it and planned nothing at all without it.
  sustained_peak_bytes_per_second = 1638400
  zone                            = "us-central1-a"
  qip_fabricd_config              = "base64encodedconfig"
  deployment                      = "dev"
  google_tls_roots_path           = "/etc/qip/trust/google-roots.pem"
  admitted_peers                  = ["qip-dev-ledgerd.test-project.iam.gserviceaccount.com"]
  peer_accounts = {
    "qip-dev-ledgerd.test-project.iam.gserviceaccount.com" = {
      service_account = "qip-dev-ledgerd@test-project.iam.gserviceaccount.com"
      identity        = "ledger"
    }
  }
  workload_certificates = {
    ca_pool              = "projects/test-project/locations/us-east4/caPools/qip-dev-internal"
    certificate_template = "projects/test-project/locations/us-east4/certificateTemplates/qip-dev-workload"
    lifetime_secs        = 86400
    trust_roots_pem      = "-----BEGIN CERTIFICATE-----\nMIIB\n-----END CERTIFICATE-----\n"
  }
}

run "an_archive_is_rendered_as_the_landing_bucket_the_locked_bucket_and_the_proxy" {
  command = plan

  variables {
    egress_endpoint  = "http://127.0.0.1:9101"
    egress_bootstrap = "static_resources:\n${join("\n", [for i in range(60) : "  # bootstrap line ${i} keeps this fixture past the one-kilobyte floor the module refuses below"])}\n"
    archive          = { bucket = "qip-dev-segments", locked_bucket = "qip-dev-event-archive", prefix = "broker-0" }
  }

  assert {
    condition = alltrue([
      for line in [
        "\nQIP_EVENT_FABRIC_ARCHIVE_BUCKET=qip-dev-segments\n",
        "\nQIP_EVENT_FABRIC_ARCHIVE_PREFIX=broker-0\n",
        "\nQIP_EVENT_FABRIC_LOCKED_ARCHIVE_BUCKET=qip-dev-event-archive\n",
        "\nQIP_GCP_ENDPOINT=http://127.0.0.1:9101\n",
        "\nQIP_GCP_METADATA_SERVER=1\n",
      ] : strcontains(google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"], line)
    ])
    error_message = "the broker's environment file does not carry the landing bucket, the locked bucket, the prefix and the proxy"
  }
}

run "no_bucket_archive_renders_the_directory_archive_target" {
  command = plan

  assert {
    condition = alltrue([
      for line in [
        "\nQIP_EVENT_FABRIC_DATA_DIR=/var/lib/qip/journal/data\n",
        "\nQIP_EVENT_FABRIC_ARCHIVE_DIR=/var/lib/qip/journal/archive\n",
      ] : strcontains(google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"], line)
    ]) && !strcontains(google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"], "QIP_EVENT_FABRIC_ARCHIVE_BUCKET") && !strcontains(google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"], "QIP_EVENT_FABRIC_LOCKED_ARCHIVE_BUCKET")
    error_message = "a broker with no bucket archive has no directory archive target or was given two archive targets"
  }
}

run "an_archive_with_no_egress_path_is_refused" {
  command = plan

  variables {
    archive = { bucket = "qip-dev-segments", locked_bucket = "qip-dev-event-archive" }
  }

  expect_failures = [google_compute_instance_from_template.event_fabric_broker]
}

run "the_landing_bucket_as_the_only_copy_is_refused" {
  command = plan

  variables {
    archive = { bucket = "qip-dev-segments", locked_bucket = "qip-dev-segments" }
  }

  expect_failures = [var.archive]
}

run "a_bucket_name_that_could_write_a_second_line_is_refused" {
  command = plan

  variables {
    archive = { bucket = "qip-dev-segments\nQIP_X=1", locked_bucket = "qip-dev-event-archive" }
  }

  expect_failures = [var.archive]
}
