# The trust zones.
#
# Thirteen zones, default deny between them, and only the paths somebody wrote
# down. The zone model is blueprint §46.1; this module is the part of it a
# network and an IAM policy can hold, and NOT-ENFORCED-HERE.md is the part they
# cannot — read that file before believing anything here is a complete control.
#
# The shape of the thing:
#
#   * a zone gets one subnet, one service account, one network tag, and a
#     deny-everything rule in each direction. That is the whole default. A zone
#     that is declared and given nothing else can reach nothing and be reached
#     by nothing, which is the correct posture for a zone whose paths have not
#     been argued through.
#   * an internal path exists only if `permitted_paths` names it, and only if
#     the pair and the mode appear in `local.sanctioned_paths` below. A caller
#     cannot invent a path this file does not sanction; changing what is
#     sanctioned is an edit to this file and therefore a review.
#   * external egress exists only if `external_egress` names it, and only for
#     the purposes `local.sanctioned_egress_purposes` gives that zone. Only
#     optimisation may name `ibm-quantum`, so IBM egress from anywhere else is
#     refused at plan time rather than caught in a NAT log afterwards.
#   * the internet reaches `public_ingress` zones and nothing else, from
#     Google's load-balancer ranges only.
#
# Wired from `infrastructure/terraform/main.tf` under ADR 0024. A Cloud Run
# workload attaches to its zone's subnet and carries its zone's network tag
# on its VPC interface, which is what makes every rule below bind it.
# NOT-ENFORCED-HERE.md is the part a network and an IAM policy still cannot
# hold, and it has not shrunk by being wired.

locals {
  # --- network assignment (GCP-009) ----------------------------------------
  #
  # Zones are assigned to one of three networks per environment: Reflex for
  # execution nodes, Fabric for control-plane and event-fabric workloads,
  # Service for all other zones. This module uses this mapping to place each
  # zone's subnet and firewall rules on the correct network.
  zone_network = {
    "public-edge"          = var.service_network_id
    "application-identity" = var.service_network_id
    "ingestion-discovery"  = coalesce(var.scout_network_id, var.service_network_id)
    "cognition"            = var.service_network_id
    "valuation"            = var.service_network_id
    "intelligence"         = var.service_network_id
    "optimisation"         = var.service_network_id
    "control-fabric"       = var.fabric_network_id
    "execution"            = var.reflex_network_id
    "ledger"               = var.service_network_id
    "wallet-read"          = var.service_network_id
    "treasury-write"       = var.service_network_id
    "management"           = var.service_network_id
  }

  # --- the zone model ------------------------------------------------------
  #
  # The thirteen names, in blueprint order. This list is the module's whole
  # vocabulary: a name outside it is refused by `var.zones`, and every other
  # map here is keyed by these names, so a typo becomes an undeclared zone
  # rather than a zone with no rules.
  zone_names = [
    "public-edge",
    "application-identity",
    "ingestion-discovery",
    "cognition",
    "valuation",
    "intelligence",
    "optimisation",
    "control-fabric",
    "execution",
    "ledger",
    "wallet-read",
    "treasury-write",
    "management",
  ]

  # A service account id is 6 to 30 characters, and two zone names are long
  # enough to overrun that once the prefix and the environment are on them.
  # Shortening happens here, once, rather than at each call site.
  zone_code = {
    "public-edge"          = "public-edge"
    "application-identity" = "app-identity"
    "ingestion-discovery"  = "ingestion"
    "cognition"            = "cognition"
    "valuation"            = "valuation"
    "intelligence"         = "intelligence"
    "optimisation"         = "optimisation"
    "control-fabric"       = "fabric"
    "execution"            = "execution"
    "ledger"               = "ledger"
    "wallet-read"          = "wallet-read"
    "treasury-write"       = "treasury"
    "management"           = "management"
  }

  # Every internal path the blueprint sanctions, and the modes each may carry.
  #
  # Read it as the adjacency list of §46.1. Absence is the point: there is no
  # `ledger->` key, because the ledger sends nothing outbound; there is no
  # `wallet-read->` key, because the read path talks to the outside world and
  # to nothing inside; and there is no key joining `wallet-read` and
  # `treasury-write` in either direction, which is what keeps the read path and
  # the signing path two boundaries rather than one with a wall drawn on it.
  core_paths = {
    "public-edge->application-identity"    = ["request"]
    "application-identity->ledger"         = ["read"]
    "application-identity->intelligence"   = ["intent"]
    "application-identity->treasury-write" = ["intent"]
    "ingestion-discovery->cognition"       = ["publish"]
    "cognition->ledger"                    = ["read"]
    "cognition->control-fabric"            = ["publish"]
    "valuation->ledger"                    = ["read"]
    "valuation->cognition"                 = ["read"]
    "intelligence->ledger"                 = ["read", "append"]
    "intelligence->control-fabric"         = ["publish"]
    "optimisation->ledger"                 = ["read"]
    "control-fabric->execution"            = ["publish"]
    "execution->control-fabric"            = ["publish"]
    "execution->ledger"                    = ["append"]
    "treasury-write->ledger"               = ["append"]
  }

  # Management reaches everything, audited. Generated rather than typed, so a
  # fourteenth zone cannot be added with management access silently missing —
  # break-glass that does not reach the thing on fire is not break-glass.
  management_paths = {
    for name in local.zone_names :
    "management->${name}" => ["audited"]
    if name != "management"
  }

  sanctioned_paths = merge(local.core_paths, local.management_paths)

  # External egress, exhaustively. A zone absent from this map may reach
  # nothing outside the VPC at all, and most zones are absent.
  #
  # `ibm-quantum` appears exactly once. That single occurrence is the whole of
  # "only optimisation may reach IBM": there is no other key it could be
  # declared under, and `var.external_egress` refuses a purpose its zone does
  # not hold.
  sanctioned_egress_purposes = {
    "ingestion-discovery" = ["information-source"]
    "execution"           = ["venue"]
    "wallet-read"         = ["venue-read", "chain", "custodian-read"]
    "treasury-write"      = ["custodian", "withdrawal-api"]
    "optimisation"        = ["ibm-quantum"]
    # The control-plane cluster (ADR 0036) lives in this zone, and its two
    # reconcilers read and write this repository: Argo CD clones it, Kargo
    # commits a promotion to it. GitHub's published ranges, on 443, and
    # nothing that moves money or data. The reversal condition ADR 0017 named
    # and ADR 0036 keeps is this list growing past source control.
    "management" = ["source-control"]
  }

  # The only zones a client may reach. Customer traffic terminates in front of
  # these two and nowhere else; a load balancer in front of a trading zone is
  # refused rather than reviewed, because the two kinds of traffic sharing one
  # front door is how a customer session ends up holding a trading route.
  client_reachable_zones = ["public-edge", "application-identity"]

  # The ranges Google's own load balancing and health checking originate from.
  # A backend reachable from anywhere else is reachable from the internet.
  load_balancer_ranges = ["35.191.0.0/16", "130.211.0.0/22"]

  # The tag every rule below targets, per zone. Exported: a rule targeting a
  # tag no instance carries is a rule that does nothing, and it does nothing
  # silently.
  zone_tag = {
    for name, _ in var.zones : name => "qip-${var.environment}-tz-${name}"
  }

  # The range each zone answers on, flattened out of `var.zones` so a path
  # rule naming a zone that was never declared falls back to a documentation
  # address instead of failing on an index — the precondition below is the
  # error the reader should see, not a lookup trace.
  zone_cidr = {
    for name, zone in var.zones : name => zone.subnet_cidr
  }

  # Which zones may use the NAT, derived from what was declared rather than
  # from a second list that can disagree with it.
  egress_zones = distinct([for entry in values(var.external_egress) : entry.zone])

  # One Cloud Router per network the egress zones sit on (R12-SEC-9064): the
  # scout zone, when it has a network of its own, gets its own router and so
  # its own NAT, apart from every other zone's. Keyed by a fixed literal, not
  # by network id, because a router's key must be known at plan and a network
  # created in the same apply has no id yet. Every other zone keeps the one
  # shared router, and its single-network precondition, exactly as before.
  egress_router_key = {
    for zone in local.egress_zones :
    zone => (zone == "ingestion-discovery" && var.scout_network_id != null) ? "scout" : "shared"
  }
  egress_router_keys = toset(values(local.egress_router_key))
  egress_zones_by_router = {
    for key in local.egress_router_keys :
    key => [for zone in local.egress_zones : zone if local.egress_router_key[zone] == key]
  }

  nat_zones = [
    for name in local.egress_zones : name
    if contains(keys(var.zones), name) && var.zones[name].region == var.region
  ]

  # Ledger access, split by the mode the path was declared with. Filtered to
  # declared zones so that an undeclared one produces the path rule's
  # precondition failure rather than an index error nobody can read.
  ledger_readers = distinct([
    for path in values(var.permitted_paths) : path.from
    if path.to == "ledger" && path.mode == "read" && contains(keys(var.zones), path.from)
  ])

  ledger_appenders = distinct([
    for path in values(var.permitted_paths) : path.from
    if path.to == "ledger" && path.mode == "append" && contains(keys(var.zones), path.from)
  ])
}

# --- the zones themselves ----------------------------------------------------

# One subnet per zone. Separate ranges rather than a shared one with rules
# drawn across it: a firewall rule can name a range, and a range that belongs
# to one zone is a range that cannot quietly acquire a second tenant.
resource "google_compute_subnetwork" "zone" {
  for_each = var.zones

  project = var.project_id
  name    = "qip-${var.environment}-tz-${each.key}"
  region  = each.value.region
  network = lookup(local.zone_network, each.key, var.service_network_id)

  ip_cidr_range = each.value.subnet_cidr

  # Google APIs without a public address, which is what makes the
  # no-external-address posture survivable rather than merely stated.
  private_ip_google_access = true

  # "What talked to what" is the question asked after an incident, and half a
  # percent is enough to answer it.
  log_config {
    aggregation_interval = "INTERVAL_5_SEC"
    flow_sampling        = 0.5
    metadata             = "INCLUDE_ALL_METADATA"
  }
}

# The identities in each zone, as pairs this module can key a grant on.
#
# Keyed by zone and position rather than by email, because the email of a
# Cloud Run identity is not known until it exists and a `for_each` key must
# be. The positions are stable for as long as the root lists the catalogue in
# one order, which it does by name.
locals {
  ledger_read_members = {
    for pair in flatten([
      for zone in local.ledger_readers : [
        for index, email in lookup(var.zone_identities, zone, []) : { key = "${zone}-${index}", email = email }
      ]
    ]) : pair.key => pair.email
  }

  # The zones' appenders, and the ledger's own writer beside them. The writer
  # is keyed `writer-<name>` so it can never collide with a zone's
  # `<zone>-<index>` key, and its key is known at plan even while its email is
  # not (the account is created in the same apply).
  ledger_append_members = merge(
    {
      for pair in flatten([
        for zone in local.ledger_appenders : [
          for index, email in lookup(var.zone_identities, zone, []) : { key = "${zone}-${index}", email = email }
        ]
      ]) : pair.key => pair.email
    },
    { for name, email in var.ledger_writers : "writer-${name}" => email },
  )
}

# --- default deny, in both directions ---------------------------------------

# Priority 65000 is below every allow this module writes and above Terraform's
# implied allow-all egress at 65535. Delete a path rule and the zone stops
# talking; delete this one and the zone talks to everything, which is why it is
# declared per zone rather than assumed from the platform default.
resource "google_compute_firewall" "deny_egress" {
  for_each = var.zones

  project = var.project_id
  name    = "qip-${var.environment}-tz-${each.key}-deny-egress"
  network = lookup(local.zone_network, each.key, var.service_network_id)

  direction = "EGRESS"
  priority  = 65000

  deny {
    protocol = "all"
  }

  destination_ranges = ["0.0.0.0/0"]
  target_tags        = [local.zone_tag[each.key]]

  log_config {
    metadata = "INCLUDE_ALL_METADATA"
  }
}

resource "google_compute_firewall" "deny_ingress" {
  for_each = var.zones

  project = var.project_id
  name    = "qip-${var.environment}-tz-${each.key}-deny-ingress"
  network = lookup(local.zone_network, each.key, var.service_network_id)

  direction = "INGRESS"
  priority  = 65000

  deny {
    protocol = "all"
  }

  source_ranges = ["0.0.0.0/0"]
  target_tags   = [local.zone_tag[each.key]]

  log_config {
    metadata = "INCLUDE_ALL_METADATA"
  }
}

# Google APIs, over the restricted VIP, from every zone.
#
# The one path that is not a zone decision: every workload reads Secret
# Manager for its mounted secrets and writes telemetry, and the egress proxy
# beside it reaches Cloud Storage, BigQuery and Vertex at the same four
# addresses. `modules/network`'s private zone resolves every Google API to
# this range, so a rule naming anything wider would be a route to nothing
# that resolves. Which *API* a zone may reach at that range is a VPC Service
# Controls question this configuration cannot answer — NOT-ENFORCED-HERE.md.
resource "google_compute_firewall" "google_apis" {
  for_each = var.zones

  project = var.project_id
  name    = "qip-${var.environment}-tz-${each.key}-google-apis"
  network = lookup(local.zone_network, each.key, var.service_network_id)

  direction = "EGRESS"
  priority  = 1000

  allow {
    protocol = "tcp"
    ports    = ["443"]
  }

  destination_ranges = [var.google_apis_range]
  target_tags        = [local.zone_tag[each.key]]

  # Every egress a zone is allowed is written down, not only every egress it
  # is refused: an allowed call is then a record rather than an inference from
  # the absence of a denial (R12-SEC-10013). Without this, a crawler zone's
  # calls to Google's APIs were the one class of its outbound traffic no log
  # held.
  log_config {
    metadata = "INCLUDE_ALL_METADATA"
  }
}

# --- the permitted paths ------------------------------------------------------

# A path is two rules: the source may leave for the destination's range, and
# the destination may be entered from the source's. Both, because the deny
# above is in both directions, and one without the other is a path that half
# exists — traffic that leaves and is dropped on arrival, diagnosed for a day.
#
# The preconditions are where the zone model stops being a comment. Each fires
# at plan time, before anything is created, and each names the declaration to
# change rather than the rule to widen.
resource "google_compute_firewall" "path_egress" {
  for_each = var.permitted_paths

  project = var.project_id
  name    = "qip-${var.environment}-tzp-${each.key}-out"
  network = lookup(local.zone_network, each.value.from, var.service_network_id)

  direction = "EGRESS"
  priority  = 1000

  allow {
    protocol = "tcp"
    ports    = [for port in each.value.ports : tostring(port)]
  }

  destination_ranges = [lookup(local.zone_cidr, each.value.to, "192.0.2.0/32")]
  target_tags        = [lookup(local.zone_tag, each.value.from, "qip-${var.environment}-tz-undeclared")]

  # Audited like every other egress rule of a zone (R12-SEC-10013).
  log_config {
    metadata = "INCLUDE_ALL_METADATA"
  }

  lifecycle {
    precondition {
      condition     = contains(keys(var.zones), each.value.from) && contains(keys(var.zones), each.value.to)
      error_message = "Path ${each.key} joins ${each.value.from} to ${each.value.to}, and at least one of those zones is not declared in var.zones. An undeclared zone is refused rather than created empty: a path to a zone that does not exist reads as a boundary and is a rule targeting nothing."
    }

    precondition {
      condition     = contains(keys(local.sanctioned_paths), "${each.value.from}->${each.value.to}")
      error_message = "Path ${each.key} joins ${each.value.from} to ${each.value.to}, which blueprint §46.1 does not sanction. Zone pairs with no declared path are denied. If this path is genuinely required, add it to local.sanctioned_paths in this module with the argument for it — that edit is the review."
    }

    precondition {
      condition     = contains(lookup(local.sanctioned_paths, "${each.value.from}->${each.value.to}", []), each.value.mode)
      error_message = "Path ${each.key} is declared ${each.value.mode}, but ${each.value.from} to ${each.value.to} carries ${join(" or ", lookup(local.sanctioned_paths, "${each.value.from}->${each.value.to}", []))}. The mode is not decoration: it decides the ledger and fabric grants below."
    }
  }
}

resource "google_compute_firewall" "path_ingress" {
  for_each = var.permitted_paths

  project = var.project_id
  name    = "qip-${var.environment}-tzp-${each.key}-in"
  network = lookup(local.zone_network, each.value.to, var.service_network_id)

  direction = "INGRESS"
  priority  = 1000

  allow {
    protocol = "tcp"
    ports    = [for port in each.value.ports : tostring(port)]
  }

  source_ranges = [lookup(local.zone_cidr, each.value.from, "192.0.2.0/32")]
  target_tags   = [lookup(local.zone_tag, each.value.to, "qip-${var.environment}-tz-undeclared")]

  log_config {
    metadata = "INCLUDE_ALL_METADATA"
  }
}

# --- what reaches the outside world ------------------------------------------

# One rule per allowlist entry, named after the entry. A single rule listing
# every destination and every port would permit each port to each address —
# a cross product nobody asked for and nobody would notice, which is the same
# mistake the edge-cell module avoids one venue at a time.
resource "google_compute_firewall" "external_egress" {
  for_each = var.external_egress

  project = var.project_id
  name    = "qip-${var.environment}-tzx-${each.key}"
  network = lookup(local.zone_network, each.value.zone, var.service_network_id)

  direction = "EGRESS"
  priority  = 1000

  allow {
    protocol = "tcp"
    ports    = [tostring(each.value.port)]
  }

  destination_ranges = [each.value.cidr]
  target_tags        = [lookup(local.zone_tag, each.value.zone, "qip-${var.environment}-tz-undeclared")]

  log_config {
    metadata = "INCLUDE_ALL_METADATA"
  }

  lifecycle {
    precondition {
      condition     = contains(keys(var.zones), each.value.zone)
      error_message = "Egress entry ${each.key} is declared for zone ${each.value.zone}, which is not in var.zones. Declare the zone or delete the entry; an allowlist entry for a zone that does not exist is an allowlist that grows without anything to grant."
    }

    precondition {
      condition     = contains(lookup(local.sanctioned_egress_purposes, each.value.zone, []), each.value.purpose)
      error_message = "Egress entry ${each.key} gives ${each.value.zone} a ${each.value.purpose} destination. That zone may reach ${join(", ", lookup(local.sanctioned_egress_purposes, each.value.zone, ["nothing outside the VPC"]))}. Only optimisation reaches IBM; ingestion reaches sources and nothing that moves money; everything else reaches nothing."
    }
  }
}

# The internet's only door, and it opens on two zones.
#
# Source ranges are Google's load balancer and health checker, never the whole
# internet: a backend reachable from anywhere is a backend the load balancer's
# policies are optional in front of.
resource "google_compute_firewall" "public_ingress" {
  for_each = var.public_ingress

  project = var.project_id
  name    = "qip-${var.environment}-tzi-${each.key}"
  network = lookup(local.zone_network, each.value.zone, var.service_network_id)

  direction = "INGRESS"
  priority  = 1000

  allow {
    protocol = "tcp"
    ports    = [tostring(each.value.port)]
  }

  source_ranges = local.load_balancer_ranges
  target_tags   = [lookup(local.zone_tag, each.value.zone, "qip-${var.environment}-tz-undeclared")]

  log_config {
    metadata = "INCLUDE_ALL_METADATA"
  }

  lifecycle {
    precondition {
      condition     = contains(keys(var.zones), each.value.zone)
      error_message = "Public ingress ${each.key} names zone ${each.value.zone}, which is not declared in var.zones."
    }

    precondition {
      condition     = contains(local.client_reachable_zones, each.value.zone)
      error_message = "Public ingress ${each.key} would put a load balancer in front of ${each.value.zone}. A client reaches the public edge, the static shell and the authenticated application APIs — never Spanner, Pub/Sub, an execution node, a venue, IBM, custody or signing material. Customer traffic and trading traffic share no load balancer, so this is refused rather than scoped."
    }
  }
}

# --- controlled egress --------------------------------------------------------

# The NAT the allowlisted destinations are reached through, listing only the
# zones that declared an allowlist entry. A zone absent from this list has no
# translation and therefore no route out at all — which is a second, separate
# statement from the firewall rules above, and the one that still holds if a
# rule is widened by hand.
#
# Counted on `egress_zones` — every zone that declared an allowlist entry —
# rather than on `nat_zones`, which is that list narrowed to this region. The
# difference is the whole of the precondition below, and counting on the
# narrowed list made that precondition unable to fire in the one case it was
# written for. A single zone declaring egress from another region empties
# `nat_zones`, `count` goes to zero, the resource is never planned, and a
# precondition on a resource that does not exist is never evaluated: the zone
# would have got its egress firewall rules, no translation at all, and the
# error message explaining exactly that would never have been printed. It
# fired when a second, in-region zone happened to be declared beside it and
# not otherwise — a control that works only when it is not the only thing
# needed. Found by the first plan ever run against this module.
resource "google_compute_router" "egress" {
  for_each = local.egress_router_keys

  project = var.project_id
  name    = each.key == "scout" ? "qip-${var.environment}-tz-router-scout" : "qip-${var.environment}-tz-router"
  region  = var.region
  # The network the egress zones' subnets are on, read from the same map
  # that places them. This read `var.network_id`, deprecated and defaulting
  # to "", so the first apply into algorik-qip-dev (2026-10-11) was refused
  # with "Required field 'resource.network' not specified". A router can NAT
  # only subnets on its own network, hence the precondition.
  network = local.zone_network[local.egress_zones_by_router[each.key][0]]

  lifecycle {
    precondition {
      condition     = length(distinct([for zone in local.egress_zones_by_router[each.key] : local.zone_network[zone]])) == 1
      error_message = "The zones declaring external egress (${join(", ", local.egress_zones_by_router[each.key])}) are on more than one network, and a Cloud Router NATs only subnets on its own network. Split the egress across one router per network rather than letting a zone fall silently outside the NAT."
    }
  }
}

# A fixed outbound address, because a counterparty that allow-lists us can only
# allow-list an address that stays put. AUTO_ONLY lets Google pick and replace
# addresses as the gateway scales, so a venue or data vendor that pinned one
# would silently lose us (SEC-013). MANUAL_ONLY with reserved addresses is the
# only allocation that makes the egress address a fact the desk can hand over.
# One address and one gateway per egress zone, never one shared pair.
#
# The failure this prevents: the crawler zone and the venue zone translating
# to one address. A counterparty allow-listing the address it saw from a venue
# session would be allow-listing every source the crawlers visit, and a NAT log
# line (or a source ban) could not be attributed to the zone that caused it.
# One reservation per zone makes the outbound address an identity of that zone
# alone (R12-SEC-9064, owner decision 36: scouts get network and egress
# identity now, their own project with the second region).
resource "google_compute_address" "nat" {
  for_each = toset(local.egress_zones)

  project      = var.project_id
  name         = "qip-${var.environment}-tz-nat-ip-${each.key}"
  region       = var.region
  address_type = "EXTERNAL"
}

resource "google_compute_router_nat" "egress" {
  for_each = toset(local.egress_zones)

  project = var.project_id
  name    = "qip-${var.environment}-tz-nat-${each.key}"
  router  = google_compute_router.egress[local.egress_router_key[each.key]].name
  region  = var.region

  nat_ip_allocate_option = "MANUAL_ONLY"
  nat_ips                = [google_compute_address.nat[each.key].self_link]

  # Never ALL_SUBNETWORKS_ALL_IP_RANGES. That option is how a zone created
  # later acquires internet egress by existing, and the zone created later is
  # the one whose paths nobody argued through. Each gateway lists exactly one
  # zone's subnet, so no two zones can share a translation.
  source_subnetwork_ip_ranges_to_nat = "LIST_OF_SUBNETWORKS"

  dynamic "subnetwork" {
    for_each = contains(local.nat_zones, each.key) ? [each.key] : []
    content {
      name                    = google_compute_subnetwork.zone[subnetwork.value].id
      source_ip_ranges_to_nat = ["PRIMARY_IP_RANGE"]
    }
  }

  log_config {
    enable = true
    filter = "ALL"
  }

  lifecycle {
    precondition {
      condition     = contains(local.nat_zones, each.key)
      error_message = "The zone ${each.key} declares external egress but is not in ${var.region}, and a Cloud NAT is regional. Give that region its own instance of this module rather than moving the zone: a zone NAT'd through another region's router is a zone whose egress leaves from an address the venue allowlist has never seen."
    }
  }
}

# --- the ledger ---------------------------------------------------------------

# Read and append are different grants because they are different paths in
# §46.1, and the module reads the mode off the declaration rather than asking
# for a second list that can disagree with it.
#
# Honesty about the append side: Spanner has no append-only role. A zone
# declared `append` gets `databaseUser`, which can also update and delete.
# Append-only is held by the schema and by the application, not by this
# binding — see NOT-ENFORCED-HERE.md rather than reading the mode as a control.
resource "google_spanner_database_iam_member" "ledger_read" {
  for_each = var.ledger_database == null ? {} : local.ledger_read_members

  project  = var.project_id
  instance = var.ledger_database.instance
  database = var.ledger_database.database
  role     = "roles/spanner.databaseReader"
  member   = "serviceAccount:${each.value}"
}

resource "google_spanner_database_iam_member" "ledger_append" {
  for_each = var.ledger_database == null ? {} : local.ledger_append_members

  project  = var.project_id
  instance = var.ledger_database.instance
  database = var.ledger_database.database
  role     = "roles/spanner.databaseUser"
  member   = "serviceAccount:${each.value}"
}

# --- the control fabric -------------------------------------------------------

# No IAM here, on purpose. This section held two Pub/Sub topic bindings —
# publisher for a zone with a `publish` path to `control-fabric`, attach for
# the zone it published to — behind a `control_fabric_topic` variable the
# root could only ever set to null. They were inert, and inert is not
# harmless: they read as though §46.1's control fabric were Pub/Sub, which
# §1.1 contradicts — the platform's messaging semantics are the Rust Fabric's
# (ADR 0100) and Pub/Sub carries no internal messaging here — and a reviewer
# who took them for a capability would go looking for a topic no ADR asks
# for. Both were `for_each` over an empty map in every environment, so
# removing them removes nothing from any state. The zone, its subnet and its
# firewall paths stay: a `publish` path between zones is a network fact the
# Fabric's own traffic uses. What the Fabric's identities may do belongs to
# the module that runs it (`modules/event-fabric-broker`).
