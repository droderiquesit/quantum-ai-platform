# W4.2: qip-ledgerd is provisionable from committed configuration.
#
# Mocked provider, `command = plan` throughout: no credential, no project,
# nothing created.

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

  # The read API's readers by allowlist (decision 33.315): qip-api's SAN, the
  # form security.tf derives from the account email.
  admitted_peers = ["qip-dev-api.test-project.iam.gserviceaccount.com"]

  workload_certificates = {
    ca_pool              = "projects/test-project/locations/us-east4/caPools/qip-dev-internal"
    certificate_template = "projects/test-project/locations/us-east4/certificateTemplates/qip-dev-workload"
    lifetime_secs        = 86400
    trust_roots_pem      = "-----BEGIN CERTIFICATE-----\nMIIB\n-----END CERTIFICATE-----\n"
  }
}

run "the_ledger_has_an_iap_ssh_door_and_os_login_for_the_manifest_round_trip" {
  command = plan

  assert {
    condition     = google_compute_instance.ledgerd.metadata["enable-oslogin"] == "TRUE"
    error_message = "The ledger machine allows SSH without OS Login, so IAP SSH cannot authenticate the operator by identity."
  }

  assert {
    condition     = google_compute_instance.ledgerd.metadata["block-project-ssh-keys"] == "true"
    error_message = "The ledger machine admits project-wide SSH keys; the only shell door is IAP with OS Login."
  }

  assert {
    condition     = google_compute_firewall.iap_ssh.direction == "INGRESS" && google_compute_firewall.iap_ssh.network == "projects/test-project/global/networks/service"
    error_message = "The ledger's IAP ssh rule is not an ingress rule on the ledger's network."
  }

  assert {
    condition     = one(google_compute_firewall.iap_ssh.allow).protocol == "tcp" && join(",", one(google_compute_firewall.iap_ssh.allow).ports) == "22"
    error_message = "The ledger's IAP ssh rule admits something other than tcp 22."
  }

  assert {
    condition     = join(",", google_compute_firewall.iap_ssh.source_ranges) == "35.235.240.0/20"
    error_message = "The ledger's IAP ssh rule's source is not exactly Google's IAP range, 35.235.240.0/20."
  }

  assert {
    condition     = join(",", google_compute_firewall.iap_ssh.target_tags) == "qip-ledgerd"
    error_message = "The ledger's IAP ssh rule does not target the ledger machine's own tag alone."
  }
}

run "the_ledger_is_one_machine_with_no_external_address_on_its_own_archive_disk" {
  command = plan

  assert {
    condition     = length(google_compute_instance.ledgerd.network_interface[0].access_config) == 0
    error_message = "The ledger machine has an external address."
  }

  assert {
    condition     = google_compute_instance.ledgerd.network_interface[0].network_ip == "10.0.21.10"
    error_message = "The ledger machine is not on the stable internal address its read API is published at."
  }

  assert {
    condition     = google_compute_instance.ledgerd.attached_disk[0].device_name == "qip-ledger"
    error_message = "The archive disk is not attached as `qip-ledger`, so the startup script mounts nothing."
  }

  assert {
    condition     = strcontains(google_compute_instance.ledgerd.metadata["startup-script"], "/dev/disk/by-id/google-qip-ledger")
    error_message = "The startup script does not mount the disk the machine is given."
  }

  assert {
    condition     = google_compute_instance.ledgerd.shielded_instance_config[0].enable_secure_boot
    error_message = "The ledger writer boots without secure boot."
  }

  assert {
    condition     = contains(google_compute_instance.ledgerd.tags, "qip-dev-tz-ledger")
    error_message = "The ledger does not carry its trust zone's tag."
  }
}

# Telemetry and nothing else.
run "the_ledger_identity_holds_only_telemetry_roles" {
  command = plan

  assert {
    condition = (
      google_project_iam_member.logging.role == "roles/logging.logWriter"
      && google_project_iam_member.metrics.role == "roles/monitoring.metricWriter"
    )
    error_message = "The ledger's identity holds something other than log and metric writing."
  }
}

# Decision 33.448: the ledger is not told a book name. The module wrote
# QIP_LEDGER_ACCOUNT_ID, validated at plan time and read by nothing, until
# 2026-12-19; no requirement keys the ledger on a configured book name. Two
# runs that held the name's shape (shell syntax refused, a numeric account
# number refused) went with the variable, because the property they proved is
# gone with it; this holds the absence.
run "the_ledger_is_not_told_a_book_name" {
  command = plan

  assert {
    condition     = !strcontains(google_compute_instance.ledgerd.metadata["startup-script"], "QIP_LEDGER_ACCOUNT_ID")
    error_message = "The ledger's environment file names a book the binary never reads (decision 33.448)."
  }
}

run "an_image_family_is_refused" {
  command = plan

  variables {
    boot_image = "projects/test-project/global/images/family/qip-ledgerd"
  }

  expect_failures = [var.boot_image]
}

run "a_ledger_with_no_zone_tag_is_refused" {
  command = plan

  variables {
    network_tags = []
  }

  expect_failures = [var.network_tags]
}

# Item 10: the ledger's fabric client is mutual TLS on a CA Service workload
# certificate, and qip-ledgerd refuses plaintext outside `local`.
run "the_ledger_is_told_its_deployment_and_its_workload_certificate" {
  command = plan

  assert {
    condition = alltrue([
      for line in [
        "\nQIP_DEPLOYMENT=dev\n",
        "\nQIP_TLS_MODE=cas\n",
        "\nQIP_CAS_CA_POOL=projects/test-project/locations/us-east4/caPools/qip-dev-internal\n",
        "\nQIP_CAS_CERTIFICATE_TEMPLATE=projects/test-project/locations/us-east4/certificateTemplates/qip-dev-workload\n",
        "\nQIP_CAS_LIFETIME_SECS=86400\n",
        "\nQIP_TLS_TRUST_ROOTS_PATH=/etc/qip/tls-trust-roots.pem\n",
        "\nQIP_GOOGLE_TLS_ROOTS_PATH=/etc/qip/trust/google-roots.pem\n",
      ] : strcontains(google_compute_instance.ledgerd.metadata["startup-script"], line)
    ])
    error_message = "The ledger's environment file lacks a variable qip-ledgerd needs for its mTLS fabric client."
  }

  # Without the allowlist the read API serves any certificate the pool
  # issued, so every workload holding one could read the whole ledger.
  assert {
    condition     = strcontains(google_compute_instance.ledgerd.metadata["startup-script"], "\nQIP_LEDGER_ADMITTED_PEERS=qip-dev-api.test-project.iam.gserviceaccount.com\n")
    error_message = "The ledger's environment file does not name its admitted readers, so the read API would serve every pool certificate."
  }
}

# R12-LEDGER-5006: the ledger is told which venues settle on a cycle, so a
# purchase's cash waits in in_settlement and reads as a pending payable. A
# ledger told none books every fill's cash at once and owes nothing.
run "the_ledger_is_told_the_venues_that_settle_on_a_cycle" {
  command = plan

  assert {
    condition     = strcontains(google_compute_instance.ledgerd.metadata["startup-script"], "\nQIP_LEDGER_SETTLEMENT_CYCLE_VENUES=simulated-1,simulated-venue\n")
    error_message = "The ledger's environment file does not name the venues the committed producers fill at."
  }
}

run "a_blank_settlement_venue_is_refused" {
  command = plan

  variables {
    settlement_cycle_venues = ["XNYS", ""]
  }

  expect_failures = [var.settlement_cycle_venues]
}

# An empty allowlist serves every pool certificate; the module refuses it
# rather than reading it as "no restriction".
run "a_ledger_admitting_no_named_reader_is_refused" {
  command = plan

  variables {
    admitted_peers = []
  }

  expect_failures = [var.admitted_peers]
}

# The list is written by a shell heredoc, so a peer carrying shell syntax is
# an injection into the ledger's environment file.
run "an_admitted_peer_carrying_shell_syntax_is_refused" {
  command = plan

  variables {
    admitted_peers = ["qip-dev-api.example$(id)"]
  }

  expect_failures = [var.admitted_peers]
}

run "a_ledger_certificate_living_longer_than_a_day_is_refused" {
  command = plan

  variables {
    workload_certificates = {
      ca_pool              = "projects/test-project/locations/us-east4/caPools/qip-dev-internal"
      certificate_template = "projects/test-project/locations/us-east4/certificateTemplates/qip-dev-workload"
      lifetime_secs        = 2592000
      trust_roots_pem      = "-----BEGIN CERTIFICATE-----\nMIIB\n-----END CERTIFICATE-----\n"
    }
  }

  expect_failures = [var.workload_certificates]
}

# ADR 0113 §1: a deployed ledger commits to Spanner and refuses a local store,
# so the environment file must name the store, the database and the binary's
# own environment. Until 2026-12-11 it named none of them, and a ledger
# machine built from this module could only refuse to start.
# Mutation: delete any one line from the template's `ledgerd.env` heredoc.
run "the_ledger_is_configured_to_commit_to_its_spanner_database" {
  command = plan

  assert {
    condition = alltrue([
      for line in [
        "QIP_LEDGER_ENVIRONMENT=dev\n",
        "QIP_LEDGER_STORE=spanner\n",
        "QIP_LEDGER_SPANNER_PROJECT=test-project\n",
        "QIP_LEDGER_SPANNER_INSTANCE=qip-dev-global\n",
        "QIP_LEDGER_SPANNER_DATABASE=positions\n",
        "QIP_GCP_METADATA_SERVER=1\n",
      ] : strcontains(google_compute_instance.ledgerd.metadata["startup-script"], line)
    ])
    error_message = "The ledger's environment file does not name its environment, a Spanner store and the database it commits to, with the machine's own account as the credential."
  }

  assert {
    condition     = !strcontains(google_compute_instance.ledgerd.metadata["startup-script"], "QIP_LEDGER_STORE=local")
    error_message = "A deployed ledger is configured for a local store, which the binary refuses."
  }
}

# The platform's `stage` is the binary's `staging`; a straight copy of the
# platform name would be refused by the binary at start.
run "stage_is_written_as_the_binarys_staging" {
  command = plan

  variables {
    environment = "stage"
  }

  assert {
    condition     = strcontains(google_compute_instance.ledgerd.metadata["startup-script"], "QIP_LEDGER_ENVIRONMENT=staging\n")
    error_message = "stage did not reach the ledger as `staging`."
  }
}

# `test` has no counterpart the binary admits; refused rather than guessed.
run "a_ledger_in_an_environment_the_binary_cannot_name_is_refused" {
  command = plan

  variables {
    environment = "test"
  }

  expect_failures = [google_compute_instance.ledgerd]
}

run "a_database_name_carrying_shell_syntax_is_refused" {
  command = plan

  variables {
    ledger_database = {
      project  = "test-project"
      instance = "qip-dev-global"
      database = "positions$(reboot)"
    }
  }

  expect_failures = [var.ledger_database]
}

# R12-LEDGER-5011/5013/5018: every setting LedgerConfig::parse requires is
# written. Until 2026-12-18 the three fabric lines were absent and a deployed
# ledger exited at start naming QIP_LEDGER_FABRIC_URL. The token is a `_FILE`
# path, never a value.
run "the_ledger_is_told_where_to_read_and_what_to_read" {
  command = plan

  assert {
    condition = alltrue([
      for line in [
        "\nQIP_LEDGER_FABRIC_URL=https://10.0.30.10:9200\n",
        "\nQIP_LEDGER_FABRIC_STREAM=reflex-outcomes.local\n",
        "\nQIP_LEDGER_FABRIC_PARTITIONS=1\n",
        "\nQIP_LEDGER_FABRIC_TOKEN_FILE=/etc/qip/fabric-token\n",
      ] : strcontains(google_compute_instance.ledgerd.metadata["startup-script"], line)
    ])
    error_message = "The ledger's environment file lacks a fabric setting LedgerConfig::parse requires, or names the token as a value rather than a _FILE path."
  }

  assert {
    condition     = !strcontains(google_compute_instance.ledgerd.metadata["startup-script"], "QIP_LEDGER_FABRIC_TOKEN=")
    error_message = "The fabric token is written as an environment value; a secret reaches the process as a file."
  }

  assert {
    condition     = google_secret_manager_secret_iam_member.fabric_token.secret_id == "qip-fabric-token-ledgerd-dev" && google_secret_manager_secret_iam_member.fabric_token.role == "roles/secretmanager.secretAccessor"
    error_message = "The ledger's account is not granted accessor on its own token secret, or the grant is wider than that one secret."
  }
}

# R12-LEDGER-10041/10163/10179: the route. QIP_GCP_ENDPOINT is the loopback
# of a proxy this machine runs, whose bootstrap dials spanner.googleapis.com
# and nothing else, and the ledger is ordered after it.
run "the_ledger_reaches_spanner_only_through_its_own_loopback_proxy" {
  command = plan

  assert {
    condition     = strcontains(google_compute_instance.ledgerd.metadata["startup-script"], "\nQIP_GCP_ENDPOINT=http://127.0.0.1:9101\n")
    error_message = "The ledger has no QIP_GCP_ENDPOINT, so its Spanner client has no route and the binary refuses to start."
  }

  assert {
    condition     = strcontains(google_compute_instance.ledgerd.metadata["startup-script"], "host_rewrite_literal: spanner.googleapis.com")
    error_message = "The rendered proxy bootstrap does not route to spanner.googleapis.com."
  }

  assert {
    condition = (
      strcontains(google_compute_instance.ledgerd.metadata["startup-script"], "Requires=qip-egress.service")
      && strcontains(google_compute_instance.ledgerd.metadata["startup-script"], "systemctl restart qip-egress.service")
    )
    error_message = "The ledger is not ordered after, and bound to, its egress proxy."
  }

  assert {
    condition     = !strcontains(google_compute_instance.ledgerd.metadata["startup-script"], "storage.googleapis.com") && !strcontains(google_compute_instance.ledgerd.metadata["startup-script"], "bigquery.googleapis.com")
    error_message = "The ledger's proxy carries another Google API's route; only Spanner was granted."
  }
}

run "a_bootstrap_dialling_a_second_host_is_refused" {
  command = plan

  variables {
    egress_bootstrap = file("../../../egress/envoy.yaml")
  }

  expect_failures = [var.egress_bootstrap]
}

run "a_fabric_url_with_a_path_or_plaintext_is_refused" {
  command = plan

  variables {
    fabric_url = "http://10.0.30.10:9200"
  }

  expect_failures = [var.fabric_url]
}

run "a_fabric_url_with_a_path_is_refused" {
  command = plan

  variables {
    fabric_url = "https://10.0.30.10:9200/v1"
  }

  expect_failures = [var.fabric_url]
}

run "zero_fabric_partitions_are_refused" {
  command = plan

  variables {
    fabric_partitions = 0
  }

  expect_failures = [var.fabric_partitions]
}

run "a_token_secret_that_is_not_a_fabric_token_is_refused" {
  command = plan

  variables {
    fabric_token_secret_id = "qip-venue-credential-dev"
  }

  expect_failures = [var.fabric_token_secret_id]
}

run "a_shell_carrying_stream_name_is_refused" {
  command = plan

  variables {
    fabric_stream = "x$(id)"
  }

  expect_failures = [var.fabric_stream]
}
