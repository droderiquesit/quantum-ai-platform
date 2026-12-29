# The isolated Scout Zone (ADR 0762, blueprint §35.2).
#
# The worldwide crawler fleet runs in its own VPC. This module creates that VPC
# with no peering, no VPN tunnel, no custom route and no Network Connectivity
# spoke to the reflex fabric or to any service network. Egress is denied to
# everything in it by default. A crawler may reach the policy proxy listener on
# port 3128 and nothing else; the proxy may reach the sources `source_egress`
# names and nothing else. The proxy subnet is the single subnet attached to
# Cloud NAT, and that NAT uses one reserved external address, so every fetch
# leaves through the proxy with one static egress identity.
#
# An audit record of every fetch comes from VPC flow logs on both subnets and
# a project logging sink that routes the crawler's flow records to a Cloud
# Logging bucket with a stated retention. Nothing in this module enables a live
# trading path; it carries research ingestion egress only.
#
# No service account is declared. Nothing runs in this zone yet, and an
# identity with nothing running as it is a standing grant waiting for a use;
# the crawler fleet and the proxy each bring their own when they are built.

locals {
  name = "${var.name_prefix}-${var.environment}"
  labels = merge(var.labels, {
    zone       = "scout"
    managed_by = "terraform"
  })
}

# --- the scout network --------------------------------------------------------

resource "google_compute_network" "scout" {
  project = var.project_id
  name    = "${local.name}-scout"

  auto_create_subnetworks = false
  routing_mode            = "REGIONAL"

  description = "Isolated Scout Zone VPC for the worldwide crawler fleet; no peering, VPN or custom route to reflex or service networks."
}

resource "google_compute_subnetwork" "crawler" {
  project = var.project_id
  name    = "${local.name}-crawler"
  region  = var.region
  network = google_compute_network.scout.id

  ip_cidr_range            = var.crawler_cidr
  private_ip_google_access = true
  purpose                  = "PRIVATE"

  description = "Crawler fleet subnet. Egress is forced through the policy proxy; there is no direct internet route."

  log_config {
    aggregation_interval = "INTERVAL_5_SEC"
    flow_sampling        = 1.0
    metadata             = "INCLUDE_ALL_METADATA"
  }
}

resource "google_compute_subnetwork" "proxy" {
  project = var.project_id
  name    = "${local.name}-proxy"
  region  = var.region
  network = google_compute_network.scout.id

  ip_cidr_range            = var.proxy_cidr
  private_ip_google_access = true
  purpose                  = "PRIVATE"

  description = "Policy proxy subnet. The only subnet with a Cloud NAT path, through the reserved static egress address."

  log_config {
    aggregation_interval = "INTERVAL_5_SEC"
    flow_sampling        = 1.0
    metadata             = "INCLUDE_ALL_METADATA"
  }
}

# --- the static egress identity -----------------------------------------------

resource "google_compute_address" "egress_static" {
  project      = var.project_id
  name         = "${local.name}-egress-ip"
  region       = var.region
  address_type = "EXTERNAL"
  description  = "Reserved static egress address presented by every scout fetch; AUTO_ONLY would let the address change."
  labels       = local.labels
}

# --- policy-controlled egress -------------------------------------------------

resource "google_compute_router" "scout" {
  project = var.project_id
  name    = "${local.name}-egress-router"
  region  = var.region
  network = google_compute_network.scout.id

  description = "Router for the scout VPC egress boundary."
}

resource "google_compute_router_nat" "proxy_egress" {
  project = var.project_id
  name    = "${local.name}-proxy-nat"
  router  = google_compute_router.scout.name
  region  = var.region

  nat_ip_allocate_option = "MANUAL_ONLY"
  nat_ips                = [google_compute_address.egress_static.self_link]

  # The proxy subnet only. Listing the crawler subnet here would give the fleet
  # a direct internet path and bypass the policy proxy.
  source_subnetwork_ip_ranges_to_nat = "LIST_OF_SUBNETWORKS"

  subnetwork {
    name                    = google_compute_subnetwork.proxy.id
    source_ip_ranges_to_nat = ["ALL_IP_RANGES"]
  }

  log_config {
    enable = true
    filter = "ALL"
  }
}

# --- firewall: deny by default, both directions -------------------------------

resource "google_compute_firewall" "scout_deny_ingress" {
  project = var.project_id
  name    = "${local.name}-scout-deny-ingress"
  network = google_compute_network.scout.id

  direction = "INGRESS"
  priority  = 65534

  deny {
    protocol = "all"
  }

  source_ranges = ["0.0.0.0/0"]

  log_config {
    metadata = "INCLUDE_ALL_METADATA"
  }
}

# The whole network, not one tag: Google's implied rule allows every egress, so
# a deny that named only the crawler would leave the proxy, and any instance
# somebody forgot to tag, free to reach anything.
resource "google_compute_firewall" "scout_deny_egress" {
  project = var.project_id
  name    = "${local.name}-scout-deny-egress"
  network = google_compute_network.scout.id

  direction = "EGRESS"
  priority  = 65534

  deny {
    protocol = "all"
  }

  destination_ranges = ["0.0.0.0/0"]

  log_config {
    metadata = "INCLUDE_ALL_METADATA"
  }
}

resource "google_compute_firewall" "crawler_to_policy_proxy" {
  project = var.project_id
  name    = "${local.name}-crawler-to-proxy"
  network = google_compute_network.scout.id

  direction = "EGRESS"
  priority  = 1000

  allow {
    protocol = "tcp"
    ports    = ["3128"]
  }

  destination_ranges = [var.proxy_cidr]
  target_tags        = ["${local.name}-crawler"]

  log_config {
    metadata = "INCLUDE_ALL_METADATA"
  }
}

resource "google_compute_firewall" "policy_proxy_ingress" {
  project = var.project_id
  name    = "${local.name}-proxy-ingress"
  network = google_compute_network.scout.id

  direction = "INGRESS"
  priority  = 1000

  allow {
    protocol = "tcp"
    ports    = ["3128"]
  }

  source_ranges = [var.crawler_cidr]
  target_tags   = ["${local.name}-egress-proxy"]

  log_config {
    metadata = "INCLUDE_ALL_METADATA"
  }
}

# One rule per source, and no rule where no source is named: a zone nobody has
# given a source to reaches nothing. The whole internet is not an entry, for the
# same reason `modules/trust-zones` refuses it: it would undo the deny above in
# one line that looks like the others.
resource "google_compute_firewall" "policy_proxy_egress" {
  for_each = var.source_egress

  project = var.project_id
  name    = "${local.name}-proxy-to-${each.key}"
  network = google_compute_network.scout.id

  direction = "EGRESS"
  priority  = 1000

  allow {
    protocol = "tcp"
    ports    = [tostring(each.value.port)]
  }

  destination_ranges = [each.value.cidr]
  target_tags        = ["${local.name}-egress-proxy"]

  description = each.value.note

  log_config {
    metadata = "INCLUDE_ALL_METADATA"
  }
}

# --- audit record of every fetch ----------------------------------------------

# A Cloud Logging bucket and not a Cloud Storage one: every sink in this tree
# routes to Cloud Logging (OBS-020), and a second store of the same records
# would be a second thing to key, retain and purge. In the zone's own region,
# never `global`, and with the region in the id because a deleted log bucket
# keeps its id for seven days.
resource "google_logging_project_bucket_config" "fetch_audit" {
  project        = var.project_id
  location       = var.region
  bucket_id      = "${local.name}-fetch-audit-${var.region}"
  retention_days = var.fetch_audit_retention_days
  description    = "Every scout-zone fetch as a flow record, kept for ${var.fetch_audit_retention_days} days."
}

resource "google_logging_project_sink" "fetch_audit" {
  project = var.project_id
  name    = "${local.name}-fetch-audit"

  destination = "logging.googleapis.com/${google_logging_project_bucket_config.fetch_audit.id}"
  filter      = "resource.type=\"gce_subnetwork\" AND resource.labels.subnetwork_name=\"${google_compute_subnetwork.crawler.name}\""
  description = "Routes every scout-zone crawler subnet flow record to the fetch audit bucket."

  # The bucket is in this project, so the sink needs no identity of its own and
  # no grant on it.
  unique_writer_identity = false
}
