# qip-ledgerd: the ledger writer (ADR 0100 §2) on one Compute Engine machine.
#
# Why a machine and not a Cloud Run service. The ledger is the sole writer
# of the chain of double-entry postings for fills, journalled to a local
# store under `QIP_LEDGER_ARCHIVE_PATH` and fsynced before it acknowledges.
# A Cloud Run service has no disk that outlives an instance and may run two
# instances during a rollout — two writers of one chain. So: one machine,
# one persistent disk, no instance group (a group's surge creates the
# replacement before it retires the original, which is the property this
# workload must not have).
#
# The fourth paper-trading fence (ADR 0106) is the binary's: it parks any
# fill whose `simulated` flag is not true. Nothing here configures, relaxes
# or can relax it — there is no setting for it to read.
#
# Nothing is created unless the root is given a `ledgerd` object, which is
# null in every environment: no boot image carrying qip-ledgerd exists yet
# (`image.yml` bakes the execution node's image only).

resource "google_service_account" "ledgerd" {
  project      = var.project_id
  account_id   = "qip-${var.environment}-ledgerd"
  display_name = "qip ${var.environment} ledger writer"
  description  = "qip-ledgerd's machine identity: writes its own logs and metrics and nothing else (ADR 0100 §2)."
}

# There is no `google_service_account_key` in this module and there must
# never be one. The machine authenticates as the account above through the
# metadata server.

# Logs and metrics, and nothing else at project scope. The ledger reads the
# fabric over the network and writes its own disk. Its one other grant is on
# the ledger database alone, and it is not made here: the root hands this
# account to `modules/trust-zones` as the ledger's writer, so the only
# `spanner.databaseUser` binding in the tree stays the one that module makes
# against the one database, and nothing in this file can widen it to the
# project.
resource "google_project_iam_member" "logging" {
  project = var.project_id
  role    = "roles/logging.logWriter"
  member  = "serviceAccount:${google_service_account.ledgerd.email}"
}

resource "google_project_iam_member" "metrics" {
  project = var.project_id
  role    = "roles/monitoring.metricWriter"
  member  = "serviceAccount:${google_service_account.ledgerd.email}"
}

# The ledger's own broker token, readable by this account and by nothing
# else. The secret is created by modules/secrets; its value is written at
# release, by a person, and never by Terraform: a token in state is a token in
# every plan. This is the one permission the Spanner and fabric start-up
# rows add: secretmanager.secretAccessor on one named secret.
resource "google_secret_manager_secret_iam_member" "fabric_token" {
  project   = var.project_id
  secret_id = var.fabric_token_secret_id
  role      = "roles/secretmanager.secretAccessor"
  member    = "serviceAccount:${google_service_account.ledgerd.email}"
}

# The archive. Its own disk so that the machine can be replaced without the
# postings going with it. Labelled `qip_journal` so the backup module's
# snapshot schedule applies.
#
# Deliberately no `prevent_destroy`: closing the root's flag would then be a
# plan Terraform refuses (the shape infrastructure/CLAUDE.md records for the
# control plane's etcd key). The ledger's postings are derived from the
# fabric's P1 stream, which is the record; a ledger lost with its disk is
# rebuilt by replay, not lost.
resource "google_compute_disk" "archive" {
  project = var.project_id
  name    = "qip-${var.environment}-ledger-archive"
  zone    = var.zone
  type    = "pd-balanced"
  size    = var.archive_disk_size_gb

  labels = merge(var.labels, { component = "ledgerd", qip_journal = "true" })
}

# The ledger binary's own name for the environment it runs in (ADR 0113 §1,
# `qip-ledgerd/src/config.rs`): `dev`, `staging` or `prod`. The platform's
# environments are dev, test, stage and prod; `test` has no counterpart the
# binary admits, and guessing one would put a test ledger under a name its
# refusals were not written for, so a ledger in `test` is refused at plan
# rather than mapped.
locals {
  ledger_environments = {
    dev   = "dev"
    stage = "staging"
    prod  = "prod"
  }

  # R12-LEDGER-8141 (decision 33.362): the signed-export bucket and the
  # signing-key secret are the ledger's own, named from the environment and
  # project so the root's Terraform (`ledger_exports.tf`, `modules/secrets`) and
  # this module's startup script agree without another input. The bucket is
  # owned by the ledger and is not a prefix of the evidence bucket.
  export_bucket_name   = "qip-ledger-exports-${var.environment}-${var.project_id}"
  export_key_secret_id = "qip-ledger-export-key-${var.environment}"
}

# A shell reaches the ledger only through Identity-Aware Proxy, as on the
# execution node and the broker (decision 33.524): the post-deploy
# manifest-round-trip wrapper forwards the loopback egress proxy over IAP SSH
# and names the execution node or this machine. TCP 22 from the IAP range only,
# on the machine's own tag, and OS Login set in the metadata above.
resource "google_compute_firewall" "iap_ssh" {
  project = var.project_id
  name    = "qip-${var.environment}-ledgerd-iap-ssh"
  network = var.network_id

  direction = "INGRESS"
  priority  = 1000

  allow {
    protocol = "tcp"
    ports    = ["22"]
  }

  source_ranges = ["35.235.240.0/20"]
  target_tags   = ["qip-ledgerd"]
}

resource "google_compute_instance" "ledgerd" {
  project      = var.project_id
  name         = "qip-${var.environment}-ledgerd"
  zone         = var.zone
  machine_type = var.machine_type

  boot_disk {
    auto_delete = true
    initialize_params {
      image = var.boot_image
      type  = "pd-balanced"
    }
  }

  attached_disk {
    source      = google_compute_disk.archive.id
    device_name = "qip-ledger"
    mode        = "READ_WRITE"
  }

  # No `access_config`: no external address, so nothing outside the VPC can
  # reach the read API and the machine has no route out but the VPC's.
  #
  # The stable internal address is the interface's own `network_ip`, as the
  # broker's is, and not a `google_compute_address`. A reserved regional
  # address was declared here once; in this tree every regional
  # `google_compute_address` is a NAT gateway's external IP, and
  # `security_controls.rs` refuses one held by anything else, because a
  # reserved address on a machine is the shape of internet egress with no
  # gateway in front. An INTERNAL reservation is not that, but it is one
  # attribute away from it, and the machine needs no reservation to keep the
  # address it is created with.
  network_interface {
    network    = var.network_id
    subnetwork = var.subnet_id
    network_ip = var.internal_address
    stack_type = "IPV4_ONLY"
  }

  service_account {
    email  = google_service_account.ledgerd.email
    scopes = ["cloud-platform"]
  }

  metadata = {
    startup-script = templatefile("${path.module}/startup.sh.tftpl", {
      fabric_consumer_group    = var.fabric_consumer_group
      settlement_cycle_venues  = join(",", var.settlement_cycle_venues)
      listen_port              = var.listen_port
      metrics_port             = var.metrics_port
      admitted_peers           = join(",", var.admitted_peers)
      deployment               = var.environment
      cas_ca_pool              = var.workload_certificates.ca_pool
      cas_certificate_template = var.workload_certificates.certificate_template
      cas_lifetime_secs        = var.workload_certificates.lifetime_secs
      cas_trust_roots_base64   = base64encode(var.workload_certificates.trust_roots_pem)
      google_tls_roots_path    = var.google_tls_roots_path
      ledger_environment       = lookup(local.ledger_environments, var.environment, "")
      spanner_project          = var.ledger_database.project
      spanner_instance         = var.ledger_database.instance
      spanner_database         = var.ledger_database.database
      fabric_url               = var.fabric_url
      fabric_stream            = var.fabric_stream
      fabric_partitions        = var.fabric_partitions
      fabric_token_secret_id   = var.fabric_token_secret_id
      export_bucket            = local.export_bucket_name
      export_key_secret_id     = local.export_key_secret_id
      project_id               = var.project_id
      egress_bootstrap         = var.egress_bootstrap
      egress_port              = var.egress_port
    })
    enable-oslogin         = "TRUE"
    block-project-ssh-keys = "true"
  }

  tags = concat(var.network_tags, ["qip-ledgerd"])

  # The writer of the ledger chain boots shielded or not at all (SEC-070's
  # argument for the broker applies unchanged).
  shielded_instance_config {
    enable_secure_boot          = true
    enable_vtpm                 = true
    enable_integrity_monitoring = true
  }

  scheduling {
    automatic_restart   = true
    on_host_maintenance = "MIGRATE"
  }

  labels = merge(var.labels, { component = "ledgerd" })

  lifecycle {
    precondition {
      condition     = contains(keys(local.ledger_environments), var.environment)
      error_message = "qip-ledgerd names its environment `dev`, `staging` or `prod` (QIP_LEDGER_ENVIRONMENT), and this platform's ${var.environment} has no counterpart it admits. A ledger is declared in dev, stage or prod only; mapping another environment onto one of those names would put its ledger under refusals written for a different one."
    }
  }
}
