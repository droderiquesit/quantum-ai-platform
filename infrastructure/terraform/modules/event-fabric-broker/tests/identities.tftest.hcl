# W4.2: the broker is a machine, not only a template.
#
# Until this harness the module declared an instance template and two DNS
# records and no instance, so `enabled = true` published a name for an
# address no machine held, and the template's startup script named a
# journal device (`/dev/sdb`) the template did not declare. Mocked
# provider, `command = plan`: no credential, no project.

mock_provider "google" {}

variables {
  project_id                      = "test-project"
  region                          = "us-east4"
  zone                            = "us-east4-a"
  enabled                         = true
  network_id                      = "projects/test-project/global/networks/fabric"
  subnet_id                       = "projects/test-project/regions/us-east4/subnetworks/control-fabric"
  boot_image                      = "projects/test-project/global/images/qip-broker-image"
  service_account_email           = "qip-dev-fabricd@test-project.iam.gserviceaccount.com"
  dns_zone_name                   = "fabric.qip-dev.internal"
  managed_zone                    = "qip-dev-fabric"
  broker_internal_addresses       = ["10.0.20.10"]
  network_tags                    = ["qip-dev-tz-control-fabric"]
  qip_events_config               = "{}"
  partitions                      = 1
  sustained_peak_bytes_per_second = 1638400
  qip_fabricd_config              = "{}"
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

# R12-SEC-9128 (b), decision 33.331: the broker holds each producer's token
# as a sha256 only, in the identities file `qip-fabricd` already reads:
# `<identity> <sha256>` per line. A token itself can never be a value here.
#
# Mutations: write `<identity>=<sha256>` lines (the format assertion fails);
# drop the identities-file line from fabricd.env (the env assertion fails).

run "the_broker_writes_each_token_hash_in_the_identities_format_and_names_the_file" {
  command = plan

  variables {
    identities = {
      "reflex:cell-local" = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
    }
  }

  assert {
    condition = strcontains(
      google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"],
      base64encode("reflex:cell-local 0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n"),
    )
    error_message = "the identities file is not `<identity> <sha256>` per line"
  }

  assert {
    condition     = strcontains(google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"], "\nQIP_EVENT_FABRIC_IDENTITIES_FILE=/etc/qip/fabricd-identities\n")
    error_message = "fabricd.env does not name the identities file"
  }
}

run "a_broker_with_no_identities_writes_no_file" {
  command = plan

  assert {
    condition     = !strcontains(google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"], "QIP_EVENT_FABRIC_IDENTITIES_FILE")
    error_message = "a broker with no token hashes names an identities file"
  }
}

run "a_token_in_place_of_its_hash_is_refused" {
  command = plan

  variables {
    identities = { "reflex:cell-local" = "not-a-sha256-but-a-token" }
  }

  expect_failures = [var.identities]
}
