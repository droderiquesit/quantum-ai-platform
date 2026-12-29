# One execution node.
#
# The Algorik blueprint's §41.2 and §41.4 describe the only workload on this
# platform that is not a container: one Rust binary on one dedicated C3 or C3D,
# supervised by systemd, with no container runtime between it and the kernel, no
# external address, and cores 2 upwards isolated so that the hot path is never
# descheduled by something that could have run elsewhere.
#
# ADR 0020 sequences the node's arrival and ADR 0024 is the owner's
# instruction to provision the blueprint runtime in code. The root module
# instantiates this once per entry in `execution_nodes`, and every
# environment's tfvars leaves that map empty: a node needs at least one venue
# to be configured for — the binary refuses an empty `QIP_VENUES` — and no
# venue's published ranges have been recorded anywhere. An empty map is a
# working configuration that provisions no machine, which is the honest
# state until a venue decision exists.
#
# # What this module can and cannot enforce
#
# Terraform can create a machine, a network path and an identity. It cannot set
# a kernel parameter. `isolcpus`, the huge pages, the absence of swap and the
# absence of a container runtime are properties of the image named in
# `boot_image`, and the startup script below **verifies** them at boot and
# refuses to start the unit when they are missing. That is the honest shape of
# the guarantee: this configuration does not make the kernel isolate anything,
# it makes a machine that did not isolate anything decline to trade. README.md
# has the full contract.
#
# # Binary Authorization has no analogue here
#
# The repository requires Binary Authorization on every deployed image, and
# every Cloud Run service in the catalogue evaluates the project policy on
# every revision. A bare Compute Engine instance has no admission controller:
# nothing sits between the image and the boot to evaluate a policy, because
# §41.4's whole point is that nothing sits between the binary and the kernel.
#
# This module does not enforce it and must not be read as doing so. What it can
# enforce, and does: an image pinned to one self-link rather than a family
# (`boot_image`, with a validation refusing a family), secure boot, vTPM and
# integrity monitoring. What it cannot: that the image was built from a signed
# artefact. The signing half of the chain in `.github/workflows/deploy.yml` is
# registry-side and survives the topology change; the admission half does not,
# and the substitute is the image build attesting what it packaged. That is a
# contract on the image, stated in README.md, not a control in this file.
#
# # Shadow mode is structural
#
# `shadow_mode` defaults to true, and with it on there is no venue egress rule
# and no venue-credential binding. The node is *unable* to open a venue session
# rather than configured not to. Nothing here accepts an autonomy ceiling: the
# ceiling is decided in three places already (see
# .claude/rules/01-security-and-safety.md) and a fourth would weaken all three.
#
# # The egress proxy is beside the binary, on loopback
#
# The same bootstrap `modules/egress-proxy` publishes for the Cloud Run
# sidecars is rendered into the startup script and run as a second systemd
# unit, `qip-egress.service`, bound to 127.0.0.1. The binary's outbound
# adapters are configured with `http://127.0.0.1:910x`, so the node needs no
# egress rule to a proxy — there is no address to permit — and the image
# contract gains one line: it ships `/usr/local/bin/envoy`. A second unit is
# the same category of thing as the first; §41.4's "no container runtime"
# is about what sits between the binary and the kernel, and a static Envoy
# under systemd sits beside it.

locals {
  name = "qip-${var.environment}-exec-${var.node_id}"

  # The tag every rule in this module targets, and the tag the instance
  # template applies. Exported so nothing else has to guess it — a rule
  # targeting a tag nothing carries is a rule that does nothing, and it does
  # nothing silently.
  node_tag = "qip-exec-${var.node_id}"

  # Lane B108: a peer is named by its cell id, which is what its frames
  # carry, and bound to the DNS name of the certificate CA Service issues it:
  # its node's service account (`google_service_account.node` below, in the
  # peer's own instance of this module) as a DNS name, `qip_tls::cas`. Both
  # use `service_account_id` so the name this node admits for a peer and the
  # name that peer's certificate carries cannot be written two ways. The
  # binary tags every frame from the connection with the bound cell, so a
  # peer still cannot speak for a cell it is not bound to. Until this, the
  # map was keyed by one name used as both, and on every `cas` node every
  # peer frame was refused as `sender_mismatch`.
  service_account_id = "qip-exec-${var.node_id}-${var.environment}"

  # R12-MESH-1073: whether this node fronts itself with a stable internal
  # address, and that address's place in the subnet as integers, so a
  # precondition can hold it inside the subnet and off the four addresses
  # Google reserves in every subnet (the first two and the last two).
  peer_mesh_front = var.peer_mesh == null ? null : var.peer_mesh.front_address
  peer_mesh_front_octets = local.peer_mesh_front == null ? [] : [
    for octet in split(".", local.peer_mesh_front) : tonumber(octet)
  ]
  subnet_octets = [for octet in split(".", split("/", var.subnet_cidr)[0]) : tonumber(octet)]
  subnet_bits   = tonumber(split("/", var.subnet_cidr)[1])
  subnet_size   = pow(2, 32 - local.subnet_bits)
  subnet_base = (
    local.subnet_octets[0] * 16777216 + local.subnet_octets[1] * 65536
    + local.subnet_octets[2] * 256 + local.subnet_octets[3]
  )
  peer_mesh_front_offset = length(local.peer_mesh_front_octets) != 4 ? -1 : (
    local.peer_mesh_front_octets[0] * 16777216 + local.peer_mesh_front_octets[1] * 65536
    + local.peer_mesh_front_octets[2] * 256 + local.peer_mesh_front_octets[3]
    -local.subnet_base
  )
  peer_mesh_peers = var.peer_mesh == null ? null : join(",", [
    for cell, peer in var.peer_mesh.peers :
    "${cell}=qip-exec-${cell}-${var.environment}.${var.project_id}.iam.gserviceaccount.com@${peer.address}:${peer.port}"
  ])

  # The broker's address and port, out of the fabric URL the variable's
  # validation holds to a private IPv4 address and a port (decision 33.338).
  fabric_host = var.fabric == null ? "" : regex("^https://([0-9.]+):([0-9]+)$", var.fabric.url)[0]
  fabric_port = var.fabric == null ? "" : regex("^https://([0-9.]+):([0-9]+)$", var.fabric.url)[1]

  # The shape's vCPU count, read off the machine type rather than asked for
  # separately. Two sources for one fact disagree eventually, and the
  # disagreement here would be an `isolcpus` range naming cores the machine
  # does not have — which the kernel ignores, leaving a node that boots, passes
  # every check anybody wrote, and schedules the hot path wherever it likes.
  vcpus = tonumber(regex("[0-9]+$", var.machine_type))

  # §41.3 assigns cores 0–1 to the OS, telemetry drainer and control-plane
  # client, and everything else to an isolated core. So the isolated range is
  # "2 to the last core" and it is derived, not configured. On a 16-vCPU shape
  # this is the blueprint's literal `2-15`; on an 8-vCPU shape it is `2-7` and
  # the thread assignment in §41.3 does not fit — see the README.
  isolated_cpus = "2-${local.vcpus - 1}"

  # ADR 0082 decision 4. `isolcpus` alone keeps the scheduler *off* the
  # isolated cores; it does not put anything on them. A process nobody pins
  # is scheduled onto the cores that remain — 0 and 1, the ones §41.3 gives
  # the OS — so a node provisioned with the range above and no affinity call
  # would run its one thread beside the OS while every isolated core idled,
  # and the startup script's `isolcpus` refusal would be guarding a machine
  # the binary cannot reach. The binary pins nothing (`unsafe_code = "forbid"`
  # and no crate for it, kept); the unit pins the process from outside, onto
  # the first isolated core. For a one-thread process the process-level pin
  # is the per-thread pin. Derived from the same range so the two cannot
  # disagree.
  first_isolated_cpu = 2

  # The venue list the binary is configured with. Present in shadow mode too:
  # `qip-edge-node` refuses an empty `QIP_VENUES`, and what the node may
  # actually reach is the firewall's business rather than this string's.
  venue_ids = join(",", sort(keys(var.venues)))

  # The venue credential is bound only where the environment could use it *and*
  # the node has been let out of shadow mode. Two conditions rather than one:
  # the first is the environment's autonomy ceiling, and the second is this
  # node's own standing. A node nobody has observed yet holding a credential it could
  # authenticate with is precisely the ordering ADR 0020 step 3 forbids.
  venue_credential_bound = (
    var.venue_credential_readable
    && !var.shadow_mode
    && var.venue_credential_secret_id != null
  )
}

# --- where it lives ---------------------------------------------------------

resource "google_compute_subnetwork" "node" {
  project = var.project_id
  name    = local.name
  region  = var.region
  network = var.network_id

  ip_cidr_range = var.subnet_cidr

  # The node has no external address at all, so this is the whole of its route
  # to Secret Manager. Without it the machine boots, fails to fetch the capital
  # envelope key and never serves — which is the correct failure, but a slow one
  # to diagnose.
  private_ip_google_access = true

  # "What did it talk to" is the first question after an incident on a machine
  # that holds venue sessions, and half a percent is enough to answer it.
  log_config {
    aggregation_interval = "INTERVAL_5_SEC"
    flow_sampling        = 0.5
    metadata             = "INCLUDE_ALL_METADATA"
  }
}

# Egress for a machine with no external address, in a region that has none.
#
# Off by default; see the variable for why a second NAT in the primary region is
# a conflict rather than a redundancy.
resource "google_compute_router" "egress" {
  count = var.create_egress_nat ? 1 : 0

  project = var.project_id
  name    = "${local.name}-router"
  region  = var.region
  network = var.network_id
}

# A fixed outbound address, because a counterparty that allow-lists us can only
# allow-list an address that stays put. AUTO_ONLY lets Google pick and replace
# addresses as the gateway scales, so a venue or data vendor that pinned one
# would silently lose us (SEC-013). MANUAL_ONLY with reserved addresses is the
# only allocation that makes the egress address a fact the desk can hand over.
resource "google_compute_address" "nat" {
  count = var.create_egress_nat ? 1 : 0

  project      = var.project_id
  name         = "${local.name}-nat-ip"
  region       = var.region
  address_type = "EXTERNAL"
}

resource "google_compute_router_nat" "egress" {
  count = var.create_egress_nat ? 1 : 0

  project = var.project_id
  name    = "${local.name}-nat"
  router  = google_compute_router.egress[0].name
  region  = var.region

  nat_ip_allocate_option = "MANUAL_ONLY"
  nat_ips                = [google_compute_address.nat[0].self_link]

  # This subnetwork and no other. `ALL_SUBNETWORKS_ALL_IP_RANGES` would make
  # this NAT the egress path for anything else that later lands in the region,
  # which is a widening performed by a module that has no business widening
  # anything.
  source_subnetwork_ip_ranges_to_nat = "LIST_OF_SUBNETWORKS"

  subnetwork {
    name                    = google_compute_subnetwork.node.id
    source_ip_ranges_to_nat = ["ALL_IP_RANGES"]
  }

  log_config {
    enable = true
    filter = "ALL"
  }
}

# --- who it is --------------------------------------------------------------

resource "google_service_account" "node" {
  project = var.project_id
  # A service account id is 6 to 30 characters. `qip-exec-` is 9, so a node id
  # and environment totalling more than 21 fails at apply, after the subnet and
  # the template exist. The precondition moves that to plan time.
  account_id = local.service_account_id

  lifecycle {
    precondition {
      condition     = length("qip-exec-${var.node_id}-${var.environment}") <= 30
      error_message = "The derived service account id qip-exec-${var.node_id}-${var.environment} is ${length("qip-exec-${var.node_id}-${var.environment}")} characters; Google allows 30. Shorten the node id."
    }
  }
  display_name = "qip execution node ${var.node_id} (${var.environment})"
  description  = "The identity of the ${var.node_id} execution node. Federated, never keyed."
}

# There is no `google_service_account_key` in this module and there must never
# be one. The instance authenticates as the account above through the metadata
# server, which is Workload Identity Federation by another name and leaves
# nothing on disk to steal. A downloaded key would survive the machine, and the
# machine is the only thing this identity is for.

# No grant on the capital-envelope key. The node verifies grants against the
# trust bundle baked into its image (ADR 0110), and `qip-edge-node` refuses
# to start holding the shared key as well, so a read on that secret would be
# a grant to mint what the bundle verifies, held by a machine that must not.

# The venue credential, bound only under both conditions in `locals`. Not a
# grant this module ever makes by default, and not one it makes at all for a
# node still in shadow mode.
resource "google_secret_manager_secret_iam_member" "venue_credential" {
  count = local.venue_credential_bound ? 1 : 0

  project   = var.project_id
  secret_id = var.venue_credential_secret_id
  role      = "roles/secretmanager.secretAccessor"
  member    = "serviceAccount:${google_service_account.node.email}"
}

# The node's fabric token (decision 33.331): one secret per cell, readable by
# this node's service account and by nothing else. The secret itself is
# created by `modules/secrets`, with every other platform secret, so it
# carries the same customer-managed key, rotation schedule and rotation topic;
# this module holds only the grant. The broker never reads it; it holds only
# the token's sha256 in its identities file. The secret's first version is
# written at release, by a person, and never by Terraform: a token in state is
# a token in every plan.
resource "google_secret_manager_secret_iam_member" "fabric_token" {
  count = var.fabric_token_secret_id == null ? 0 : 1

  project   = var.project_id
  secret_id = var.fabric_token_secret_id
  role      = "roles/secretmanager.secretAccessor"
  member    = "serviceAccount:${google_service_account.node.email}"
}

# The node's mesh token (decision 33.343), in the fabric token's pattern: one
# secret per cell, created by `modules/secrets`, readable by this node's
# account and by nothing else. qip-api keeps only the token's sha256 and
# checks it against the cell the lane path names, so a second reader of this
# secret could poll another cell's lane. Not a grant to qip-api's account:
# the API verifies a hash and never needs the value. Null, and so no grant,
# wherever the root provisions no node.
resource "google_secret_manager_secret_iam_member" "mesh_token" {
  count = var.mesh_token_secret_id == null ? 0 : 1

  project   = var.project_id
  secret_id = var.mesh_token_secret_id
  role      = "roles/secretmanager.secretAccessor"
  member    = "serviceAccount:${google_service_account.node.email}"
}

# Shadow mode's whole purpose is producing evidence — a node "matching the pod's
# decisions", in ADR 0020's words — and evidence that cannot leave the machine
# is not evidence anyone can check. These two are the narrowest roles that let
# it leave.
resource "google_project_iam_member" "telemetry" {
  project = var.project_id
  role    = "roles/monitoring.metricWriter"
  member  = "serviceAccount:${google_service_account.node.email}"
}

resource "google_project_iam_member" "logging" {
  project = var.project_id
  role    = "roles/logging.logWriter"
  member  = "serviceAccount:${google_service_account.node.email}"
}

# Object creation and nothing else, and only where a bucket is named. See
# modules/evidence: a writer that can delete makes an append-only store a store
# nobody has deleted from yet.
resource "google_storage_bucket_iam_member" "evidence" {
  count = var.evidence_bucket == null ? 0 : 1

  bucket = var.evidence_bucket
  role   = "roles/storage.objectCreator"
  member = "serviceAccount:${google_service_account.node.email}"
}

# Deliberately no Artifact Registry grant. §41.4 says no container runtime, so
# there is no image to pull at run time — the binary arrives in `boot_image`.
# A registry reader role here would be a permission held for a fetch that never
# happens, which is how a least-privilege identity stops being one.

# --- the machine ------------------------------------------------------------

# Compact placement: the instances this group creates sit as close together as
# the zone allows.
#
# For one instance this looks like it buys nothing, and it is here for the
# replacement rather than the steady state: blue-green brings a second machine
# up beside the first, and a replacement that lands in a distant part of the
# zone silently changes the number the whole architecture is built around.
resource "google_compute_resource_policy" "placement" {
  project = var.project_id
  name    = "${local.name}-placement"
  region  = var.region

  group_placement_policy {
    collocation = "COLLOCATED"
  }
}

resource "google_compute_health_check" "node" {
  project = var.project_id
  name    = "${local.name}-health"

  # Ten seconds and three failures before the group replaces the instance.
  # Faster than that and a garbage-collection pause becomes a machine
  # replacement; slower and a node that is not serving keeps its sessions.
  check_interval_sec  = 10
  timeout_sec         = 5
  healthy_threshold   = 2
  unhealthy_threshold = 3

  http_health_check {
    port         = var.health_port
    request_path = "/health"
  }

  log_config {
    enable = true
  }
}

# FINOPS-001: the Reflex VM's capacity is held, not hoped for. A zonal
# on-demand request for a dedicated C-series shape can fail with a stockout at
# the moment a blue-green replacement needs it, and a replacement that cannot
# start leaves the old node as the only one, exactly when it was being
# replaced for cause. A specific reservation sized to the group's target makes
# the capacity exist before the instance is asked for. It is declared only when
# the group holds an instance: Compute refuses a reservation of zero, and a
# node "provisioned, not running" has nothing to hold capacity for, so a
# reviewable zero-node plan costs nothing. The surge instance of the update
# policy is deliberately not reserved here; that is a cost decision for the
# owner (ADR 0099 C8), and sizing to target_size is what the requirement names.
resource "google_compute_reservation" "node" {
  count = var.node_count > 0 ? 1 : 0

  project = var.project_id
  name    = "${local.name}-capacity"
  zone    = var.zone

  # Only an instance that names this reservation may consume it, so no other
  # workload in the project quietly spends the capacity this node is meant to own.
  specific_reservation_required = true

  specific_reservation {
    count = var.node_count

    instance_properties {
      machine_type = var.machine_type
    }
  }
}

resource "google_compute_instance_template" "node" {
  project = var.project_id

  # `name_prefix` with `create_before_destroy`, because a template is immutable
  # once created: any change to the image, the startup script or the machine
  # type makes a new template, and the group is pointed at it. That is the
  # mechanism blue-green replacement rests on.
  name_prefix = "${local.name}-"

  machine_type = var.machine_type
  labels       = var.labels
  tags         = [local.node_tag]

  # Consume the reservation above, by name. Without this block a specific
  # reservation is never used and is billed for nothing.
  dynamic "reservation_affinity" {
    for_each = google_compute_reservation.node
    content {
      type = "SPECIFIC_RESERVATION"
      specific_reservation {
        key    = "compute.googleapis.com/reservation-name"
        values = [reservation_affinity.value.name]
      }
    }
  }

  lifecycle {
    create_before_destroy = true

    precondition {
      condition     = length(var.venues) > 0
      error_message = "No venue is configured. `qip-edge-node` refuses an empty QIP_VENUES, so this node would boot, fail and restart for ever. Name the venues it is configured for — in shadow mode it still will not reach them."
    }

    precondition {
      condition     = local.vcpus >= 8
      error_message = "A shape with ${local.vcpus} vCPUs leaves fewer than six isolated cores for the twenty-three modules in §41.2. The permitted machine types all satisfy this; a new one that does not is a shape to reject rather than a check to relax."
    }
  }

  disk {
    source_image = var.boot_image
    auto_delete  = true
    boot         = true
    disk_type    = var.boot_disk_type
    disk_size_gb = 100

    # The journal lives on this disk, and `modules/backup`'s snapshot schedule
    # finds the disks it covers by this label — the attachment command lists
    # `labels.qip_journal=true`. An unlabelled disk is a journal nothing
    # snapshots. `component` is what tells this disk from the ledger's archive
    # disk and the broker's journal disks, which carry `qip_journal` too:
    # scripts/post-deploy/verify-node-disk.sh filters on both labels, so it
    # judges only the node's disks.
    labels = merge(var.labels, { qip_journal = "true", component = "execution-node" })

    # R12-FINOPS-8040: the snapshot schedule is attached by the group when it
    # creates the disk, not by a command run afterwards, so no replaced node is
    # ever uncovered between its first boot and somebody remembering.
    resource_policies = var.journal_snapshot_policy == null ? [] : [var.journal_snapshot_policy]
  }

  network_interface {
    subnetwork = google_compute_subnetwork.node.id
    # R12-MESH-1073: a fronted node's one machine is created holding the
    # reserved address, so no second resource names a machine of its own.
    # A named per-instance configuration did, and Compute Engine created it
    # beside the group's target-sized machine: two machines for one cell
    # (the orchestrator's 2026-12-12 finding, and B21's 10112 refutation).
    network_ip = local.peer_mesh_front == null ? null : google_compute_address.peer_mesh_front[0].address

    # gVNIC, per §41.4. The virtio driver's interrupt behaviour is the
    # difference between a tail latency this architecture can explain and one it
    # cannot.
    nic_type = "GVNIC"

    # No `access_config` block, and its absence is the control. A machine with
    # no external address cannot be reached from the internet, which is a
    # stronger statement than any firewall rule — the same argument
    # modules/network makes for the cluster's nodes.
  }

  # TIER_1 networking, per §41.4. Google refuses this tier on shapes below the
  # family's vCPU threshold, and the refusal arrives at apply. The answer to it
  # is a larger machine, not a lower tier: the tier is part of the latency
  # argument the node exists to make.
  network_performance_config {
    total_egress_bandwidth_tier = "TIER_1"
  }

  service_account {
    email = google_service_account.node.email

    # `cloud-platform` is the scope, and the IAM bindings above are the
    # permissions. Scopes are the older, coarser mechanism and narrowing them
    # here would hide which of the two is actually granting anything; the
    # account holds four roles and nothing it could reach with a wider scope.
    scopes = ["cloud-platform"]
  }

  # The placement policy above. One policy, and the API permits only one.
  resource_policies = [google_compute_resource_policy.placement.id]

  scheduling {
    # Live migration moves a running machine between hosts, and the pause it
    # takes is invisible to everything except the workload whose entire purpose
    # is microseconds. `TERMINATE` instead: the instance stops, the group
    # notices and replaces it, and a replacement is a thing the deployment can
    # see.
    on_host_maintenance = "TERMINATE"
    automatic_restart   = true
    preemptible         = false
  }

  shielded_instance_config {
    enable_secure_boot          = true
    enable_vtpm                 = true
    enable_integrity_monitoring = true
  }

  metadata = {
    # OS Login, project-wide keys blocked, serial console off. The node holds
    # venue sessions; the set of people who may open a shell on it is defined by
    # IAM and nothing else, and the serial port is the one door that bypasses
    # that.
    enable-oslogin         = "TRUE"
    block-project-ssh-keys = "TRUE"
    serial-port-enable     = "FALSE"

    startup-script = templatefile("${path.module}/templates/startup.sh.tftpl", {
      fabric_url                 = try(var.fabric.url, "")
      fabric_partition           = try(var.fabric.partition, 0)
      fabric_token_secret_id     = var.fabric_token_secret_id == null ? "" : var.fabric_token_secret_id
      project_id                 = var.project_id
      node_id                    = var.node_id
      region                     = var.region
      venue_ids                  = local.venue_ids
      health_port                = var.health_port
      egress_endpoint            = var.egress_endpoints["gcp"]
      egress_bootstrap           = var.egress_bootstrap
      shadow_mode                = var.shadow_mode
      default_pricing            = var.default_pricing
      venue_quote_limits         = var.venue_quote_limits
      strategy_plan_path         = var.strategy_plan_path
      venue_tape_path            = var.venue_tape_path
      listing_register_path      = var.listing_register_path
      cross_region_mirror_path   = var.cross_region_mirror_path
      peer_mesh                  = var.peer_mesh
      peer_mesh_peers            = local.peer_mesh_peers
      region_allocation          = var.region_allocation
      isolated_cpus              = local.isolated_cpus
      first_isolated_cpu         = local.first_isolated_cpu
      required_hugepages_gb      = var.required_hugepages_gb
      watchdog_seconds           = var.watchdog_seconds
      venue_credential_secret_id = local.venue_credential_bound ? var.venue_credential_secret_id : ""
      deployment                 = var.environment
      trust_bundle_path          = var.trust_bundle_path
      google_tls_roots_path      = var.google_tls_roots_path
      cas_ca_pool                = var.workload_certificates.ca_pool
      cas_certificate_template   = var.workload_certificates.certificate_template
      cas_lifetime_secs          = var.workload_certificates.lifetime_secs
      cas_trust_roots_base64     = base64encode(var.workload_certificates.trust_roots_pem)
      strategy_plan_base64       = base64encode(var.strategy_plan_content)
      venue_tape_base64          = base64encode(var.venue_tape_content)
      listing_register_base64    = base64encode(var.listing_register_content)
      fencing_lease_path         = var.fencing_lease_path
      node_role                  = "primary"
      node_name                  = "${local.name}-primary"
    })
  }
}

# The group, and the mechanism of §41.4's blue-green replacement.
#
# Zonal rather than regional: a compact placement policy is a claim about
# proximity within one zone, and a regional group would undo it.
resource "google_compute_instance_group_manager" "node" {
  project = var.project_id
  name    = local.name
  zone    = var.zone

  base_instance_name = local.name
  target_size        = var.node_count

  version {
    instance_template = google_compute_instance_template.node.id
  }

  named_port {
    name = "health"
    port = var.health_port
  }

  # Blue-green, spelled out.
  #
  # `max_surge_fixed = 1` with `max_unavailable_fixed = 0` and
  # `replacement_method = "SUBSTITUTE"` means: bring the new machine up, wait
  # for it to pass the health check, then take the old one away. The old node
  # keeps serving until the new one is proven, which is the only ordering that
  # makes a replacement reversible.
  #
  # A node that states `peer_mesh.front_address` cannot be replaced that way.
  # Compute Engine refuses a group with a stateful internal address unless it
  # replaces by RECREATE with no surge: a surged machine would need a second
  # copy of the one address the peers hold. That node is replaced in place,
  # old machine first and new one after, and is down for the gap — the price
  # of an address a peer can name without a load balancer in front of it
  # (R12-MESH-1073). A node with no front keeps the surge.
  update_policy {
    type                           = "PROACTIVE"
    minimal_action                 = "REPLACE"
    most_disruptive_allowed_action = "REPLACE"
    max_surge_fixed                = local.peer_mesh_front == null ? 1 : 0
    max_unavailable_fixed          = local.peer_mesh_front == null ? 0 : 1
    replacement_method             = local.peer_mesh_front == null ? "SUBSTITUTE" : "RECREATE"
  }

  # Keeps the machine's internal address across a replacement when the node
  # is fronted; NEVER on delete: the address is the identity peers hold and
  # must not return to the subnet's pool.
  dynamic "stateful_internal_ip" {
    for_each = local.peer_mesh_front == null ? [] : ["nic0"]
    content {
      interface_name = stateful_internal_ip.value
      delete_rule    = "NEVER"
    }
  }

  auto_healing_policies {
    health_check = google_compute_health_check.node.id

    # Five minutes. The node fetches secrets, verifies the image contract and
    # opens its sessions before it answers; a shorter delay replaces machines
    # that were starting normally, and a group that recreates a booting instance
    # never converges.
    initial_delay_sec = 300
  }

  lifecycle {
    # The group's size is a deployment decision, not a drift to correct: an
    # operator who scales to zero during an incident should not have Terraform
    # scale it back on the next apply.
    ignore_changes = [target_size]
  }
}

# --- what it may reach ------------------------------------------------------

# Everything out is denied. Declared at a priority below the allows, so a rule
# that is deleted leaves the node unable to connect rather than able to reach
# anything.
resource "google_compute_firewall" "deny_egress" {
  project = var.project_id
  name    = "${local.name}-deny-egress"
  network = var.network_id

  direction = "EGRESS"
  priority  = 65000

  deny {
    protocol = "all"
  }

  destination_ranges = ["0.0.0.0/0"]
  target_tags        = [local.node_tag]

  log_config {
    metadata = "INCLUDE_ALL_METADATA"
  }
}

# Google APIs, over the restricted VIP or a Private Service Connect endpoint.
# This is how the node reads its capital envelope key and writes its telemetry,
# and it is the only path that is not optional.
resource "google_compute_firewall" "google_apis" {
  project = var.project_id
  name    = "${local.name}-google-apis"
  network = var.network_id

  direction = "EGRESS"
  priority  = 1000

  allow {
    protocol = "tcp"
    ports    = ["443"]
  }

  destination_ranges = [var.google_apis_range]
  target_tags        = [local.node_tag]
}

# No rule for an egress proxy. The proxy is `qip-egress.service` on this
# machine, bound to loopback, so there is no address for the binary to be
# permitted to reach; what the proxy itself reaches is the Google APIs rule
# above, and — for the IBM hosts — nothing, until a venue-style allowlist
# entry with the counterparty's published ranges is written for this node.

# The central plane: capital envelopes in, evidence and exposure out. A node
# that has lost this keeps working inside the envelope it already holds, which
# is the property ADR 0008 exists to provide — so this is a path the node uses,
# not one it depends on.
resource "google_compute_firewall" "central_plane" {
  count = length(var.central_plane_ranges) > 0 ? 1 : 0

  project = var.project_id
  name    = "${local.name}-central-plane"
  network = var.network_id

  direction = "EGRESS"
  priority  = 1000

  allow {
    protocol = "tcp"
    ports    = ["443", "8080"]
  }

  destination_ranges = var.central_plane_ranges
  target_tags        = [local.node_tag]
}

# One rule per venue, named after the venue, and **none at all in shadow mode**.
#
# This is where shadow mode stops being a claim. A node that has not been
# observed has no route to a venue: not a disabled route, not a route behind a
# flag the binary reads, no route. Turning `shadow_mode` off is what creates
# these rules, and it is a diff somebody reviews.
#
# A single rule listing every venue range and every venue port would permit each
# venue's port to every venue's address, which is a cross product nobody asked
# for and nobody would notice.
resource "google_compute_firewall" "venue" {
  for_each = var.shadow_mode ? {} : var.venues

  project = var.project_id
  name    = "${local.name}-venue-${lower(each.key)}"
  network = var.network_id

  direction = "EGRESS"
  priority  = 1000

  allow {
    protocol = "tcp"
    ports    = [tostring(each.value.port)]
  }

  destination_ranges = [each.value.cidr]
  target_tags        = [local.node_tag]

  log_config {
    metadata = "INCLUDE_ALL_METADATA"
  }
}

# The event-fabric broker (decision 33.338), and only when a fabric is named:
# egress to the broker's one Reflex address on its one port. The broker
# admits this node by its service account on the other side; this rule is
# what lets the connection leave. Per address, never per range, for the
# peer mesh's reason below.
resource "google_compute_firewall" "fabric_egress" {
  count = var.fabric == null ? 0 : 1

  project = var.project_id
  name    = "${local.name}-fabric-egress"
  network = var.network_id

  direction = "EGRESS"
  priority  = 1000

  allow {
    protocol = "tcp"
    ports    = ["${local.fabric_port}"]
  }

  destination_ranges = ["${local.fabric_host}/32"]
  target_tags        = [local.node_tag]

  log_config {
    metadata = "INCLUDE_ALL_METADATA"
  }
}

# The ledger's read API (decisions 33.517, 33.518 and 33.523), for the node's own
# `ledger-read`. One rule, one destination address as a /32, the ledger's port,
# this node's tag alone, and none while `ledger_read_address` is null. The
# node's egress is denied beyond what is listed here, and the trust-zone grant
# `execution->ledger` alone does not open a port: without this rule the read
# times out. The ledger admits the node's certificate name separately, and only
# to read.
resource "google_compute_firewall" "ledger_read_egress" {
  count = var.ledger_read_address == null ? 0 : 1

  project = var.project_id
  name    = "${local.name}-ledger-read-egress"
  network = var.network_id

  direction = "EGRESS"
  priority  = 1000

  allow {
    protocol = "tcp"
    ports    = ["${var.ledger_read_port}"]
  }

  destination_ranges = ["${var.ledger_read_address}/32"]
  target_tags        = [local.node_tag]

  log_config {
    metadata = "INCLUDE_ALL_METADATA"
  }
}

# The peer mesh (ADR 0116), both ways and for the peers named alone.
#
# Egress to each peer's stable address on its port, and ingress from each
# peer's address on this node's listen port: the two rules are what let
# `qip-peer-link` connect out and accept in, and neither exists while
# `peer_mesh` is null. Per peer address, never per subnet — a peer is one
# machine fronted by one address, and a rule admitting its range would admit
# whatever else is in it. The link authenticates every connection with a
# workload certificate (ADR 0112); these rules decide only who can reach the
# handshake. Logged, like the venue rules, because a connection on this port
# is a counterparty.
resource "google_compute_firewall" "peer_mesh_egress" {
  count = var.peer_mesh == null ? 0 : 1

  project = var.project_id
  name    = "${local.name}-peer-mesh-egress"
  network = var.network_id

  direction = "EGRESS"
  priority  = 1000

  allow {
    protocol = "tcp"
    ports    = distinct([for peer in values(var.peer_mesh.peers) : "${peer.port}"])
  }

  destination_ranges = distinct([for peer in values(var.peer_mesh.peers) : "${peer.address}/32"])
  target_tags        = [local.node_tag]

  log_config {
    metadata = "INCLUDE_ALL_METADATA"
  }
}

# R12-MESH-1073: the stable internal address every peer names this node by.
# A managed group's machine is otherwise handed whatever address the subnet
# has free, so after any replacement a peer would be left dialling an address
# that no longer exists. The address is reserved in the node's own subnet and
# put on the machine's nic0 by the instance template — no forwarding rule and no load
# balancer, which `qip-acceptance`'s gcp_placement suite refuses on the
# execution node because a proxy on the Reflex path has latency and failure
# nobody measured. Off unless `peer_mesh` states a `front_address`.
resource "google_compute_address" "peer_mesh_front" {
  count = local.peer_mesh_front == null ? 0 : 1

  project      = var.project_id
  name         = "${local.name}-peer-front"
  region       = var.region
  address_type = "INTERNAL"
  purpose      = "GCE_ENDPOINT"
  subnetwork   = google_compute_subnetwork.node.id
  address      = local.peer_mesh_front

  lifecycle {
    # One address cannot serve two machines; zero is a node provisioned and
    # not running, which holds the address and starts nothing.
    precondition {
      condition     = var.node_count <= 1
      error_message = "A node that states peer_mesh.front_address runs at most one machine, the one holding the reserved address; set node_count to 0 or 1."
    }
    precondition {
      condition     = local.peer_mesh_front_offset >= 2 && local.peer_mesh_front_offset <= local.subnet_size - 3
      error_message = "peer_mesh.front_address ${coalesce(local.peer_mesh_front, "null")} is not a usable address of this node's subnet ${var.subnet_cidr}: it must lie inside it and off the first two and last two addresses Google reserves."
    }
  }
}

resource "google_compute_firewall" "peer_mesh_ingress" {
  count = var.peer_mesh == null ? 0 : 1

  project = var.project_id
  name    = "${local.name}-peer-mesh-ingress"
  network = var.network_id

  direction = "INGRESS"
  priority  = 1000

  allow {
    protocol = "tcp"
    ports    = ["${var.peer_mesh.listen_port}"]
  }

  source_ranges = distinct([for peer in values(var.peer_mesh.peers) : "${peer.address}/32"])
  target_tags   = [local.node_tag]

  log_config {
    metadata = "INCLUDE_ALL_METADATA"
  }
}

# --- what may reach it ------------------------------------------------------

# Health checks from Google's own ranges, on the health port and nothing else.
# The managed instance group's auto-healing is what makes blue-green
# replacement wait for a working machine, and without this rule every probe
# fails, every new instance is judged unhealthy, and the group replaces
# machines for ever.
resource "google_compute_firewall" "health_checks" {
  project = var.project_id
  name    = "${local.name}-health-checks"
  network = var.network_id

  direction = "INGRESS"
  priority  = 1000

  allow {
    protocol = "tcp"
    ports    = [tostring(var.health_port)]
  }

  # The documented ranges Google health checks originate from.
  source_ranges = ["35.191.0.0/16", "130.211.0.0/22"]
  target_tags   = [local.node_tag]
}

# A shell reaches the node only through Identity-Aware Proxy (GCP-057). IAP
# TCP forwarding originates from one documented range; admitting that range on
# port 22 and nothing else means the door is open to the holders of
# roles/iap.tunnelResourceAccessor who also pass OS Login (enable-oslogin
# above), and still closed to the internet, which cannot source from it. Without
# the rule "no public SSH" is true only because nobody can open a shell at all,
# and the first operator who needed one would be tempted to widen the deny.
resource "google_compute_firewall" "iap_ssh" {
  project = var.project_id
  name    = "${local.name}-iap-ssh"
  network = var.network_id

  direction = "INGRESS"
  priority  = 1000

  allow {
    protocol = "tcp"
    ports    = ["22"]
  }

  source_ranges = ["35.235.240.0/20"]
  target_tags   = [local.node_tag]
}

# Everything else inbound is denied. The VPC denies ingress by default and this
# rule changes nothing about that — it is here so a reviewer can see the posture
# on the machine that holds the venue sessions rather than infer it from a
# module two directories away.
resource "google_compute_firewall" "deny_ingress" {
  project = var.project_id
  name    = "${local.name}-deny-ingress"
  network = var.network_id

  direction = "INGRESS"
  priority  = 65100

  deny {
    protocol = "all"
  }

  source_ranges = ["0.0.0.0/0"]
  target_tags   = [local.node_tag]

  log_config {
    metadata = "INCLUDE_ALL_METADATA"
  }
}

# --- Standby node (GCP-043) -------------------------------------------------------
#
# A standby Reflex node in a different zone, started warm under the same
# service account and IAM bindings, holding the same fencing lease as the
# primary under `QIP_NODE_ROLE=standby`. Nothing here, and nothing in the
# binary, monitors the primary over the network — this comment said the
# standby did so "via a fencing token", and no code ever held one. What
# exists is `qip-edge-node`'s `standby.rs`: the standby promotes only when the
# holder's lease record has gone unrenewed for ttl + margin, every venue
# reports the old session ended, and its compare-and-swap to the next epoch
# lands; until then every order it forms is refused under `fenced`. The lease
# store is a file, which the binary itself says is correct on one host only,
# so across two zones this pair is not yet fenced — `fencing_lease_path`
# says why, and no environment enables it. Terraform only creates the
# standby's infrastructure when var.standby_enabled = true.

locals {
  standby_node_tag = "qip-exec-${var.node_id}-standby"
  standby_name     = "qip-${var.environment}-exec-${var.node_id}-standby"
}

resource "google_compute_subnetwork" "standby" {
  count = var.standby_enabled ? 1 : 0

  project = var.project_id
  name    = local.standby_name
  region  = var.region
  network = var.network_id

  ip_cidr_range = var.standby_subnet_cidr

  private_ip_google_access = true

  log_config {
    aggregation_interval = "INTERVAL_5_SEC"
    flow_sampling        = 0.5
    metadata             = "INCLUDE_ALL_METADATA"
  }
}

resource "google_compute_resource_policy" "standby_placement" {
  count = var.standby_enabled ? 1 : 0

  project = var.project_id
  name    = "${local.standby_name}-placement"
  region  = var.region

  group_placement_policy {
    collocation = "COLLOCATED"
  }
}

resource "google_compute_health_check" "standby" {
  count = var.standby_enabled ? 1 : 0

  project = var.project_id
  name    = "${local.standby_name}-health"

  check_interval_sec  = 10
  timeout_sec         = 5
  healthy_threshold   = 2
  unhealthy_threshold = 3

  http_health_check {
    port         = var.health_port
    request_path = "/health"
  }

  log_config {
    enable = true
  }
}

resource "google_compute_reservation" "standby" {
  count = var.standby_enabled && var.node_count > 0 ? 1 : 0

  project = var.project_id
  name    = "${local.standby_name}-capacity"
  zone    = var.standby_zone

  specific_reservation_required = true

  specific_reservation {
    count = var.node_count

    instance_properties {
      machine_type = var.machine_type
    }
  }
}

resource "google_compute_instance_template" "standby" {
  count = var.standby_enabled ? 1 : 0

  project = var.project_id

  name_prefix = "${local.standby_name}-"

  machine_type = var.machine_type
  labels       = var.labels

  # The primary's tag as well as its own. The standby is promoted to hold the
  # same cell, so it reaches exactly what the primary reaches — Google APIs,
  # the central plane and, out of shadow mode, the venues — through the
  # primary's rules rather than copies of them, and its shell is the one IAP
  # rule. Copies were how it once had a second rule opening port 22 and three
  # egress allows no test read (2026-10-06). Its own tag carries only what is
  # the standby's alone: the fencing ingress, its health-check allow, and a
  # deny-all each way that stays in force if the shared tag is ever dropped.
  tags = [local.node_tag, local.standby_node_tag]

  dynamic "reservation_affinity" {
    for_each = google_compute_reservation.standby
    content {
      type = "SPECIFIC_RESERVATION"
      specific_reservation {
        key    = "compute.googleapis.com/reservation-name"
        values = [reservation_affinity.value.name]
      }
    }
  }

  lifecycle {
    create_before_destroy = true

    precondition {
      condition     = local.vcpus >= 8
      error_message = "Standby machine type must have at least 8 vCPUs"
    }
  }

  disk {
    source_image = var.boot_image
    auto_delete  = true
    boot         = true
    disk_type    = var.boot_disk_type
    disk_size_gb = 100

    labels = merge(var.labels, { qip_journal = "true", component = "execution-node" })

    # R12-FINOPS-8040: the snapshot schedule is attached by the group when it
    # creates the disk, not by a command run afterwards, so no replaced node is
    # ever uncovered between its first boot and somebody remembering.
    resource_policies = var.journal_snapshot_policy == null ? [] : [var.journal_snapshot_policy]
  }

  network_interface {
    subnetwork = google_compute_subnetwork.standby[0].id
    nic_type   = "GVNIC"
  }

  network_performance_config {
    total_egress_bandwidth_tier = "TIER_1"
  }

  service_account {
    email  = google_service_account.node.email
    scopes = ["cloud-platform"]
  }

  resource_policies = [google_compute_resource_policy.standby_placement[0].id]

  scheduling {
    on_host_maintenance = "TERMINATE"
    automatic_restart   = true
    preemptible         = false
  }

  shielded_instance_config {
    enable_secure_boot          = true
    enable_vtpm                 = true
    enable_integrity_monitoring = true
  }

  metadata = {
    enable-oslogin         = "TRUE"
    block-project-ssh-keys = "TRUE"
    serial-port-enable     = "FALSE"

    startup-script = templatefile("${path.module}/templates/startup.sh.tftpl", {
      fabric_url                 = try(var.fabric.url, "")
      fabric_partition           = try(var.fabric.partition, 0)
      fabric_token_secret_id     = var.fabric_token_secret_id == null ? "" : var.fabric_token_secret_id
      project_id                 = var.project_id
      node_id                    = var.node_id
      region                     = var.region
      venue_ids                  = local.venue_ids
      health_port                = var.health_port
      egress_endpoint            = var.egress_endpoints["gcp"]
      egress_bootstrap           = var.egress_bootstrap
      shadow_mode                = var.shadow_mode
      default_pricing            = var.default_pricing
      venue_quote_limits         = var.venue_quote_limits
      strategy_plan_path         = var.strategy_plan_path
      venue_tape_path            = var.venue_tape_path
      listing_register_path      = var.listing_register_path
      cross_region_mirror_path   = var.cross_region_mirror_path
      peer_mesh                  = var.peer_mesh
      peer_mesh_peers            = local.peer_mesh_peers
      region_allocation          = var.region_allocation
      isolated_cpus              = local.isolated_cpus
      first_isolated_cpu         = local.first_isolated_cpu
      required_hugepages_gb      = var.required_hugepages_gb
      watchdog_seconds           = var.watchdog_seconds
      venue_credential_secret_id = local.venue_credential_bound ? var.venue_credential_secret_id : ""
      deployment                 = var.environment
      trust_bundle_path          = var.trust_bundle_path
      google_tls_roots_path      = var.google_tls_roots_path
      cas_ca_pool                = var.workload_certificates.ca_pool
      cas_certificate_template   = var.workload_certificates.certificate_template
      cas_lifetime_secs          = var.workload_certificates.lifetime_secs
      cas_trust_roots_base64     = base64encode(var.workload_certificates.trust_roots_pem)
      strategy_plan_base64       = base64encode(var.strategy_plan_content)
      venue_tape_base64          = base64encode(var.venue_tape_content)
      listing_register_base64    = base64encode(var.listing_register_content)
      fencing_lease_path         = var.fencing_lease_path
      node_role                  = "standby"
      node_name                  = "${local.name}-standby"
    })
  }
}

resource "google_compute_instance_group_manager" "standby" {
  count = var.standby_enabled ? 1 : 0

  project = var.project_id
  name    = local.standby_name
  zone    = var.standby_zone

  base_instance_name = local.standby_name
  target_size        = var.node_count

  version {
    instance_template = google_compute_instance_template.standby[0].id
  }

  named_port {
    name = "health"
    port = var.health_port
  }

  update_policy {
    type                           = "PROACTIVE"
    minimal_action                 = "REPLACE"
    most_disruptive_allowed_action = "REPLACE"
    max_surge_fixed                = 1
    max_unavailable_fixed          = 0
    replacement_method             = "SUBSTITUTE"
  }

  auto_healing_policies {
    health_check      = google_compute_health_check.standby[0].id
    initial_delay_sec = 300
  }

  lifecycle {
    ignore_changes = [target_size]
  }
}

# Standby firewall rules: its own deny-all in each direction and its own
# health-check allow. Every other allow it needs is the primary's, reached
# through the shared tag on its template.
resource "google_compute_firewall" "standby_deny_egress" {
  count = var.standby_enabled ? 1 : 0

  project = var.project_id
  name    = "${local.standby_name}-deny-egress"
  network = var.network_id

  direction = "EGRESS"
  priority  = 65000

  deny {
    protocol = "all"
  }

  destination_ranges = ["0.0.0.0/0"]
  target_tags        = [local.standby_node_tag]

  log_config {
    metadata = "INCLUDE_ALL_METADATA"
  }
}

resource "google_compute_firewall" "standby_health_checks" {
  count = var.standby_enabled ? 1 : 0

  project = var.project_id
  name    = "${local.standby_name}-health-checks"
  network = var.network_id

  direction = "INGRESS"
  priority  = 1000

  allow {
    protocol = "tcp"
    ports    = [tostring(var.health_port)]
  }

  source_ranges = ["35.191.0.0/16", "130.211.0.0/22"]
  target_tags   = [local.standby_node_tag]
}

resource "google_compute_firewall" "standby_deny_ingress" {
  count = var.standby_enabled ? 1 : 0

  project = var.project_id
  name    = "${local.standby_name}-deny-ingress"
  network = var.network_id

  direction = "INGRESS"
  priority  = 65100

  deny {
    protocol = "all"
  }

  source_ranges = ["0.0.0.0/0"]
  target_tags   = [local.standby_node_tag]

  log_config {
    metadata = "INCLUDE_ALL_METADATA"
  }
}

# Primary to standby on port 9443. Nothing listens there today: promotion
# reads the lease record, not a liveness probe (see the standby comment
# above). The rule is kept as declared, and its harness still asserts it; it
# admits only the primary's subnet to the standby's tag.
resource "google_compute_firewall" "fencing" {
  count = var.standby_enabled ? 1 : 0

  project = var.project_id
  name    = "qip-${var.environment}-exec-fencing"
  network = var.network_id

  direction = "INGRESS"
  priority  = 900

  allow {
    protocol = "tcp"
    ports    = ["9443"]
  }

  destination_ranges = [var.standby_subnet_cidr]
  source_ranges      = [var.subnet_cidr]
  target_tags        = [local.standby_node_tag]

  log_config {
    metadata = "INCLUDE_ALL_METADATA"
  }
}
