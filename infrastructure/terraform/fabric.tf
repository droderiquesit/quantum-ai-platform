# The event fabric's two stateful processes (ADR 0100): the broker,
# `qip-fabricd`, and the ledger writer, `qip-ledgerd`. Provisionable from
# committed configuration and off in every environment (W4.2).
#
# Each is behind its own object variable, null by default, the way
# `image_bake_subnet_cidr` gates the bake: an environment opts in by naming
# what the machine needs, and a null is "this environment runs none". Both
# are null everywhere today for the same reason the execution node is: no
# boot image carrying either binary has been baked (`image.yml` bakes the
# execution node's), and both module validations refuse anything but a
# self-link to one image.
#
# Neither touches the paper-trading boundary. The broker carries records;
# the ledger parks any fill whose `simulated` flag is not true (ADR 0106),
# a refusal in the binary with no setting here to relax it.

# --- the broker --------------------------------------------------------------

# Where the broker may sit, refused by name rather than by a lookup trace:
# the control-fabric zone's subnet and tag are what bound it, so the zone
# has to be declared.
resource "terraform_data" "event_fabric_broker_is_placed" {
  count = var.event_fabric_broker == null ? 0 : 1
  input = "event-fabric-broker"

  lifecycle {
    precondition {
      condition     = contains(keys(var.trust_zones), "control-fabric")
      error_message = "event_fabric_broker is set and trust_zones declares no `control-fabric` zone. The broker lives in that zone's subnet on the Fabric network (GCP-009) and carries its tag, which is what every firewall rule for the fabric targets; declare the zone, with a /24 of its own, in the same change."
    }

    # ADR 0112: the broker's listener is mutual TLS on a CA Service workload
    # certificate and qip-fabricd refuses plaintext outside `local`; it also
    # refuses to start admitting nobody by name. So a broker is refused at
    # plan where the environment has no CA, no pinned Google roots, or no
    # client the listener could name.
    precondition {
      condition     = var.certificate_authority != null && var.google_tls_roots_file != null
      error_message = "event_fabric_broker is set and the environment has no certificate_authority or no google_tls_roots_file. The broker's listener is mutual TLS on a CA Service certificate (ADR 0112) and there is no plaintext mode outside a developer's machine."
    }

    precondition {
      # Read from configuration, not from `local.fabric_admitted_peers`: the
      # peers come out of the clients' modules, and a precondition that
      # waited on them would never be evaluated when a client is itself
      # refused — hiding this refusal behind that one.
      condition     = var.ledgerd != null || (var.execution_nodes_enabled && length(var.execution_nodes) > 0)
      error_message = "event_fabric_broker is set and no client is declared beside it — no qip-ledgerd and no execution node — so its listener would admit nobody by name, which qip-fabricd refuses."
    }

    precondition {
      condition     = length(var.event_fabric_broker.additional_zones) == length(var.event_fabric_broker.additional_addresses)
      error_message = "event_fabric_broker names a different number of additional_zones than additional_addresses. Each additional broker is placed in the zone at its position, distinct from `zone` and from each other (FABRIC-008)."
    }
  }
}

# The workloads the broker admits: every CA Service requester but the broker
# itself, by the one SAN the workload template lets each obtain. The same map
# the requester grants are made from (security.tf), so a client that can get
# a certificate is exactly a client the broker names (FABRIC, item 8 of the
# round-2 review: QIP_EVENT_FABRIC_ADMITTED_PEERS).
locals {
  # The broker's clients, by allowlist (fail closed): the ledger and the
  # execution nodes. A requester added later — qip-api, which requests a
  # certificate only to read the ledger (decision 33.315) — is admitted to
  # the fabric by nobody until it is named here.
  fabric_admitted_peers = sort([for key, san in local.cas_san_of : san if key == "ledgerd" || startswith(key, "edge-node-")])

  # The ledger read API's readers, by allowlist: qip-api alone (decision
  # 33.315). Without it the listener serves any pool certificate.
  ledger_admitted_peers = sort([for key, san in local.cas_san_of : san if key == "api"])
}

# The broker's own identity: logs and metrics, nothing else. It reads no
# Google API and holds no secret; its journal is its own disk.
resource "google_service_account" "fabricd" {
  count = var.event_fabric_broker == null ? 0 : 1

  project      = var.project_id
  account_id   = "qip-${var.environment}-fabricd"
  display_name = "qip ${var.environment} event-fabric broker"
  description  = "qip-fabricd's machine identity: writes its own logs and metrics and nothing else (ADR 0100 §2)."

  depends_on = [module.services]
}

resource "google_project_iam_member" "fabricd_telemetry" {
  for_each = var.event_fabric_broker == null ? toset([]) : toset(["roles/logging.logWriter", "roles/monitoring.metricWriter"])

  project = var.project_id
  role    = each.value
  member  = "serviceAccount:${google_service_account.fabricd[0].email}"
}

# The private zone the SRV record lives in (FABRIC-087), visible on the
# Fabric network alone. `modules/dns-zone` is the public `algorik.ai` zone
# and must never carry an internal address.
resource "google_dns_managed_zone" "fabric" {
  count = var.event_fabric_broker == null ? 0 : 1

  project     = var.project_id
  name        = "qip-${var.environment}-fabric"
  dns_name    = "${var.event_fabric_broker.dns_domain}."
  description = "Event-fabric broker discovery (FABRIC-087), private to the Fabric network."
  visibility  = "private"

  private_visibility_config {
    networks {
      network_url = module.network.fabric_network_id
    }
  }

  labels = local.labels

  depends_on = [module.services]
}

module "event_fabric_broker" {
  source = "./modules/event-fabric-broker"
  count  = var.event_fabric_broker == null ? 0 : 1

  depends_on = [module.services, terraform_data.event_fabric_broker_is_placed]

  enabled    = true
  project_id = var.project_id
  region     = var.region
  zone       = var.event_fabric_broker.zone

  network_id   = module.network.fabric_network_id
  subnet_id    = module.trust_zones.zone_subnets["control-fabric"]
  network_tags = compact([lookup(module.trust_zones.zone_network_tags, "control-fabric", "")])

  machine_type         = var.event_fabric_broker.machine_type
  boot_image           = var.event_fabric_broker.boot_image
  journal_disk_size_gb = var.event_fabric_broker.journal_disk_size_gb

  journal_provisioned_iops             = var.event_fabric_broker.journal_provisioned_iops
  journal_provisioned_throughput_mibps = var.event_fabric_broker.journal_provisioned_throughput_mibps

  service_account_email = google_service_account.fabricd[0].email

  dns_zone_name             = var.event_fabric_broker.dns_domain
  managed_zone              = google_dns_managed_zone.fabric[0].name
  broker_internal_addresses = concat([var.event_fabric_broker.internal_address], var.event_fabric_broker.additional_addresses)
  # FABRIC-008: the first broker in `zone`, each additional one in the zone
  # listed at its position. A length mismatch is refused by the placement
  # check above; the empty map then leaves every broker on `zone`, which the
  # module refuses for more than one.
  broker_zones = length(var.event_fabric_broker.additional_zones) == length(var.event_fabric_broker.additional_addresses) ? zipmap(
    concat([var.event_fabric_broker.internal_address], var.event_fabric_broker.additional_addresses),
    concat([var.event_fabric_broker.zone], var.event_fabric_broker.additional_zones),
  ) : {}

  # The committed stream catalogue (ADR 0100 §5, §7) — the single source of
  # seal age and peak byte rate — rather than a second copy in the tfvars.
  qip_events_config  = file("${path.module}/../event-fabric/streams.local.json")
  qip_fabricd_config = jsonencode({ environment = var.environment, region = var.region })

  # ADR 0110/0111/0112: what qip-fabricd refuses to start without outside
  # `local`. The broker's preconditions above make every one non-null.
  deployment            = var.environment
  google_tls_roots_path = local.google_roots_image_path
  admitted_peers        = local.fabric_admitted_peers
  managed_log           = var.event_fabric_broker.managed_log
  # One port, named once: the broker listens on it and every node's fabric
  # URL is built from it (decision 33.331), so the two cannot drift.
  broker_port = local.fabric_broker_port
  # The sha256 of each producer's token, by identity (decision 33.331). The
  # hash lines are written at release; absent, the broker admits no token.
  identities = try(var.event_fabric_broker.identities, {})
  # Decision 33.338: the broker's second interface, on Reflex, admitting the
  # broker port from the execution nodes' accounts alone. Null by default.
  reflex_access = local.fabric_reflex == null ? null : {
    network_id            = module.network.reflex_network_id
    subnet_cidr           = local.fabric_reflex.subnet_cidr
    addresses             = local.fabric_reflex_addresses
    node_service_accounts = [for node in values(module.execution_node) : node.service_account_email]
    node_subnet_cidrs     = [for node in values(var.execution_nodes) : node.subnet_cidr]
  }
  workload_certificates = {
    ca_pool              = local.cas_runtime.ca_pool
    certificate_template = local.cas_runtime.template
    lifetime_secs        = local.cas_runtime.lifetime_secs
    trust_roots_pem      = local.cas_runtime.trust_roots
  }
}

# --- the ledger --------------------------------------------------------------

resource "terraform_data" "ledgerd_is_placed" {
  count = var.ledgerd == null ? 0 : 1
  input = "ledgerd"

  lifecycle {
    precondition {
      condition     = contains(keys(var.trust_zones), "ledger")
      error_message = "ledgerd is set and trust_zones declares no `ledger` zone. The ledger writer lives in that zone's subnet and carries its tag; declare the zone, with a /24 of its own, in the same change."
    }

    precondition {
      condition     = var.enable_spanner
      error_message = "ledgerd is set and enable_spanner is false. A deployed qip-ledgerd commits to Spanner and refuses a local store (ADR 0113 §1), so a ledger with no database is a machine that can only refuse to start. Set enable_spanner = true in the same change."
    }

    precondition {
      condition     = var.certificate_authority != null && var.google_tls_roots_file != null
      error_message = "event_fabric_broker is set and the environment has no certificate_authority or no google_tls_roots_file. The broker's listener is mutual TLS on a CA Service certificate (ADR 0112) and there is no plaintext mode outside a developer's machine."
    }

    precondition {
      # Read from configuration, not from `local.fabric_admitted_peers`: the
      # peers come out of the clients' modules, and a precondition that
      # waited on them would never be evaluated when a client is itself
      # refused — hiding this refusal behind that one.
      condition     = var.ledgerd != null || (var.execution_nodes_enabled && length(var.execution_nodes) > 0)
      error_message = "event_fabric_broker is set and no client is declared beside it — no qip-ledgerd and no execution node — so its listener would admit nobody by name, which qip-fabricd refuses."
    }

    precondition {
      condition     = length(var.event_fabric_broker.additional_zones) == length(var.event_fabric_broker.additional_addresses)
      error_message = "event_fabric_broker names a different number of additional_zones than additional_addresses. Each additional broker is placed in the zone at its position, distinct from `zone` and from each other (FABRIC-008)."
    }
  }
}

# The workloads the broker admits: every CA Service requester but the broker
# itself, by the one SAN the workload template lets each obtain. The same map
# the requester grants are made from (security.tf), so a client that can get
# a certificate is exactly a client the broker names (FABRIC, item 8 of the
# round-2 review: QIP_EVENT_FABRIC_ADMITTED_PEERS).
locals {
  # The broker's clients, by allowlist (fail closed): the ledger and the
  # execution nodes. A requester added later — qip-api, which requests a
  # certificate only to read the ledger (decision 33.315) — is admitted to
  # the fabric by nobody until it is named here.
  fabric_admitted_peers = sort([for key, san in local.cas_san_of : san if key == "ledgerd" || startswith(key, "edge-node-")])

  # The ledger read API's readers, by allowlist: qip-api alone (decision
  # 33.315). Without it the listener serves any pool certificate.
  ledger_admitted_peers = sort([for key, san in local.cas_san_of : san if key == "api"])
}

# The broker's own identity: logs and metrics, nothing else. It reads no
# Google API and holds no secret; its journal is its own disk.
resource "google_service_account" "fabricd" {
  count = var.event_fabric_broker == null ? 0 : 1

  project      = var.project_id
  account_id   = "qip-${var.environment}-fabricd"
  display_name = "qip ${var.environment} event-fabric broker"
  description  = "qip-fabricd's machine identity: writes its own logs and metrics and nothing else (ADR 0100 §2)."

  depends_on = [module.services]
}

resource "google_project_iam_member" "fabricd_telemetry" {
  for_each = var.event_fabric_broker == null ? toset([]) : toset(["roles/logging.logWriter", "roles/monitoring.metricWriter"])

  project = var.project_id
  role    = each.value
  member  = "serviceAccount:${google_service_account.fabricd[0].email}"
}

# The private zone the SRV record lives in (FABRIC-087), visible on the
# Fabric network alone. `modules/dns-zone` is the public `algorik.ai` zone
# and must never carry an internal address.
resource "google_dns_managed_zone" "fabric" {
  count = var.event_fabric_broker == null ? 0 : 1

  project     = var.project_id
  name        = "qip-${var.environment}-fabric"
  dns_name    = "${var.event_fabric_broker.dns_domain}."
  description = "Event-fabric broker discovery (FABRIC-087), private to the Fabric network."
  visibility  = "private"

  private_visibility_config {
    networks {
      network_url = module.network.fabric_network_id
    }
  }

  labels = local.labels

  depends_on = [module.services]
}

module "event_fabric_broker" {
  source = "./modules/event-fabric-broker"
  count  = var.event_fabric_broker == null ? 0 : 1

  depends_on = [module.services, terraform_data.event_fabric_broker_is_placed]

  enabled    = true
  project_id = var.project_id
  region     = var.region
  zone       = var.event_fabric_broker.zone

  network_id   = module.network.fabric_network_id
  subnet_id    = module.trust_zones.zone_subnets["control-fabric"]
  network_tags = compact([lookup(module.trust_zones.zone_network_tags, "control-fabric", "")])

  machine_type         = var.event_fabric_broker.machine_type
  boot_image           = var.event_fabric_broker.boot_image
  journal_disk_size_gb = var.event_fabric_broker.journal_disk_size_gb

  journal_provisioned_iops             = var.event_fabric_broker.journal_provisioned_iops
  journal_provisioned_throughput_mibps = var.event_fabric_broker.journal_provisioned_throughput_mibps

  service_account_email = google_service_account.fabricd[0].email

  dns_zone_name             = var.event_fabric_broker.dns_domain
  managed_zone              = google_dns_managed_zone.fabric[0].name
  broker_internal_addresses = concat([var.event_fabric_broker.internal_address], var.event_fabric_broker.additional_addresses)
  # FABRIC-008: the first broker in `zone`, each additional one in the zone
  # listed at its position. A length mismatch is refused by the placement
  # check above; the empty map then leaves every broker on `zone`, which the
  # module refuses for more than one.
  broker_zones = length(var.event_fabric_broker.additional_zones) == length(var.event_fabric_broker.additional_addresses) ? zipmap(
    concat([var.event_fabric_broker.internal_address], var.event_fabric_broker.additional_addresses),
    concat([var.event_fabric_broker.zone], var.event_fabric_broker.additional_zones),
  ) : {}

  # The committed stream catalogue (ADR 0100 §5, §7) — the single source of
  # seal age and peak byte rate — rather than a second copy in the tfvars.
  qip_events_config  = file("${path.module}/../event-fabric/streams.local.json")
  qip_fabricd_config = jsonencode({ environment = var.environment, region = var.region })

  # ADR 0110/0111/0112: what qip-fabricd refuses to start without outside
  # `local`. The broker's preconditions above make every one non-null.
  deployment            = var.environment
  google_tls_roots_path = local.google_roots_image_path
  admitted_peers        = local.fabric_admitted_peers
  managed_log           = var.event_fabric_broker.managed_log
  # One port, named once: the broker listens on it and every node's fabric
  # URL is built from it (decision 33.331), so the two cannot drift.
  broker_port = local.fabric_broker_port
  # The sha256 of each producer's token, by identity (decision 33.331). The
  # hash lines are written at release; absent, the broker admits no token.
  identities = try(var.event_fabric_broker.identities, {})
  # Decision 33.338: the broker's second interface, on Reflex, admitting the
  # broker port from the execution nodes' accounts alone. Null by default.
  reflex_access = local.fabric_reflex == null ? null : {
    network_id            = module.network.reflex_network_id
    subnet_cidr           = local.fabric_reflex.subnet_cidr
    addresses             = local.fabric_reflex_addresses
    node_service_accounts = [for node in values(module.execution_node) : node.service_account_email]
    node_subnet_cidrs     = [for node in values(var.execution_nodes) : node.subnet_cidr]
  }
  workload_certificates = {
    ca_pool              = local.cas_runtime.ca_pool
    certificate_template = local.cas_runtime.template
    lifetime_secs        = local.cas_runtime.lifetime_secs
    trust_roots_pem      = local.cas_runtime.trust_roots
  }
}

# --- the ledger --------------------------------------------------------------

resource "terraform_data" "ledgerd_is_placed" {
  count = var.ledgerd == null ? 0 : 1
  input = "ledgerd"

  lifecycle {
    precondition {
      condition     = contains(keys(var.trust_zones), "ledger")
      error_message = "ledgerd is set and trust_zones declares no `ledger` zone. The ledger writer lives in that zone's subnet and carries its tag; declare the zone, with a /24 of its own, in the same change."
    }

    precondition {
      condition     = var.enable_spanner
      error_message = "ledgerd is set and enable_spanner is false. A deployed qip-ledgerd commits to Spanner and refuses a local store (ADR 0113 §1), so a ledger with no database is a machine that can only refuse to start. Set enable_spanner = true in the same change."
    }

    precondition {
      condition     = var.event_fabric_broker != null
      error_message = "ledgerd is set and event_fabric_broker is null. The ledger books from the broker's P1 outcomes stream and refuses to start without QIP_LEDGER_FABRIC_URL; declare the broker in the same change."
    }

    precondition {
      condition     = var.certificate_authority != null && var.google_tls_roots_file != null
      error_message = "ledgerd is set and the environment has no certificate_authority or no google_tls_roots_file. qip-ledgerd's fabric client is mutual TLS on a CA Service certificate (ADR 0112) and refuses plaintext outside a developer's machine."
    }
  }
}

locals {
  # What the ledger reads, derived from the broker's own declaration and the
  # committed catalogue so the two cannot drift (R12-LEDGER-5011/5013/5018).
  # The URL is the broker's Fabric address on the service network, where the
  # ledger zone reaches it; the stream is the catalogue's one P1 outcomes
  # stream; the token secret is the ledger's own.
  #
  # With no broker declared the URL names a host under `.invalid`, which no
  # resolver answers (RFC 6761): the ledger starts, cannot connect, and
  # reports not-ready, which is the restrictive outcome and not a guessed
  # address. The plan is not refused because the harnesses plan a ledger
  # beside no broker on purpose; declaring the broker is a release-step act.
  ledger_fabric_url = var.event_fabric_broker == null ? "https://event-fabric-broker-not-declared.invalid:${local.fabric_broker_port}" : "https://${var.event_fabric_broker.internal_address}:${local.fabric_broker_port}"
  ledger_fabric_stream = one([
    for stream in jsondecode(local.qip_events_config).streams : stream.name
    if stream.qos_class == "p1_outcomes"
  ])
  # Proposed ruling (R12-FABRIC-9182, decision 33.138 leaves the figure
  # unstated): one partition. The broker and the ledger must agree, a ledger
  # reading fewer than the broker writes never books the rest, and one is the
  # count with no such mismatch to make. The broker's own
  # QIP_EVENT_FABRIC_PARTITIONS is the fabric rows' to state.
  ledger_fabric_partitions = 1
  ledger_fabric_token_secret_name = var.ledgerd == null ? null : "qip-fabric-token-ledgerd"
}

module "ledgerd" {
  source = "./modules/ledgerd"
  count  = var.ledgerd == null ? 0 : 1

  depends_on = [module.services, terraform_data.ledgerd_is_placed]

  project_id  = var.project_id
  environment = var.environment
  labels      = local.labels
  zone        = var.ledgerd.zone

  network_id   = module.network.service_network_id
  subnet_id    = module.trust_zones.zone_subnets["ledger"]
  network_tags = compact([lookup(module.trust_zones.zone_network_tags, "ledger", "")])

  internal_address      = var.ledgerd.internal_address
  boot_image            = var.ledgerd.boot_image
  machine_type          = var.ledgerd.machine_type
  archive_disk_size_gb  = var.ledgerd.archive_disk_size_gb
  account_id            = var.ledgerd.account_id
  fabric_consumer_group = var.ledgerd.fabric_consumer_group
  admitted_peers        = local.ledger_admitted_peers

  fabric_url             = local.ledger_fabric_url
  fabric_stream          = local.ledger_fabric_stream
  fabric_partitions      = local.ledger_fabric_partitions
  fabric_token_secret_id = module.secrets.secret_ids[local.ledger_fabric_token_secret_name]
  # The ledger's own one-host bootstrap, not the shared one: the route to
  # Spanner is this machine's alone (decision 33.130's shape).
  egress_bootstrap = file("${path.module}/../egress/envoy-ledgerd.yaml")

  # The store of record (ADR 0113): the instance and database modules/data
  # creates under enable_spanner, which `ledgerd_is_placed` requires.
  ledger_database = {
    project  = var.project_id
    instance = module.data.spanner_instance
    database = module.data.spanner_database
  }

  # ADR 0112: the ledger's fabric client is mutual TLS on a CA Service
  # workload certificate; `ledgerd_is_placed` makes these non-null.
  google_tls_roots_path = local.google_roots_image_path
  workload_certificates = {
    ca_pool              = local.cas_runtime.ca_pool
    certificate_template = local.cas_runtime.template
    lifetime_secs        = local.cas_runtime.lifetime_secs
    trust_roots_pem      = local.cas_runtime.trust_roots
  }
}

locals {
  # The event-fabric broker's port (ADR 0100 §1) and the URL every execution
  # node produces to (decision 33.331): mutual TLS to the broker's one
  # internal address, with the node's token beside its certificate.
  fabric_broker_port = 9200

  # The broker's Reflex interface (decision 33.338), when the environment
  # enables it: `event_fabric_broker.reflex_access`, read through try() so
  # this file plans before the protected patch admits the field. Null in
  # every environment today.
  fabric_reflex = var.event_fabric_broker == null ? null : try(var.event_fabric_broker.reflex_access, null)

  # Each broker's Reflex address, keyed by its Fabric address: host 10 of the
  # broker-access range for the first broker, 11 for the next. Computed once,
  # here; the broker reserves exactly these and each node's URL names the
  # first, so the two cannot disagree.
  fabric_reflex_addresses = local.fabric_reflex == null ? {} : {
    for index, address in concat([var.event_fabric_broker.internal_address], var.event_fabric_broker.additional_addresses) :
    address => cidrhost(local.fabric_reflex.subnet_cidr, 10 + index)
  }

  # What each node produces to. Null unless the broker's Reflex interface is
  # enabled and nodes are provisioned: the node is on the Reflex VPC and the
  # broker's Fabric address is unroutable from it, so a URL naming that
  # address would be a link that cannot connect. The token, its grant and
  # the node's fetch are provisioned regardless.
  fabric_url = local.fabric_reflex == null || !var.execution_nodes_enabled ? null : "https://${local.fabric_reflex_addresses[var.event_fabric_broker.internal_address]}:${local.fabric_broker_port}"

  # One token secret per provisioned node, created by `modules/secrets` so it
  # carries the platform's key, rotation and topic. Keyed by node so the
  # node's module receives its own secret and nobody else's.
  fabric_token_secret_names = var.event_fabric_broker == null || !var.execution_nodes_enabled ? {} : {
    for node_id, _ in var.execution_nodes : node_id => "qip-fabric-token-${node_id}"
  }
}

