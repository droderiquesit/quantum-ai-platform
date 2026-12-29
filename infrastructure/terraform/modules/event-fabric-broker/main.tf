# Event Fabric Broker module.
#
# ADR 0100 §2 assigns qip-fabricd the sole writer role of every partition's
# batch chain. ADR 0100 §3 specifies RF1 with fsync before acknowledgement,
# static leader epoch, and no consensus replication (blocked on C2).
# FABRIC-008 requires brokers on dedicated Compute Engine VMs spread across
# three zones in a region. FABRIC-089 requires stable internal addresses and
# no public endpoint. FABRIC-087 requires bootstrap through Cloud DNS SRV records.

# The provider constraint is in versions.tf and the outputs in outputs.tf.
# This file carried a second copy of each, which Terraform refuses outright
# ("Duplicate required providers configuration", "Duplicate output
# definition"), so the module could not be initialised, validated or planned.

locals {
  broker_count = var.enabled ? 1 : 0 # FABRIC-086 blocked(C2) = RF1 for now

  # One machine per stable address, and only where a zone is named. The
  # template alone started nothing: this module declared a template and two
  # DNS records and no instance, so `enabled = true` produced a name that
  # resolved to an address no machine held (W4.2). `broker_internal_addresses`
  # admits one broker on the local fabric and two or three only with ADR
  # 0111's managed log (variables.tf), whose Spanner lease makes them one
  # leader and its followers rather than several writers of one chain.
  brokers = var.enabled && alltrue([for zone in values(local.broker_zone) : zone != ""]) ? toset(var.broker_internal_addresses) : toset([])

  # FABRIC-008: the zone each broker runs in, by address. An address
  # `broker_zones` does not name takes `var.zone`, so a single broker needs
  # nothing new; two or three must each be named into a zone of their own,
  # because a zone lost with two brokers in it is two brokers lost at once.
  broker_zone = { for address in var.broker_internal_addresses : address => lookup(var.broker_zones, address, var.zone) }
}

# FABRIC-089: Brokers have stable internal addresses and no public endpoint.
# Instance template for event-fabric brokers with no external IP.
resource "google_compute_instance_template" "event_fabric_broker" {
  count       = local.broker_count
  name_prefix = "qip-event-fabric-broker-"
  description = "Event fabric broker instance template, no external IP"

  machine_type = var.machine_type

  service_account {
    email  = var.service_account_email
    scopes = ["https://www.googleapis.com/auth/cloud-platform"]
  }

  # An instance template has no `boot_disk` block — that is
  # `google_compute_instance`'s — and requires at least one `disk`. This is
  # the same boot disk the block described, in the shape the provider
  # accepts: the same image, type, size and label.
  disk {
    boot         = true
    auto_delete  = true
    source_image = var.boot_image
    disk_type    = var.disk_type
    disk_size_gb = var.disk_size_gb

    labels = {
      component = "event-fabric-broker"
    }
  }

  # The journal (ADR 0100 §3: fsync before acknowledgement). Its own disk,
  # because the startup script used to name `/dev/sdb` while the template
  # declared a boot disk and nothing else, so the journal device the broker
  # was told to use did not exist. Named by `device_name`, so the guest sees
  # it at `/dev/disk/by-id/google-qip-journal` whatever order the kernel
  # enumerates disks in. Not auto-deleted: a machine replaced is not a
  # journal discarded. Labelled `qip_journal` so the backup module's
  # snapshot schedule is the one the execution node's journal uses.
  disk {
    boot         = false
    auto_delete  = false
    device_name  = "qip-journal"
    disk_type    = var.disk_type
    disk_size_gb = var.journal_disk_size_gb

    # Provisioned rather than left to the type's default, because every
    # acknowledgement waits on this disk's fsync (ADR 0100 §3): a journal
    # sized by capacity alone inherits whatever performance Google derives
    # from its size, and an append rate the catalogue promises is then a
    # number nothing provisioned (FABRIC-085).
    provisioned_iops       = var.journal_provisioned_iops
    provisioned_throughput = var.journal_provisioned_throughput_mibps

    labels = {
      component   = "event-fabric-broker"
      qip_journal = "true"
    }
  }

  # No external IP (FABRIC-089): an external address exists only where an
  # `access_config` block is declared, and none is. `access_config = []` was
  # not valid configuration — it is a block, not an argument — and the
  # attribute is `subnetwork`, not `subnet`.
  network_interface {
    network    = var.network_id
    subnetwork = var.subnet_id
    stack_type = "IPV4_ONLY"
  }

  # The broker's Reflex interface (decision 33.338), only when
  # `reflex_access` is set. No access_config: no external address on it
  # either.
  dynamic "network_interface" {
    for_each = var.reflex_access == null ? [] : [var.reflex_access]

    content {
      network    = network_interface.value.network_id
      subnetwork = google_compute_subnetwork.reflex_access[0].id
      stack_type = "IPV4_ONLY"
    }
  }

  # The broker's service-network interface (decision 33.492), only when
  # `service_access` is set: the third, through which qip-fastbrain and
  # qip-deepbrain reach the broker. No access_config.
  dynamic "network_interface" {
    for_each = var.service_access == null ? [] : [var.service_access]

    content {
      network    = network_interface.value.network_id
      subnetwork = google_compute_subnetwork.service_access[0].id
      stack_type = "IPV4_ONLY"
    }
  }

  # Never a router (decision 33.338). With two interfaces on two VPCs, a
  # broker that forwarded would be the peering GCP-009's partition refuses;
  # with forwarding off, a packet that arrives on Reflex for a Fabric address
  # is dropped by Google's network before the guest sees it. Stated
  # explicitly though false is the default, so a test can pin it.
  can_ip_forward = false

  # `startup-script`, which the guest agent on every Google image runs. This
  # was `user-data`, which only a cloud-init image reads, so on the images
  # this platform bakes the script never ran at all.
  metadata = {
    startup-script = templatefile("${path.module}/startup.sh.tftpl", {
      qip_events_config          = base64encode(var.qip_events_config)
      qip_fabricd_config         = base64encode(var.qip_fabricd_config)
      qip_storage_journal_device = var.qip_storage_journal_device
      broker_port                = var.broker_port
      partitions                 = var.partitions
      health_port                = var.health_port
      egress_bootstrap           = var.egress_bootstrap == null ? "" : var.egress_bootstrap
      egress_endpoint            = var.egress_endpoint == null ? "" : var.egress_endpoint
      deployment                 = var.deployment
      region                     = var.region
      cas_ca_pool                = var.workload_certificates.ca_pool
      cas_certificate_template   = var.workload_certificates.certificate_template
      cas_lifetime_secs          = var.workload_certificates.lifetime_secs
      cas_trust_roots_base64     = base64encode(var.workload_certificates.trust_roots_pem)
      google_tls_roots_path      = var.google_tls_roots_path
      admitted_peers             = join(",", var.admitted_peers)
      identities_base64          = base64encode(join("", [for identity in sort(keys(var.identities)) : "${identity} ${var.identities[identity]}\n"]))
      has_identities             = length(var.identities) > 0
      peer_accounts_base64       = base64encode(join("", [for san in sort(keys(var.peer_accounts)) : "${san} ${var.peer_accounts[san].service_account} ${var.peer_accounts[san].identity}\n"]))
      uses_proxy                 = var.managed_log != null || var.archive != null
      archive_bucket             = var.archive == null ? "" : var.archive.bucket
      archive_prefix             = var.archive == null ? "" : var.archive.prefix
      archive_locked_bucket      = var.archive == null ? "" : var.archive.locked_bucket
      managed_log_database       = var.managed_log == null ? "" : var.managed_log.spanner_database
      managed_log_lease_ttl_ms   = var.managed_log == null ? 0 : var.managed_log.lease_ttl_ms
      # Decision 33.338: whether the broker has a Reflex interface, and so a
      # second protocol listener on that interface's address.
      reflex_access = var.reflex_access != null
    })
    enable-oslogin         = "TRUE"
    block-project-ssh-keys = "true"
  }

  # The zone's tag first: `modules/trust-zones` writes every allow and
  # deny rule for the control-fabric zone against it, and a machine without
  # it is outside the boundary the zone declares.
  tags = concat(var.network_tags, ["event-fabric-broker", "internal-only"])

  scheduling {
    automatic_restart   = true
    on_host_maintenance = "MIGRATE"
  }

  # SEC-070: Fabric compute boots shielded or not at all. The broker is the
  # sole writer of every partition's batch chain (ADR 0100 §2), so a boot
  # chain nobody can attest is a chain of custody nobody can attest either.
  shielded_instance_config {
    enable_secure_boot          = true
    enable_vtpm                 = true
    enable_integrity_monitoring = true
  }

  lifecycle {
    create_before_destroy = true
  }
}

# FABRIC-089: each broker's address is a reserved internal address in the
# control-fabric subnet, not only a literal handed to the interface. A literal
# on `network_ip` is held for exactly as long as the machine exists: replace
# the broker and the address is free for anything in the subnet to take while
# the A record still names it. Reserved here, the address outlives the
# machine, and Google refuses to hand it to anything else.
resource "google_compute_address" "event_fabric_broker" {
  for_each = local.brokers

  name         = "qip-event-fabric-broker-${replace(each.value, ".", "-")}"
  project      = var.project_id
  region       = var.region
  subnetwork   = var.subnet_id
  address_type = "INTERNAL"
  purpose      = "GCE_ENDPOINT"
  address      = each.value
  description  = "Stable internal address of an event-fabric broker; the fabric SRV/A records name it."
}

# The brokers: one machine per stable address the DNS records name. Not a
# managed instance group: a group's surge creates a replacement before
# retiring the original, outside any lease the broker takes, and on the local
# fabric two brokers on one chain are two writers (ADR 0100 §2). With the
# managed log the region's two or three instances contend for one Spanner
# lease and only its holder writes (ADR 0111). Each in a zone of its own
# (FABRIC-008), refused at plan when two share one.
# R12-FINOPS-10028 (GCP-015): a broker's capacity is held, not hoped for. A
# specific reservation per broker, in that broker's own zone, so a zonal
# stockout cannot refuse the replacement of the one machine that is the sole
# writer of its chain. `specific_reservation_required` keeps any other workload
# in the project from spending it. One per address, not one sized to the set:
# the brokers are in distinct zones and a reservation is zonal.
resource "google_compute_reservation" "event_fabric_broker" {
  for_each = local.brokers

  project = var.project_id
  name    = "qip-event-fabric-broker-${replace(each.value, ".", "-")}-capacity"
  zone    = local.broker_zone[each.value]

  specific_reservation_required = true

  specific_reservation {
    count = 1

    instance_properties {
      machine_type = var.machine_type
    }
  }
}

resource "google_compute_instance_from_template" "event_fabric_broker" {
  for_each = local.brokers

  name    = "qip-event-fabric-broker-${replace(each.value, ".", "-")}"
  project = var.project_id
  zone    = local.broker_zone[each.value]

  source_instance_template = google_compute_instance_template.event_fabric_broker[0].self_link_unique

  # Consume this broker's own reservation by name. The reservation is zonal and
  # the template is not, so the affinity is set on the instance, where the zone
  # is known.
  reservation_affinity {
    type = "SPECIFIC_RESERVATION"

    specific_reservation {
      key    = "compute.googleapis.com/reservation-name"
      values = [google_compute_reservation.event_fabric_broker[each.value].name]
    }
  }

  network_interface {
    network    = var.network_id
    subnetwork = var.subnet_id
    network_ip = google_compute_address.event_fabric_broker[each.value].address
    stack_type = "IPV4_ONLY"
  }

  dynamic "network_interface" {
    for_each = var.reflex_access == null ? [] : [var.reflex_access]

    content {
      network    = network_interface.value.network_id
      subnetwork = google_compute_subnetwork.reflex_access[0].id
      network_ip = google_compute_address.reflex_access[each.value].address
      stack_type = "IPV4_ONLY"
    }
  }

  dynamic "network_interface" {
    for_each = var.service_access == null ? [] : [var.service_access]

    content {
      network    = network_interface.value.network_id
      subnetwork = google_compute_subnetwork.service_access[0].id
      network_ip = google_compute_address.service_access[each.value].address
      stack_type = "IPV4_ONLY"
    }
  }

  lifecycle {
    precondition {
      condition     = length(distinct([for address in local.brokers : local.broker_zone[address]])) == length(local.brokers)
      error_message = "Two event-fabric brokers are placed in one zone (FABRIC-008): a zone outage would take both. Name each address in broker_zones into a distinct zone of the region."
    }

    precondition {
      condition     = (var.managed_log == null && var.archive == null) || (var.egress_bootstrap != null && var.egress_endpoint != null)
      error_message = "managed_log or archive is set and the broker has no egress path: it would reach Spanner or the archive bucket through a client with no TLS and no route. Pass egress_bootstrap (infrastructure/egress/envoy.yaml) and egress_endpoint (the proxy's gcp listener)."
    }

    # A Compute Engine machine has at most as many interfaces as vCPUs. Three
    # interfaces (Fabric, Reflex, service) need three vCPUs, and the shapes
    # this module admits come in 4, 8 and 16; a name that does not end in a
    # vCPU count is refused rather than guessed (decision 33.492).
    precondition {
      condition = (
        (var.reflex_access == null ? 0 : 1) + (var.service_access == null ? 0 : 1) + 1 <= 2
        || (can(regex("-[0-9]+$", var.machine_type)) && tonumber(regex("[0-9]+$", var.machine_type)) >= (var.reflex_access == null ? 0 : 1) + (var.service_access == null ? 0 : 1) + 1)
      )
      error_message = "The broker has ${(var.reflex_access == null ? 0 : 1) + (var.service_access == null ? 0 : 1) + 1} network interfaces and machine type ${var.machine_type} has too few vCPUs for them: a machine has at most one interface per vCPU. Use a shape of at least that many vCPUs, such as c4-standard-4."
    }

    precondition {
      condition     = startswith(local.broker_zone[each.value], "${var.region}-")
      error_message = "An event-fabric broker is placed in a zone outside var.region; every broker in a region contends for that region's lease (ADR 0111)."
    }
  }
}

# FABRIC-087: Clients bootstrap from Cloud DNS SRV records.
# Create internal DNS name for broker discovery via SRV records.
resource "google_dns_record_set" "event_fabric_broker_srv" {
  count = local.broker_count

  # Fully qualified, as Cloud DNS requires and the provider refuses at plan
  # without: `dns_zone_name` is the domain without its trailing dot, as
  # `modules/dns-zone`'s `domain` is, and the dot is added here.
  name         = "qip-event-fabric-broker.${var.dns_zone_name}."
  type         = "A"
  ttl          = 300
  managed_zone = var.managed_zone
  rrdatas      = var.broker_internal_addresses
}

# FABRIC-087: SRV record for broker discovery.
resource "google_dns_record_set" "event_fabric_broker_srv_tcp" {
  count = local.broker_count

  name         = "_qip-event-fabric._tcp.${var.dns_zone_name}."
  type         = "SRV"
  ttl          = 300
  managed_zone = var.managed_zone
  rrdatas = [
    # The target is the A record above, by its fully qualified name.
    "0 10 ${var.broker_port} qip-event-fabric-broker.${var.dns_zone_name}."
  ]
}

# --- the Reflex interface (decision 33.338) ----------------------------------
#
# Execution nodes are on the Reflex VPC and the broker on Fabric, and the two
# VPCs are not joined (GCP-009). What changes about that partition is exactly
# this, and nothing else: one small subnet on Reflex holding only the
# brokers' second interfaces; one admitted port, inbound, from the execution
# nodes' service accounts; nothing originated outward from it; and no
# forwarding on the broker, so the interface is an endpoint and not a route.
# Peering or a Network Connectivity Center spoke would join the whole of both
# VPCs, which is the decision GCP-009 exists to refuse. Off by default.

resource "google_compute_subnetwork" "reflex_access" {
  count = var.enabled && var.reflex_access != null ? 1 : 0

  project = var.project_id
  name    = "qip-event-fabric-broker-reflex-access"
  region  = var.region
  network = var.reflex_access.network_id

  ip_cidr_range = var.reflex_access.subnet_cidr

  # Kept on for the reason every subnet here keeps it (no external address
  # anywhere). It opens nothing: the deny-egress rule below refuses every
  # packet the broker's account originates on Reflex, Google APIs included,
  # and the broker reaches them through its Fabric interface.
  private_ip_google_access = true

  log_config {
    aggregation_interval = "INTERVAL_5_SEC"
    flow_sampling        = 1.0
    metadata             = "INCLUDE_ALL_METADATA"
  }
}

# Each broker's Reflex address, reserved for the reason its Fabric address is
# (FABRIC-089): the nodes' fabric URL names it, and a literal on the
# interface is held only while the machine exists.
resource "google_compute_address" "reflex_access" {
  for_each = var.reflex_access == null ? toset([]) : local.brokers

  name         = "qip-event-fabric-broker-reflex-${replace(each.value, ".", "-")}"
  project      = var.project_id
  region       = var.region
  subnetwork   = google_compute_subnetwork.reflex_access[0].id
  address_type = "INTERNAL"
  purpose      = "GCE_ENDPOINT"
  address      = var.reflex_access.addresses[each.value]
  description  = "An event-fabric broker's Reflex interface; execution nodes' fabric URL names it (decision 33.338)."

  lifecycle {
    precondition {
      condition     = contains(keys(var.reflex_access.addresses), each.value)
      error_message = "Broker ${each.value} has no Reflex address in reflex_access.addresses; every broker with a Reflex interface needs its own."
    }
  }
}

# A shell reaches the broker only through Identity-Aware Proxy, the same door
# the execution node has (decision 33.524). The post-deploy check of
# FABRIC-1027 reads the broker's /metrics over `gcloud compute ssh
# --tunnel-through-iap`, and the broker's loopback health port is not
# reachable any other way; without this rule that read times out on the
# deployed configuration and the check can only ever say UNMEASURED. IAP TCP
# forwarding originates from one documented range, so admitting that range on
# port 22 and nothing else leaves the door closed to the internet and open to
# holders of roles/iap.tunnelResourceAccessor who also pass OS Login. The
# target is the module's own tag, not the zone's, so no other machine in the
# zone gains a shell door from this rule.
resource "google_compute_firewall" "iap_ssh" {
  count = local.broker_count

  project = var.project_id
  name    = "qip-event-fabric-broker-iap-ssh"
  network = var.network_id

  direction = "INGRESS"
  priority  = 1000

  allow {
    protocol = "tcp"
    ports    = ["22"]
  }

  source_ranges = ["35.235.240.0/20"]
  target_tags   = ["event-fabric-broker"]
}

# The one admitted path: TCP on the broker port, inbound, from the execution
# nodes' service accounts to the broker's. Google refuses a rule mixing
# source service accounts with target tags, so the target is the broker's
# own service account, which on this network only its Reflex interface
# carries. No source range: a range admits whatever else lands in it.
resource "google_compute_firewall" "reflex_access_ingress" {
  count = length(google_compute_subnetwork.reflex_access)

  project = var.project_id
  name    = "qip-event-fabric-broker-reflex-in"
  network = var.reflex_access.network_id

  direction = "INGRESS"
  priority  = 1000

  allow {
    protocol = "tcp"
    ports    = ["${var.broker_port}"]
  }

  source_service_accounts = var.reflex_access.node_service_accounts
  target_service_accounts = [var.service_account_email]

  log_config {
    metadata = "INCLUDE_ALL_METADATA"
  }
}

# Nothing outward from the Reflex interface. Above every allow (priority
# 900, where the allows are 1000), so an allow added later for this account
# on Reflex is still denied. Return traffic for the admitted connections is
# unaffected: Google's firewall is stateful.
resource "google_compute_firewall" "reflex_access_deny_egress" {
  count = length(google_compute_subnetwork.reflex_access)

  project = var.project_id
  name    = "qip-event-fabric-broker-reflex-deny-out"
  network = var.reflex_access.network_id

  direction = "EGRESS"
  priority  = 900

  deny {
    protocol = "all"
  }

  destination_ranges      = ["0.0.0.0/0"]
  target_service_accounts = [var.service_account_email]

  log_config {
    metadata = "INCLUDE_ALL_METADATA"
  }
}

# --- The service-network interface (decision 33.492) ---------------------------
#
# qip-fastbrain and qip-deepbrain publish to the broker (R12-FABRIC-1027). They run on
# Cloud Run behind the service network's zone subnets, and nothing joins that
# network to the Fabric one, so the broker gets a third interface in a small
# subnet this module owns on the service network, in the pattern of the Reflex
# interface above: no forwarding, no NCC, no peering. It admits TCP on the broker
# port from the two clients' egress ranges only, and originates nothing there.

resource "google_compute_subnetwork" "service_access" {
  count = var.enabled && var.service_access != null ? 1 : 0

  project = var.project_id
  name    = "qip-event-fabric-broker-service-access"
  region  = var.region
  network = var.service_access.network_id

  ip_cidr_range = var.service_access.subnet_cidr

  private_ip_google_access = true

  log_config {
    aggregation_interval = "INTERVAL_5_SEC"
    flow_sampling        = 1.0
    metadata             = "INCLUDE_ALL_METADATA"
  }
}

resource "google_compute_address" "service_access" {
  for_each = var.service_access == null ? toset([]) : local.brokers

  name         = "qip-event-fabric-broker-service-${replace(each.value, ".", "-")}"
  project      = var.project_id
  region       = var.region
  subnetwork   = google_compute_subnetwork.service_access[0].id
  address_type = "INTERNAL"
  purpose      = "GCE_ENDPOINT"
  address      = var.service_access.addresses[each.value]
  description  = "An event-fabric broker's service-network interface; qip-fastbrain and qip-deepbrain's fabric URL names it (decision 33.492)."

  lifecycle {
    precondition {
      condition     = contains(keys(var.service_access.addresses), each.value)
      error_message = "Broker ${each.value} has no service-network address in service_access.addresses; every broker with this interface needs its own."
    }
  }
}

# TCP on the broker port, inbound, from the two clients' egress ranges, to the
# broker's own account (which on this network only this interface carries). The
# clients are Cloud Run services and have no account a firewall can name here,
# which is why this one rule is by range; the ranges are the zone subnets the
# two services' direct VPC egress uses, validated to be small and passed by the
# root from the committed trust zones.
resource "google_compute_firewall" "service_access_ingress" {
  count = length(google_compute_subnetwork.service_access)

  project = var.project_id
  name    = "qip-event-fabric-broker-service-in"
  network = var.service_access.network_id

  direction = "INGRESS"
  priority  = 1000

  allow {
    protocol = "tcp"
    ports    = ["${var.broker_port}"]
  }

  source_ranges           = var.service_access.client_ranges
  target_service_accounts = [var.service_account_email]

  log_config {
    metadata = "INCLUDE_ALL_METADATA"
  }
}

resource "google_compute_firewall" "service_access_deny_egress" {
  count = length(google_compute_subnetwork.service_access)

  project = var.project_id
  name    = "qip-event-fabric-broker-service-deny-out"
  network = var.service_access.network_id

  direction = "EGRESS"
  priority  = 900

  deny {
    protocol = "all"
  }

  destination_ranges      = ["0.0.0.0/0"]
  target_service_accounts = [var.service_account_email]

  log_config {
    metadata = "INCLUDE_ALL_METADATA"
  }
}
