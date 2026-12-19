# Every value below that reaches the startup script is substituted by
# `templatefile`, which escapes nothing, into a script that runs as root
# (infrastructure/CLAUDE.md). Each such variable carries a validation that
# confines it to a character set no shell reads as syntax; adding a
# substitution without one reopens that hole.

variable "project_id" {
  type        = string
  description = "GCP project ID."
  nullable    = false
}

variable "environment" {
  type        = string
  description = "Environment name; prefixes every resource."
  nullable    = false

  validation {
    condition     = can(regex("^[a-z][a-z0-9-]{0,15}$", var.environment))
    error_message = "environment is lowercase letters, digits and '-', starting with a letter."
  }
}

variable "labels" {
  type        = map(string)
  description = "Labels every resource carries."
  default     = {}
}

variable "zone" {
  type        = string
  description = "Compute Engine zone the ledger machine and its archive disk live in."
  nullable    = false

  validation {
    condition     = can(regex("^[a-z]+-[a-z]+[0-9]+-[a-z]$", var.zone))
    error_message = "zone is a Compute Engine zone such as us-east4-a."
  }
}

variable "network_id" {
  type        = string
  description = "The network the ledger zone's subnet is in."
  nullable    = false
}

variable "subnet_id" {
  type        = string
  description = "The ledger trust zone's subnet."
  nullable    = false
}

variable "network_tags" {
  type        = list(string)
  description = "Network tags, first among them the ledger trust zone's, so the zone's default-deny and its declared paths apply to the machine."
  nullable    = false

  validation {
    condition     = length(var.network_tags) > 0
    error_message = "The ledger carries at least its trust zone's tag; a machine with none is outside every boundary modules/trust-zones draws."
  }
}

variable "internal_address" {
  type        = string
  description = "The stable internal IPv4 address the read API answers on."
  nullable    = false

  validation {
    condition     = can(regex("^([0-9]{1,3}\\.){3}[0-9]{1,3}$", var.internal_address))
    error_message = "internal_address is an IPv4 address such as 10.0.21.10."
  }
}

variable "boot_image" {
  type        = string
  description = "Boot image carrying qip-ledgerd and its systemd unit, as a self-link to one image, never a family."
  nullable    = false

  validation {
    condition     = can(regex("^projects/[a-z0-9-]+/global/images/[a-z0-9-]+$", var.boot_image))
    error_message = "boot_image is a self-link to one image (projects/<p>/global/images/<name>). A family moves under the machine after the review that approved it."
  }
}

variable "machine_type" {
  type        = string
  description = "Machine type for the ledger."
  default     = "e2-standard-2"
  nullable    = false
}

variable "archive_disk_size_gb" {
  type        = number
  description = "Size of the ledger archive disk in GB."
  default     = 50
  nullable    = false

  validation {
    condition     = var.archive_disk_size_gb >= 10
    error_message = "archive_disk_size_gb must be at least 10."
  }
}

variable "account_id" {
  type        = string
  description = "The ledger's book identifier (QIP_LEDGER_ACCOUNT_ID): an internal name such as `paper-book`, never a venue or bank account number."
  nullable    = false

  validation {
    condition     = can(regex("^[a-z][a-z0-9-]{0,62}$", var.account_id))
    error_message = "account_id is an internal book name of lowercase letters, digits and '-', starting with a letter. A venue or bank account number does not belong in committed configuration."
  }
}

variable "fabric_consumer_group" {
  type        = string
  description = "The event-fabric consumer group the ledger reads P1 outcomes as (QIP_LEDGER_FABRIC_CONSUMER_GROUP)."
  default     = "qip-ledgerd"
  nullable    = false

  validation {
    condition     = can(regex("^[a-z][a-z0-9-]{0,62}$", var.fabric_consumer_group))
    error_message = "fabric_consumer_group is lowercase letters, digits and '-', starting with a letter."
  }
}

variable "settlement_cycle_venues" {
  type        = list(string)
  description = "Venues whose paper fills settle on a cycle, so a fill's cash waits in in_settlement until the venue's Settled record (QIP_LEDGER_SETTLEMENT_CYCLE_VENUES, ADR 0440, R12-LEDGER-5006)."
  # The venues the committed producers stamp their paper fills with: the
  # desk's SimulatedBroker ("simulated-venue", qip-execution-engine
  # broker.rs) and dev's execution node ("simulated-1", the one key of
  # execution_nodes["newyork-1"].venues). Both trade the committed universe,
  # which is equities, and the shipped class table settles equity on T+1
  # (AssetClassRegistry::shipped, ClassSettlement::Exchange(T1)). A venue
  # left off books its cash at the fill and owes no pending payable, which
  # reads as a desk owing nothing it has not settled. The universe's listing
  # codes (XNYS, XLON, XPAR) are not here: no committed fill carries them.
  default  = ["simulated-1", "simulated-venue"]
  nullable = false

  validation {
    condition     = alltrue([for venue in var.settlement_cycle_venues : can(regex("^[A-Za-z0-9][A-Za-z0-9_-]{0,63}$", venue))])
    error_message = "settlement_cycle_venues names venues as the ids fills carry (letters, digits, '_' or '-'), none blank: ledgerd refuses a blank venue at start, and a refusal at plan time is cheaper."
  }
}

variable "listen_port" {
  type        = number
  description = "Port the read-side API listens on, on the internal address."
  default     = 8090
  nullable    = false

  validation {
    condition     = var.listen_port > 1024 && var.listen_port < 65536 && floor(var.listen_port) == var.listen_port
    error_message = "listen_port is a whole number between 1025 and 65535."
  }
}

variable "metrics_port" {
  type        = number
  description = "Loopback port of the ledger's metrics-only listener (QIP_LEDGER_METRICS_LISTEN, R12-OBS-9162) that the Ops Agent scrapes. Never the read API's port."
  default     = 9202
  nullable    = false

  validation {
    condition     = var.metrics_port > 1024 && var.metrics_port < 65536 && floor(var.metrics_port) == var.metrics_port && var.metrics_port != var.listen_port
    error_message = "metrics_port is a whole number between 1025 and 65535 that differs from listen_port: the ledger refuses a metrics listener that shares the read API's."
  }
}

# ADR 0112: the ledger's fabric client is mutual TLS on a CA Service workload
# certificate, and the binary refuses plaintext outside `local`. Its
# deployment is `var.environment` (QIP_DEPLOYMENT), already validated above.

variable "workload_certificates" {
  description = <<-EOT
    The CA Service pool and template qip-ledgerd requests its mTLS workload
    certificate from (ADR 0112 §2), the lifetime it asks for, and the pool's
    CA certificates it verifies the broker against. Full resource names by
    project id, the form the requester grant's IAM condition matches.
  EOT

  type = object({
    ca_pool              = string
    certificate_template = string
    lifetime_secs        = number
    trust_roots_pem      = string
  })
  nullable = false

  validation {
    condition = (
      can(regex("^projects/[a-z][a-z0-9-]{4,28}[a-z0-9]/locations/[a-z0-9-]+/caPools/[A-Za-z0-9_-]+$", var.workload_certificates.ca_pool))
      && can(regex("^projects/[a-z][a-z0-9-]{4,28}[a-z0-9]/locations/[a-z0-9-]+/certificateTemplates/[A-Za-z0-9_-]+$", var.workload_certificates.certificate_template))
    )
    error_message = "workload_certificates names the CA pool and the template by full resource name with a project id; both are written into the ledger's environment file."
  }

  validation {
    condition     = var.workload_certificates.lifetime_secs >= 3600 && var.workload_certificates.lifetime_secs <= 86400 && floor(var.workload_certificates.lifetime_secs) == var.workload_certificates.lifetime_secs
    error_message = "workload_certificates.lifetime_secs is a whole number of seconds from an hour to a day (ADR 0112 §2)."
  }

  validation {
    condition     = strcontains(var.workload_certificates.trust_roots_pem, "-----BEGIN CERTIFICATE-----")
    error_message = "workload_certificates.trust_roots_pem is the CA pool's PEM certificates."
  }
}

variable "google_tls_roots_path" {
  type        = string
  description = "Where the boot image carries the pinned Google roots qip-ledgerd authenticates CA Service and Spanner against: /etc/qip/trust/<file>.pem."
  nullable    = false

  validation {
    condition     = can(regex("^/etc/qip/trust/[a-z0-9-]+\\.pem$", var.google_tls_roots_path))
    error_message = "google_tls_roots_path is /etc/qip/trust/<name>.pem."
  }
}

# The store of record (ADR 0113 §1). `qip-ledgerd` refuses `local` in any
# deployed environment and refuses to start on a Spanner database it cannot
# reach, so a ledger machine whose environment file named no database was a
# machine that could only ever refuse to start: until 2026-12-11 this module
# wrote neither `QIP_LEDGER_ENVIRONMENT` nor any `QIP_LEDGER_SPANNER_*`
# variable, and the root had no way to hand it one. Required, not nullable,
# for the binary's own reason — there is no deployed ledger without it.
#
# Every field is substituted into a root-run script, so each is held to the
# identifier shape Spanner itself admits; a newline or `$(...)` here would be
# a line or a command nobody reviewed.
variable "ledger_database" {
  description = "The Spanner database the ledger commits to: the project, the instance and the database, by id (QIP_LEDGER_SPANNER_PROJECT, _INSTANCE, _DATABASE)."

  type = object({
    project  = string
    instance = string
    database = string
  })
  nullable = false

  validation {
    condition = (
      can(regex("^[a-z][a-z0-9-]{4,28}[a-z0-9]$", var.ledger_database.project))
      && can(regex("^[a-z][a-z0-9-]{0,62}[a-z0-9]$", var.ledger_database.instance))
      && can(regex("^[a-z][a-z0-9_-]{0,28}[a-z0-9]$", var.ledger_database.database))
    )
    error_message = "ledger_database names a project id, an instance id and a database id, each a plain identifier. It is null-free on purpose: a deployed qip-ledgerd refuses a local store, so a ledger machine with no database is a machine that can only refuse to start (ADR 0113). The root fills it from modules/data, which publishes the instance and database only while enable_spanner is true."
  }
}

variable "admitted_peers" {
  description = <<-EOT
    The DNS SANs a client certificate must carry one of for the read API to
    serve it (QIP_LEDGER_ADMITTED_PEERS, ADR 0112). Without it the listener
    serves any leaf the CA pool issued, and the read API answers balances,
    postings, tax lots and the trial balance as well as obligations, so every
    workload that holds a pool certificate could read the whole ledger. The
    root passes the readers it declares (qip-api, decision 33.315).
  EOT
  type        = list(string)

  validation {
    condition     = length(var.admitted_peers) > 0 && alltrue([for peer in var.admitted_peers : can(regex("^[a-z0-9][a-z0-9.-]*[a-z0-9]$", peer))])
    error_message = "admitted_peers names at least one reader, each a DNS name of lower-case letters, digits, dots and hyphens; it is written into the ledger's environment file by a shell heredoc, so anything else is an injection, and an empty list serves every pool certificate."
  }
}

# The fabric the ledger books from (R12-LEDGER-5011/5013/5018). Until
# 2026-12-18 this module wrote none of QIP_LEDGER_FABRIC_URL, _STREAM or
# _PARTITIONS, all three required by LedgerConfig::parse, so a deployed
# ledger exited at start naming the first one missing. Each is substituted
# into a root-run script and so is held to a closed shape.
variable "fabric_url" {
  description = "The broker the ledger reads P1 outcomes from, as `https://host:port` over mutual TLS and nothing after the port (QIP_LEDGER_FABRIC_URL). The binary refuses a path and refuses http on a deployed link."
  type        = string
  nullable    = false

  validation {
    condition     = can(regex("^https://[a-z0-9.-]+:[0-9]{2,5}$", var.fabric_url))
    error_message = "fabric_url is https://<host or address>:<port> with no path: qip-ledgerd refuses a path (the transport appends each route's own) and refuses plaintext on a deployed link (ADR 0112)."
  }
}

variable "fabric_stream" {
  description = "The P1 outcomes stream the ledger books from (QIP_LEDGER_FABRIC_STREAM), by the name in infrastructure/event-fabric/streams.local.json."
  type        = string
  nullable    = false

  validation {
    condition     = can(regex("^[a-z][a-z0-9.-]{0,62}$", var.fabric_stream))
    error_message = "fabric_stream is a stream name of lower-case letters, digits, dots and hyphens."
  }
}

variable "fabric_partitions" {
  description = "How many partitions that stream is declared with (QIP_LEDGER_FABRIC_PARTITIONS). Must equal the broker's own count: a ledger reading fewer partitions than the broker writes silently never books the rest."
  type        = number
  nullable    = false

  validation {
    condition     = var.fabric_partitions == floor(var.fabric_partitions) && var.fabric_partitions >= 1 && var.fabric_partitions <= 1024
    error_message = "fabric_partitions is a whole number from 1 to 1024, the range qip-ledgerd accepts."
  }
}

variable "fabric_token_secret_id" {
  description = "The ledger's own broker-token secret, `qip-fabric-token-<name>`, created by modules/secrets. This module grants secretAccessor on it to the ledger's account and on nothing else, and the startup script fetches it to a 0400 file named to the binary as QIP_LEDGER_FABRIC_TOKEN_FILE. Its first version is a release act, never Terraform's."
  type        = string
  nullable    = false

  validation {
    condition     = can(regex("^qip-fabric-token-[a-z0-9-]{1,200}$", var.fabric_token_secret_id))
    error_message = "fabric_token_secret_id names a qip-fabric-token-<name> secret; it is substituted into a root-run startup script, so nothing else is admitted."
  }
}

# The route to Spanner (R12-LEDGER-10041/10163/10179). qip_storage's Spanner
# client speaks plaintext and reaches the database only through
# QIP_GCP_ENDPOINT, a loopback TLS-terminating proxy. The ledger machine runs
# its own, from a bootstrap of its own (decision 33.130's shape): one
# listener, one upstream, spanner.googleapis.com.
variable "egress_bootstrap" {
  description = "The Envoy bootstrap the ledger's own proxy unit runs, as text: pass file(\"../egress/envoy-ledgerd.yaml\"), the one-host bootstrap, never the shared envoy.yaml (which would give the ledger machine every sidecar's allowlist)."
  type        = string
  nullable    = false

  validation {
    condition     = length(var.egress_bootstrap) > 500 && strcontains(var.egress_bootstrap, "static_resources:")
    error_message = "egress_bootstrap is not an Envoy configuration. Pass file(\"../egress/envoy-ledgerd.yaml\") — the content, not a path."
  }

  validation {
    condition     = !strcontains(var.egress_bootstrap, "QIP_EGRESS_BOOTSTRAP_EOF")
    error_message = "The egress bootstrap contains QIP_EGRESS_BOOTSTRAP_EOF, the heredoc delimiter startup.sh.tftpl writes it inside; a line matching it would end the heredoc and run the rest as root."
  }

  validation {
    condition = (
      length(regexall("socket_address: \\{ address: [a-z0-9.-]+, port_value: 443 \\}", var.egress_bootstrap)) == 1
      && strcontains(var.egress_bootstrap, "socket_address: { address: spanner.googleapis.com, port_value: 443 }")
    )
    error_message = "The ledger's egress bootstrap must dial exactly one upstream, spanner.googleapis.com:443. Any other host is a route the ledger machine was never granted."
  }
}

variable "egress_port" {
  description = "The loopback port the bootstrap's `spanner` listener binds, and QIP_GCP_ENDPOINT's port. Fixed at 9101 by the committed bootstrap; a mismatch is refused in the harness."
  type        = number
  default     = 9101
  nullable    = false

  validation {
    condition     = var.egress_port == 9101
    error_message = "egress_port is 9101, the port infrastructure/egress/envoy-ledgerd.yaml binds."
  }
}
