variable "project_id" {
  type = string
}

variable "region" {
  type = string
}

variable "environment" {
  type = string
}

variable "labels" {
  type = map(string)
}

variable "key_ring_id" {
  description = "The platform's existing KMS key ring. Data-at-rest keys are created in it."
  type        = string
}

variable "network_id" {
  description = "The VPC every managed instance is reachable from, and only from."
  type        = string
}

# --- What this build can actually reach -------------------------------------
#
# `qip_storage::provider::StorageTarget::is_implemented` now returns true for
# six targets: Memory, File, Engine, CloudStorage, BigQuery and Memorystore.
# The three that remain — AlloyDb, Bigtable and Spanner — return a
# `required_configuration` naming the protocol obstacle rather than a missing
# credential, and the provider refuses to construct one rather than falling
# back to local files.
#
# An adapter existing is not the same as a service being reachable. All three
# implemented managed adapters still need a TLS-terminating proxy, because
# `qip_transport::http` has no TLS stack and refuses `https` by name; the two
# Google ones also need a bearer token this build cannot mint, since that means
# RSA-signing a JWT and ADR 0009 forbids in-tree crypto. So these stay
# default-false, but for a reason that has changed: it is now about what the
# deployment must supply, not about what the code cannot do.
#
# So each of these is default-false, and that is not timidity. Provisioning a
# database no code can open buys a bill, an attack surface and a row in an
# architecture diagram that reads as a working capability. The flag is how a
# deployment says "the adapter now exists and I have wired it", and until
# someone can say that, the honest state of this infrastructure is absent.
#
# Turning one on without writing its adapter will produce a healthy, empty,
# billable instance. That is the failure these defaults exist to prevent.

variable "enable_bigquery" {
  description = <<-EOT
    Research warehouse for attribution, backtest results and cost history.

    `qip_mesh::bigquery` is a working REST adapter. Enabling this still
    requires a TLS-terminating proxy at `QIP_GCP_ENDPOINT` and one token
    source, since this build cannot mint a credential.
  EOT
  type        = bool
  default     = false
}

variable "enable_cloud_storage" {
  description = <<-EOT
    Object storage for event-log archives, model artifacts and reports.

    `qip_storage::gcp::cloud_storage` is a working REST adapter implementing the
    `BlobStore` port. Enabling this still requires a TLS-terminating proxy at
    `QIP_GCP_ENDPOINT` and one token source. The evidence module provisions its
    own bucket independently of this flag.
  EOT
  type        = bool
  default     = false
}

variable "enable_alloydb" {
  description = <<-EOT
    Transactional records with foreign keys: entities, orders, portfolios.

    No adapter, and the obstacle is the protocol rather than a credential:
    AlloyDB has no REST data plane — its REST API is admin-only — so the only
    route to a row is the PostgreSQL wire protocol, including SCRAM-SHA-256 and
    per-type binary decoding. Use `StorageTarget::Engine` or add a driver
    deliberately.
  EOT
  type        = bool
  default     = false
}

variable "enable_bigtable" {
  description = <<-EOT
    Tick and order-book history at high write throughput.

    No adapter. The data plane is gRPC only, with no JSON surface for rows, so
    reaching it in-tree would mean HTTP/2 framing, HPACK and a protobuf codec.
  EOT
  type        = bool
  default     = false
}

variable "enable_memorystore" {
  description = <<-EOT
    Hot quotes, feature values and rate limits — values that can be recomputed
    if lost.

    `qip_storage::redis` is a working in-tree RESP client over a plain socket.
    See `memorystore_transit_encryption`: the default instance requires TLS and
    this client speaks plaintext, so one of the two must give.
  EOT
  type        = bool
  default     = false
}

variable "enable_spanner" {
  description = <<-EOT
    Only where a transaction must span regions; AlloyDB is cheaper everywhere
    else, which is why this is the last one to turn on rather than the first.

    No adapter, and the honest borderline case of the three: a REST data plane
    does exist, so this is a judgement rather than an impossibility. Reaching it
    means session pooling against a one-hour idle expiry, transaction selectors,
    TypeCode-tagged parameter binding and streaming partial result sets across
    resume tokens — and the efficient path is gRPC regardless.
  EOT
  type        = bool
  default     = false
}

variable "spanner_backup_schedule" {
  description = <<-EOT
    Whether the ledger's `positions` database takes a scheduled backup
    (R12-LEDGER-8140, owner decision 33.173): daily, incremental, each kept
    seven days, beside the seven-day point-in-time recovery the database's
    `version_retention_period` already holds.

    Off by default and in every committed environment, because a backup is
    billed storage and its ceiling is priced in the deploy brief, not here.
    Point-in-time recovery reaches back seven days and no further, and it
    lives in the database it would recover: a dropped database takes its
    version history with it. A backup is a separate resource that outlives
    the database, which is the case recovery is for.

    Refused while `enable_spanner` is false: a schedule with no database is
    a setting that reads as protection and backs up nothing.
  EOT
  type        = bool
  default     = false

  validation {
    condition     = !var.spanner_backup_schedule || var.enable_spanner
    error_message = "spanner_backup_schedule is true while enable_spanner is false; there is no ledger database to back up. Turn both on together, or neither."
  }
}

variable "spanner_min_processing_units" {
  description = <<-EOT
    The autoscaler's floor for the ledger's Spanner instance.

    Refused below 1000 (one node): the ledger's peak is the close, when
    reconciliation reads every book at once, and an autoscaler that starts
    from a sliver of a node scales after the commits have already queued.
    Whole nodes only, because above 1000 Spanner accepts processing units in
    multiples of 1000 and a plan carrying 1500 is refused at apply instead.
  EOT
  type        = number
  default     = 1000

  validation {
    condition     = var.spanner_min_processing_units >= 1000 && var.spanner_min_processing_units % 1000 == 0
    error_message = "spanner_min_processing_units must be a whole number of nodes (a multiple of 1000) and at least 1000; the ledger's floor is sized for the close, not for a quiet hour."
  }
}

# Default 1000, the floor: min = max, no autoscale-up (owner decisions 33.121
# and 33.169, 2026-12-10). The decision funds one node — USD 2,705 a month
# at the cited Enterprise Plus rate, a hard stop — and a ceiling of 3000, the
# default until 2026-12-11, let the autoscaler triple that bill on a busy
# close without anybody deciding to. A raised ceiling is an owner's priced
# decision, made here by passing a larger value, not a default.
variable "spanner_max_processing_units" {
  description = "The autoscaler's ceiling for the ledger's Spanner instance, in processing units (a multiple of 1000, at least the floor). Default 1000, the floor: decision 33.169 funds one node and no autoscale-up."
  type        = number
  default     = 1000

  validation {
    condition     = var.spanner_max_processing_units >= var.spanner_min_processing_units && var.spanner_max_processing_units % 1000 == 0
    error_message = "spanner_max_processing_units must be a multiple of 1000 and at least spanner_min_processing_units; a ceiling below the floor leaves the autoscaler nothing to do."
  }
}

variable "memorystore_transit_encryption" {
  description = <<-EOT
    Whether the cache requires TLS in transit.

    Default true, which is the safer instance and the one this build's client
    **cannot reach directly**: `qip_storage::redis` speaks RESP over a plain
    `std::net::TcpStream`, because the workspace permits two third-party crates
    and neither is a TLS stack. With this true, the deployment must put a
    TLS-terminating proxy inside the VPC between the workload and the instance.

    Setting it false makes the instance reachable by the client as written, at
    the cost of cache traffic crossing the VPC in clear text. That is the same
    trade `qip-transport` already documents and accepts for the mesh — peers
    inside one VPC, default-deny egress, no route in from outside — so it is a
    defensible choice rather than a broken one. It is not the default, because
    the weaker option should be the one someone has to ask for.

    Whichever is chosen, `StorageTarget::Memorystore`'s required configuration
    names it, so the two cannot silently disagree.
  EOT
  type        = bool
  default     = true
}

variable "deletion_protection" {
  description = <<-EOT
    Whether stateful resources refuse to be destroyed. Default true in every
    environment: a `terraform destroy` aimed at dev that reached prod is not a
    hypothetical, and the audit trail these hold is the evidence a regulator
    asks for.
  EOT
  type        = bool
  default     = true
}

variable "bucket_location" {
  description = <<-EOT
    Dual-region, multi-region or replicated location for research and archive
    buckets. Examples: 'US', 'EU', 'NAM4' (US dual-region). Must be compliant
    with residency policy. Per DATA-067, buckets must use replicated or
    dual-region storage, never single-region.
  EOT
  type        = string
  default     = "US" # Dual-region US

  validation {
    condition = (
      can(regex("^[A-Z0-9]+$", var.bucket_location)) &&
      length(var.bucket_location) > 0
    )
    error_message = "bucket_location must be a valid GCS location (e.g., 'US', 'EU', 'NAM4')."
  }
}

variable "archive_retention_days" {
  description = "How long the event-log archive is retained and locked against deletion."
  type        = number
  default     = 2557 # seven years

  # The lock cannot be shortened once applied, so a short value is a short
  # record for good: refuse anything under seven 365-day years here, at plan
  # time, rather than discover it in an investigation (R12-DATA-8125).
  validation {
    condition     = var.archive_retention_days >= 2555
    error_message = "archive_retention_days must be at least 2555 (seven years): the event archive's lock cannot be lengthened back once a shorter one is applied."
  }
}

variable "writer_service_accounts" {
  description = "Service account emails permitted to write. Least privilege, per workload."
  type        = list(string)
  default     = []
}

variable "archive_replicators" {
  description = <<-EOT
    Service account emails of the broker that writes the locked archive itself
    (R12-FABRIC-1027, R12-FABRIC-8092, R12-DATA-8125): it adds each sealed
    segment and reads it back before the segment counts as archived, so it
    holds object creator and object viewer on the archive bucket and nothing on
    the warehouse or the key (the Cloud Storage service agent holds the key). Separate from
    `writer_service_accounts` and `reader_service_accounts` on purpose: those
    also reach BigQuery, which the broker has no use for. Never delete, never
    overwrite, and the lock holds the rest.
  EOT
  type        = list(string)
  default     = []

  validation {
    condition     = alltrue([for a in var.archive_replicators : endswith(a, ".iam.gserviceaccount.com")])
    error_message = "archive_replicators are workload service account emails."
  }
}

variable "reader_service_accounts" {
  description = "Service account emails permitted to read."
  type        = list(string)
  default     = []
}

variable "spanner_default_leader" {
  description = <<-EOT
    The region the ledger's `positions` database leads from (ADR 0394,
    amending ADR 0393). Every read-write transaction commits through the
    leader, so it belongs where `qip-ledgerd`, the only writer, runs:
    `us-east4` under ADR 0035.

    Refused unless it is one of `nam3`'s two read-write regions, `us-east4`
    (Northern Virginia, Google's default leader for `nam3`) and `us-east1`
    (South Carolina), as Google's instance-configuration page listed them on
    2026-11-12. `us-central1` is `nam3`'s witness and holds no leader; any
    other region is not in the configuration at all, and Spanner would
    refuse the DDL at apply, after the instance had been created and billed.
  EOT
  type        = string
  default     = "us-east4"

  validation {
    condition     = contains(["us-east4", "us-east1"], var.spanner_default_leader)
    error_message = "spanner_default_leader must be a read-write region of nam3, the ledger's configuration (ADR 0394): us-east4 or us-east1. A witness region or a region outside nam3 cannot lead the positions database."
  }
}
