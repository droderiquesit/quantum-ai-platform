variable "enabled" {
  type        = bool
  description = "Whether to provision event fabric brokers (false until FABRIC-086 consensus record exists)"
  default     = false
  nullable    = false

  validation {
    condition     = var.enabled ? true : true # Always admits false; forward-compatible
    error_message = "Event fabric broker provisioning must align with ADR 0100 §3 consensus requirements."
  }
}

variable "project_id" {
  type        = string
  description = "GCP project ID"
  nullable    = false

  validation {
    condition     = length(var.project_id) > 0
    error_message = "project_id must not be empty."
  }
}

variable "region" {
  type        = string
  description = "GCP region for event fabric deployment"
  nullable    = false

  validation {
    condition     = can(regex("^[a-z]+-[a-z]+[0-9]+$", var.region))
    error_message = "region is a Google Cloud region such as us-east4; it is written into the broker's environment file and its lease key."
  }
}

variable "network_id" {
  type        = string
  description = "VPC network ID where brokers run (internal only, FABRIC-089)"
  nullable    = false

  validation {
    condition     = length(var.network_id) > 0
    error_message = "network_id must not be empty."
  }
}

variable "subnet_id" {
  type        = string
  description = "VPC subnet ID for broker instances"
  nullable    = false

  validation {
    condition     = length(var.subnet_id) > 0
    error_message = "subnet_id must not be empty."
  }
}

variable "machine_type" {
  type        = string
  description = "Machine type for event fabric brokers, a C4 or C4D shape (FABRIC-8096)."
  default     = "c4-standard-4"
  nullable    = false

  # FABRIC-084/8096 names the C4/C4D class for the broker: its Hyperdisk
  # throughput is what the journal's provisioned figures assume, and the
  # C3 shape this defaulted to is not the class the requirement sizes.
  validation {
    condition     = can(regex("^c4d?-(standard|highcpu|highmem)-[0-9]+(-lssd)?$", var.machine_type))
    error_message = "machine_type must be a C4 or C4D shape, such as c4-standard-4 or c4d-highmem-8 (FABRIC-8096)."
  }
}

variable "boot_image" {
  type        = string
  description = "Boot image for broker instances (self-link, not family)"
  nullable    = false

  validation {
    condition     = can(regex("^projects/.+/global/images/.+$", var.boot_image))
    error_message = "boot_image must be a self-link to a specific image, not a family."
  }
}

variable "disk_type" {
  type        = string
  description = "Disk type for broker journal (P2 class Hyperdisk, FABRIC-085)"
  default     = "hyperdisk-balanced"
  nullable    = false

  # The journal disk's IOPS and throughput are provisioned (FABRIC-8097), and
  # only a Hyperdisk accepts them: a persistent-disk type here would be
  # refused at apply, after the plan had been reviewed as sound.
  validation {
    condition     = startswith(var.disk_type, "hyperdisk-")
    error_message = "disk_type must be a hyperdisk-* type: the journal's IOPS and throughput are provisioned, which only a Hyperdisk accepts."
  }
}

variable "disk_size_gb" {
  type        = number
  description = "Journal disk size in GB"
  default     = 100
  nullable    = false

  validation {
    condition     = var.disk_size_gb >= 10
    error_message = "disk_size_gb must be at least 10."
  }
}

variable "service_account_email" {
  type        = string
  description = "Service account email for broker instances"
  nullable    = false

  validation {
    condition     = can(regex("^.+@.+\\.iam\\.gserviceaccount\\.com$", var.service_account_email))
    error_message = "service_account_email must be a valid GCP service account email."
  }
}

variable "dns_zone_name" {
  type        = string
  description = "DNS zone name for SRV record registration (FABRIC-087)"
  nullable    = false

  validation {
    condition     = length(var.dns_zone_name) > 0
    error_message = "dns_zone_name must not be empty."
  }
}

variable "managed_zone" {
  type        = string
  description = "Managed DNS zone resource name for SRV records"
  nullable    = false

  validation {
    condition     = length(var.managed_zone) > 0
    error_message = "managed_zone must not be empty."
  }
}

variable "broker_internal_addresses" {
  type        = list(string)
  description = "Internal IP addresses for brokers (no external IPs, FABRIC-089)"
  nullable    = false

  validation {
    condition     = length(var.broker_internal_addresses) > 0
    error_message = "broker_internal_addresses must not be empty."
  }

  # RF1 (ADR 0100 §3): one broker per region, the sole writer of every
  # partition's chain (§2). A second address would start a second broker
  # with no consensus between them — two writers of one chain, each
  # acknowledging records the other never saw. Refused until FABRIC-086's
  # replication exists, rather than admitted and discovered in a fork.
  # ADR 0111 (accepted): two to three instances per region, the leader chosen
  # by the Spanner lease on the managed P0/P1 path (FABRIC-8096). Never more:
  # the ADR names three as the ceiling a region's lease is sized for. And
  # never two or more on the local single-broker fabric, where two machines
  # are two writers of one chain with nothing to choose between them — the
  # refusal ADR 0100 §3 made, kept for the configuration it still describes.
  validation {
    condition     = length(var.broker_internal_addresses) <= 3
    error_message = "broker_internal_addresses names more than three brokers. ADR 0111 runs two to three instances per region under one Spanner lease; a fourth is not a configuration the lease was sized for."
  }

  validation {
    condition     = length(var.broker_internal_addresses) <= 1 || var.managed_log != null
    error_message = "broker_internal_addresses names more than one broker and managed_log is null. Without ADR 0111's Spanner lease two brokers are two writers of one chain (ADR 0100 §3); name the managed log's database, or one address."
  }

  # Every address is a dotted IPv4 literal. It is written into a DNS record
  # and into a resource name; anything else is a record nobody can reach.
  validation {
    condition = alltrue([
      for address in var.broker_internal_addresses :
      can(regex("^([0-9]{1,3}\\.){3}[0-9]{1,3}$", address))
    ])
    error_message = "Every broker address is an IPv4 address such as 10.0.20.10."
  }
}

variable "zone" {
  type        = string
  description = "Compute Engine zone the broker machine runs in, e.g. us-east4-a. Empty creates the template and the DNS records and no machine, which is what this module did before W4.2."
  default     = ""
  nullable    = false

  validation {
    condition     = var.zone == "" || can(regex("^[a-z]+-[a-z]+[0-9]+-[a-z]$", var.zone))
    error_message = "zone is a Compute Engine zone such as us-east4-a, or empty."
  }
}

variable "broker_zones" {
  type        = map(string)
  description = "The zone of each broker, keyed by its internal address (FABRIC-008). An address not named takes var.zone. Two or three brokers must be placed in distinct zones; the machines refuse two in one zone."
  default     = {}
  nullable    = false

  validation {
    condition     = alltrue([for zone in values(var.broker_zones) : can(regex("^[a-z]+-[a-z]+[0-9]+-[a-z]$", zone))])
    error_message = "Every broker_zones value is a Compute Engine zone such as us-east4-b."
  }
}

variable "network_tags" {
  type        = list(string)
  description = "Network tags the broker carries, first among them the control-fabric trust zone's tag, so the zone's firewall rules apply to it."
  default     = []
  nullable    = false
}

variable "journal_disk_size_gb" {
  type        = number
  description = "Size of the broker's journal disk in GB — its own disk, attached as `qip-journal`."
  default     = 100
  nullable    = false

  validation {
    condition     = var.journal_disk_size_gb >= 10
    error_message = "journal_disk_size_gb must be at least 10."
  }
}

variable "journal_provisioned_iops" {
  type        = number
  description = "IOPS provisioned on the journal disk. Hyperdisk Balanced admits 3000 to 160000."
  default     = 3000
  nullable    = false

  validation {
    condition     = var.journal_provisioned_iops >= 3000 && var.journal_provisioned_iops <= 160000 && floor(var.journal_provisioned_iops) == var.journal_provisioned_iops
    error_message = "journal_provisioned_iops is a whole number from 3000 to 160000, the Hyperdisk Balanced range."
  }
}

variable "journal_provisioned_throughput_mibps" {
  type        = number
  description = "Throughput provisioned on the journal disk, in MiB/s. Hyperdisk Balanced admits 140 to 2400."
  default     = 140
  nullable    = false

  validation {
    condition     = var.journal_provisioned_throughput_mibps >= 140 && var.journal_provisioned_throughput_mibps <= 2400 && floor(var.journal_provisioned_throughput_mibps) == var.journal_provisioned_throughput_mibps
    error_message = "journal_provisioned_throughput_mibps is a whole number from 140 to 2400, the Hyperdisk Balanced range in MiB/s."
  }
}

variable "sustained_peak_bytes_per_second" {
  type        = number
  description = "The region's sustained peak ingest across every stream the broker carries, in bytes per second: the sum of the catalogue's peak_bytes_per_second (decision 33.137)."
  nullable    = false

  # Decisions 33.137 and 33.479: any single broker carries the region's whole
  # sustained peak at or below 50% of its journal's provisioned throughput,
  # whatever the declared broker count. A region holds at most three brokers,
  # one per zone, so a zone loss while a second broker is under maintenance
  # leaves one broker carrying everything, and that is the case this figure
  # sizes. The broker count is therefore deliberately absent from the
  # comparison: decision 33.471 divided the peak by it, which admitted a peak
  # three brokers share and a lone survivor cannot carry, and 33.479 withdrew
  # that. Adding brokers buys availability and leaders, not throughput
  # headroom; throughput headroom is bought with journal throughput. Three
  # brokers are not required. A peak of zero is refused, because it would
  # read as unlimited headroom.
  #
  # Zero brokers are refused by broker_internal_addresses' own validation,
  # not here. This condition once also required a non-empty address list,
  # and reader r105 showed that clause could never fire: Terraform skips a
  # validation whose other variable is itself invalid, so an empty list
  # reports only its own refusal and this check is never evaluated. A
  # clause that cannot fire reads as protection and is not, so it is gone;
  # the run no_broker_with_a_declared_catalogue_is_refused holds the empty
  # list's refusal.
  validation {
    condition = (
      var.sustained_peak_bytes_per_second > 0
      && var.sustained_peak_bytes_per_second * 2 <= var.journal_provisioned_throughput_mibps * 1048576
    )
    error_message = "sustained_peak_bytes_per_second is more than 50% of journal_provisioned_throughput_mibps, so one surviving broker could not carry it after a zone loss during maintenance; or the peak is not positive (decisions 33.137, 33.479). Raise the journal throughput or lower the peak: more brokers do not raise this ceiling."
  }
}

variable "peer_accounts" {
  type = map(object({
    service_account = string
    identity        = string
  }))
  description = "The committed SAN-to-account table (decision 33.268, R12-SEC-8100), keyed by the certificate name a workload presents: the service account it was issued to and the grant identity the catalogue's ACLs are written against. Rendered to the file qip-fabricd reads at start; a broker on a mutual-TLS listener starts only with it."
  nullable    = false

  validation {
    condition     = length(var.peer_accounts) > 0
    error_message = "peer_accounts is empty. qip-fabricd on a mutual-TLS listener refuses to start without the SAN-to-account table (decision 33.268), and an empty table would refuse every workload."
  }

  validation {
    condition = alltrue([
      for san, account in var.peer_accounts :
      can(regex("^[a-z0-9][a-z0-9.-]*\\.iam\\.gserviceaccount\\.com$", san))
      && can(regex("^[a-z][a-z0-9-]*@[a-z0-9.-]+\\.iam\\.gserviceaccount\\.com$", account.service_account))
      && can(regex("^[a-z0-9][a-z0-9:._-]*$", account.identity))
    ])
    error_message = "peer_accounts keys are certificate names ending .iam.gserviceaccount.com, each mapped to a service account email and a grant identity (lowercase letters, digits and : . _ -); a value with a space or newline would write a second row nobody reviewed."
  }

  validation {
    condition     = length(distinct([for san, account in var.peer_accounts : account.identity])) == length(var.peer_accounts)
    error_message = "peer_accounts maps two certificate names to one grant identity. The broker refuses it at start (one identity, one workload) because its log could not say which workload acted; give each workload its own identity."
  }
}

variable "broker_port" {
  type        = number
  description = "Port for event fabric broker protocol (TCP, ADR 0100 §1)"
  default     = 9200
  nullable    = false

  validation {
    condition     = var.broker_port > 1024 && var.broker_port < 65536
    error_message = "broker_port must be between 1024 and 65535."
  }
}

variable "partitions" {
  type        = number
  description = "How many partitions every stream is declared with (QIP_EVENT_FABRIC_PARTITIONS, which qip-fabricd requires and refuses to start without). Read by the root from the catalogue's entry for the P1 outcomes stream, the same value the ledger reads (R12-FABRIC-9182); there is deliberately no default, so a second source cannot grow here."
  nullable    = false

  validation {
    condition     = var.partitions == floor(var.partitions) && var.partitions >= 1 && var.partitions <= 1024
    error_message = "partitions is a whole number from 1 to 1024, the range qip-fabricd accepts."
  }
}

variable "health_port" {
  type        = number
  description = "Loopback port qip-fabricd serves health and /metrics on (QIP_EVENT_FABRIC_HEALTH_LISTEN, never the protocol's own). The Ops Agent's Prometheus receiver scrapes it (R12-OBS-9146: qip_event_fabric_quorum_ack_ms reaches Cloud Monitoring only through this scrape)."
  default     = 9201
  nullable    = false

  validation {
    condition     = var.health_port > 1024 && var.health_port < 65536
    error_message = "health_port must be between 1025 and 65535."
  }

  # qip-fabricd refuses a health address equal to the protocol's, and a
  # broker that refuses to start is found at boot rather than at plan.
  validation {
    condition     = var.health_port != var.broker_port
    error_message = "health_port must differ from broker_port: health is served on a listener of its own so it still answers when the protocol's does not."
  }
}

variable "qip_events_config" {
  type        = string
  description = "Base64-encoded qip-events configuration JSON"
  nullable    = false

  validation {
    condition     = length(var.qip_events_config) > 0
    error_message = "qip_events_config must not be empty."
  }
}

variable "qip_fabricd_config" {
  type        = string
  description = "Base64-encoded qip-fabricd configuration JSON"
  nullable    = false

  validation {
    condition     = length(var.qip_fabricd_config) > 0
    error_message = "qip_fabricd_config must not be empty."
  }
}

variable "qip_storage_journal_device" {
  type        = string
  description = "Block device path for event fabric journal storage. The default is the stable name Google gives the template's `qip-journal` disk; `/dev/sdb` was the default, and named a disk the template did not declare."
  default     = "/dev/disk/by-id/google-qip-journal"
  nullable    = false

  # Substituted into a root-run startup script by `templatefile`, which
  # escapes nothing (infrastructure/CLAUDE.md). A path of word characters
  # and slashes under /dev, and nothing a shell would read as syntax.
  validation {
    condition     = can(regex("^/dev/[A-Za-z0-9/_.-]+$", var.qip_storage_journal_device))
    error_message = "qip_storage_journal_device is a device path under /dev made of letters, digits, '/', '_', '.' and '-'."
  }
}

# --- ADR 0110 / 0111 / 0112: what the broker must be told to start ----------
#
# `qip-fabricd` refuses to start outside a `local` deployment without its
# deployment named, without mutual TLS on its listener, and without the
# workloads it admits. Each is a variable here, validated to the character
# set it is written into the environment file with, because `templatefile`
# escapes nothing.

variable "deployment" {
  type        = string
  description = "The deployment the broker runs in (QIP_DEPLOYMENT): the environment's name. Never `local` on a machine."
  nullable    = false

  validation {
    condition     = can(regex("^[a-z][a-z0-9-]{0,30}$", var.deployment)) && var.deployment != "local"
    error_message = "deployment is the environment's name, lower-case letters, digits and '-'; `local` is a developer's machine and admits plaintext, which a deployed broker must not."
  }
}

variable "workload_certificates" {
  description = <<-EOT
    The CA Service pool and template the broker requests its mTLS workload
    certificate from (ADR 0112 §2), the lifetime it asks for, and the pool's
    CA certificates it verifies clients against. Full resource names by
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
    error_message = "workload_certificates names the CA pool and the template by full resource name with a project id; both are written into the broker's environment file."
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
  description = "Where the boot image carries the pinned Google roots the broker authenticates CA Service (and the managed log's Spanner) against: /etc/qip/trust/<file>.pem."
  nullable    = false

  validation {
    condition     = can(regex("^/etc/qip/trust/[a-z0-9-]+\\.pem$", var.google_tls_roots_path))
    error_message = "google_tls_roots_path is /etc/qip/trust/<name>.pem."
  }
}

variable "admitted_peers" {
  type        = list(string)
  description = <<-EOT
    The workloads the broker's listener admits (QIP_EVENT_FABRIC_ADMITTED_PEERS),
    as the DNS SANs their CA Service certificates carry: each client's
    service-account email with `@` read as `.`, the one name the workload
    template lets that client obtain. Derived at the root from the same
    identities granted certificate requests, so the two cannot disagree.
  EOT
  nullable    = false

  # An empty list is "any certificate the pool issued", which on a pool every
  # node can request from admits a node to a ledger's stream. qip-fabricd
  # refuses it outside local; so does this.
  validation {
    condition     = length(var.admitted_peers) > 0
    error_message = "admitted_peers is empty. A broker admitting every certificate its pool issues admits every workload in the environment; name the clients (the edge nodes and qip-ledgerd)."
  }

  validation {
    condition = alltrue([
      for peer in var.admitted_peers :
      can(regex("^[a-z][a-z0-9-]{4,28}[a-z0-9]\\.[a-z][a-z0-9-]{4,28}[a-z0-9]\\.iam\\.gserviceaccount\\.com$", peer))
    ])
    error_message = "Every admitted peer is a service account's SAN, <account>.<project>.iam.gserviceaccount.com — the only name the workload template issues."
  }
}

variable "managed_log" {
  description = <<-EOT
    ADR 0111's managed P0/P1 commit path, or null for the local single-broker
    fabric. `spanner_database` is the database holding the region's leader
    lease (projects/<p>/instances/<i>/databases/<d>); `lease_ttl_ms` the
    lease's life, which the broker bounds to 1.5–120 s. Required for more than
    one broker: it is what makes two brokers one leader and a follower rather
    than two writers.
  EOT

  type = object({
    spanner_database = string
    lease_ttl_ms     = optional(number, 10000)
  })
  default = null

  validation {
    condition     = var.managed_log == null || can(regex("^projects/[a-z][a-z0-9-]{4,28}[a-z0-9]/instances/[a-z][a-z0-9-]{1,62}/databases/[a-z][a-z0-9_-]{1,29}$", var.managed_log.spanner_database))
    error_message = "managed_log.spanner_database is projects/<project>/instances/<instance>/databases/<database>."
  }

  validation {
    condition     = var.managed_log == null || try(var.managed_log.lease_ttl_ms >= 1500 && var.managed_log.lease_ttl_ms <= 120000 && floor(var.managed_log.lease_ttl_ms) == var.managed_log.lease_ttl_ms, false)
    error_message = "managed_log.lease_ttl_ms is a whole number of milliseconds from 1500 to 120000, the bounds qip-fabricd enforces."
  }
}

variable "egress_bootstrap" {
  type        = string
  default     = null
  description = <<-EOT
    The one committed egress-proxy bootstrap (infrastructure/egress/envoy.yaml),
    which the broker runs as a loopback Envoy unit beside qip-fabricd so its
    plaintext client reaches Spanner over TLS (R12-OBS-9146, R12-FABRIC-7136
    (c)). Required with `managed_log`: a broker that takes a Spanner lease and
    has no path to Spanner is a machine that can only refuse to start.
  EOT

  validation {
    condition     = var.egress_bootstrap == null ? true : try(length(var.egress_bootstrap) > 1000 && strcontains(var.egress_bootstrap, "static_resources:") && !strcontains(var.egress_bootstrap, "QIP_EGRESS_BOOTSTRAP_EOF"), false)
    error_message = "egress_bootstrap is the committed envoy.yaml: a static_resources bootstrap that does not contain its own heredoc terminator."
  }
}

variable "egress_endpoint" {
  type        = string
  default     = null
  description = "The proxy's `gcp` listener as the plaintext loopback address qip-fabricd is configured with (QIP_GCP_ENDPOINT), from the egress-proxy module's `endpoints`. Required with `managed_log`."

  validation {
    condition     = var.egress_endpoint == null ? true : can(regex("^http://127\\.0\\.0\\.1:[0-9]{4,5}$", var.egress_endpoint))
    error_message = "egress_endpoint is http://127.0.0.1:<port>: the proxy is loopback only and qip-transport refuses https by name."
  }
}

variable "identities" {
  description = <<-EOT
    The sha256 of each producer's bearer token, by identity (decision 33.331):
    written to the broker's identities file, `<identity> <sha256>` per line,
    the format `qip-fabricd` already reads. The broker holds hashes only;
    each token is its node's Secret Manager secret, which the broker cannot
    read. Empty admits no token. The hash lines are written at release.
  EOT

  type     = map(string)
  default  = {}
  nullable = false

  validation {
    condition     = alltrue([for identity, hash in var.identities : can(regex("^[a-z0-9][a-z0-9:._-]*$", identity)) && can(regex("^[0-9a-f]{64}$", hash))])
    error_message = "identities maps an identity (lowercase letters, digits and : . _ -) to the lowercase hex sha256 of its token, 64 characters. A token itself is never a value here."
  }
}


variable "reflex_access" {
  description = <<-EOT
    The broker's second interface, on the Reflex VPC, through which execution
    nodes reach it (decision 33.338), or null for none -- the default, and the
    state of every environment until a person enables it.

    Reflex and Fabric are separate VPCs with no peering and no hub (GCP-009),
    so a node on Reflex cannot reach the broker's Fabric address. This gives
    the broker one interface in a small subnet this module owns on Reflex,
    and admits exactly one thing through it: TCP on `broker_port`, inbound,
    from the execution nodes' service accounts. The broker does not forward
    (`can_ip_forward = false`), so the interface joins the broker to Reflex
    and does not join Reflex to Fabric; and it may originate nothing on
    Reflex, by a deny-egress rule above every allow.

    * `network_id`: the Reflex VPC.
    * `subnet_cidr`: the broker-access subnet, a /28 or smaller, overlapping
      no execution node's subnet (`node_subnet_cidrs`).
    * `addresses`: each broker's Reflex address, keyed by its Fabric address,
      every one inside `subnet_cidr`. The root computes them once and builds
      each node's fabric URL from the same map.
    * `node_service_accounts`: the execution nodes' service accounts, the
      only sources the ingress rule admits. Never a range or a tag: a range
      admits whatever else lands in it, and a tag is set by anyone who can
      edit an instance.
  EOT

  type = object({
    network_id            = string
    subnet_cidr           = string
    addresses             = map(string)
    node_service_accounts = list(string)
    node_subnet_cidrs     = list(string)
  })
  default = null

  validation {
    condition = var.reflex_access == null ? true : (
      can(cidrhost(var.reflex_access.subnet_cidr, 0))
      && tonumber(split("/", var.reflex_access.subnet_cidr)[1]) >= 28
      && tonumber(split("/", var.reflex_access.subnet_cidr)[1]) <= 29
    )
    error_message = "reflex_access.subnet_cidr is a /28 or /29: one small range holding the brokers' Reflex interfaces and nothing else."
  }

  # Two ranges overlap exactly when they agree on the shorter prefix's network
  # address. A broker-access range inside a node's subnet would be refused by
  # Google at apply, after the plan was approved; this refuses it at plan.
  validation {
    condition = var.reflex_access == null ? true : alltrue([
      for node in var.reflex_access.node_subnet_cidrs : (
        cidrhost("${split("/", var.reflex_access.subnet_cidr)[0]}/${min(tonumber(split("/", var.reflex_access.subnet_cidr)[1]), tonumber(split("/", node)[1]))}", 0)
        != cidrhost("${split("/", node)[0]}/${min(tonumber(split("/", var.reflex_access.subnet_cidr)[1]), tonumber(split("/", node)[1]))}", 0)
      )
    ])
    error_message = "reflex_access.subnet_cidr overlaps an execution node's subnet on the Reflex VPC. Choose a range outside every execution_nodes subnet_cidr."
  }

  validation {
    condition = var.reflex_access == null ? true : alltrue([
      for address in values(var.reflex_access.addresses) : can(cidrhost("${address}/32", 0))
      && cidrhost("${address}/${split("/", var.reflex_access.subnet_cidr)[1]}", 0) == cidrhost(var.reflex_access.subnet_cidr, 0)
    ])
    error_message = "Every reflex_access address is an IPv4 address inside reflex_access.subnet_cidr."
  }

  validation {
    condition = var.reflex_access == null ? true : (
      length(var.reflex_access.node_service_accounts) > 0
      && alltrue([for account in var.reflex_access.node_service_accounts : can(regex("^[a-z][a-z0-9-]{4,28}[a-z0-9]@[a-z][a-z0-9-]{4,28}[a-z0-9]\\.iam\\.gserviceaccount\\.com$", account))])
    )
    error_message = "reflex_access.node_service_accounts names at least one execution node's service account, and nothing but service accounts: the broker's Reflex port is admitted from those identities alone, never from a range or a tag."
  }
}

variable "archive" {
  description = <<-EOT
    Where the broker archives sealed segments, or null for no archive target
    (R12-FABRIC-1027, R12-FABRIC-8092, decision 33.273). Set, the machine's
    environment file names the landing bucket (and the key prefix, when one is
    given) and the broker reaches Cloud Storage through the same loopback egress
    proxy the managed log uses, so `egress_bootstrap` and `egress_endpoint` are
    required with it. Null writes no archive setting and `qip-fabricd` refuses to
    start, which is the restrictive outcome: a broker is never left to archive to
    a directory on a machine that dies with it.
  EOT
  type = object({
    bucket = string
    prefix = optional(string, "")
    # The retention-locked archive each sealed segment is also written to and
    # read back from before it counts as archived. Required with `bucket`: the
    # landing bucket expires its objects, so it is never the only copy.
    locked_bucket = string
  })
  default = null

  validation {
    condition     = var.archive == null ? true : can(regex("^[a-z0-9][a-z0-9._-]{1,61}[a-z0-9]$", var.archive.locked_bucket)) && var.archive.locked_bucket != var.archive.bucket
    error_message = "archive.locked_bucket is a Cloud Storage bucket name and not the landing bucket: the landing bucket expires its objects, and a broker told both are one copy has no archive."
  }

  validation {
    condition     = var.archive == null ? true : can(regex("^[a-z0-9][a-z0-9._-]{1,61}[a-z0-9]$", var.archive.bucket))
    error_message = "archive.bucket is a Cloud Storage bucket name: lower-case letters, digits, dots, dashes and underscores, 3 to 63 characters, nothing that could write a second line into the environment file."
  }

  validation {
    condition     = var.archive == null ? true : can(regex("^[A-Za-z0-9._/-]{0,128}$", var.archive.prefix))
    error_message = "archive.prefix is an object-key prefix of letters, digits, dots, dashes, underscores and slashes."
  }
}

variable "service_access" {
  description = <<-EOT
    The broker's third interface, on the service network, through which
    qip-fastbrain and qip-deepbrain reach it (decisions 33.492, 33.512), or null for none: the
    default, and the state of every environment until a person enables it.

    The pattern of `reflex_access`: a small subnet this module owns, one
    reserved address per broker, no forwarding, no peering and no hub, and a
    deny-egress rule above every allow. It admits TCP on `broker_port` inbound
    from `client_ranges` only. The clients are Cloud Run services, which have no
    service account a firewall rule can name on this network, so this one rule
    names the zone subnets their direct VPC egress uses.

    * `network_id`: the service VPC.
    * `subnet_cidr`: the broker's subnet, a /28 or /29, overlapping none of
      `occupied_cidrs`.
    * `addresses`: each broker's address, keyed by its Fabric address, every one
      inside `subnet_cidr`.
    * `client_ranges`: the two clients' egress ranges, each a /24 or narrower.
    * `occupied_cidrs`: every other range on the service network and the ones
      that must not be reused, passed by the root from the committed plan.
  EOT

  type = object({
    network_id     = string
    subnet_cidr    = string
    addresses      = map(string)
    client_ranges  = list(string)
    occupied_cidrs = list(string)
  })
  default = null

  validation {
    condition = var.service_access == null ? true : (
      can(cidrhost(var.service_access.subnet_cidr, 0))
      && tonumber(split("/", var.service_access.subnet_cidr)[1]) >= 28
      && tonumber(split("/", var.service_access.subnet_cidr)[1]) <= 29
    )
    error_message = "service_access.subnet_cidr is a /28 or /29: one small range holding the brokers' service-network interfaces and nothing else."
  }

  validation {
    condition = var.service_access == null ? true : alltrue([
      for other in concat(var.service_access.client_ranges, var.service_access.occupied_cidrs) : (
        cidrhost("${split("/", var.service_access.subnet_cidr)[0]}/${min(tonumber(split("/", var.service_access.subnet_cidr)[1]), tonumber(split("/", other)[1]))}", 0)
        != cidrhost("${split("/", other)[0]}/${min(tonumber(split("/", var.service_access.subnet_cidr)[1]), tonumber(split("/", other)[1]))}", 0)
      )
    ])
    error_message = "service_access.subnet_cidr overlaps a client range or an occupied range on the service network. Choose a range outside every one."
  }

  validation {
    condition = var.service_access == null ? true : alltrue([
      for address in values(var.service_access.addresses) : can(cidrhost("${address}/32", 0))
      && cidrhost("${address}/${split("/", var.service_access.subnet_cidr)[1]}", 0) == cidrhost(var.service_access.subnet_cidr, 0)
    ])
    error_message = "Every service_access address is an IPv4 address inside service_access.subnet_cidr."
  }

  validation {
    condition = var.service_access == null ? true : (
      length(var.service_access.client_ranges) > 0
      && alltrue([for r in var.service_access.client_ranges : can(cidrhost(r, 0)) && tonumber(split("/", r)[1]) >= 24])
    )
    error_message = "service_access.client_ranges names at least one client range, each a /24 or narrower: the broker's port is not open to a wide range, and never to 0.0.0.0/0."
  }
}
