# The isolated Scout Zone (ADR 0762, blueprint §35.2).
#
# The worldwide crawler fleet runs in its own VPC. This module creates that VPC
# with no peering, no VPN tunnel, no custom route and no Network Connectivity
# spoke to the reflex fabric or to any service network. The crawler subnet has
# no internet path of its own: its default-deny egress rule permits only the
# policy proxy listener on port 3128. The proxy subnet is the single subnet
# attached to Cloud NAT, and that NAT uses one reserved external address, so
# every fetch leaves through the proxy with one static egress identity.
#
# An audit record of every fetch comes from VPC flow logs on both subnets and
# a project logging sink that writes the flow records to a retention-bounded
# audit bucket. Nothing in this module enables a live trading path; it carries
# research ingestion egress only.

locals {
  name         = "${var.name_prefix}-${var.environment}"
  audit_bucket = coalesce(var.audit_bucket_name, "${local.name}-fetch-audit-${var.project_id}")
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
    flow_sampler         = "INCLUDE_ALL_METADATA"
    metadata             = "INCLUDE_ALL_METADATA"
    metadata_fields      = []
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
    flow_sampler         = "INCLUDE_ALL_METADATA"
    metadata             = "INCLUDE_ALL_METADATA"
    metadata_fields      = []
  }
}

# --- static identities --------------------------------------------------------

resource "google_service_account" "crawler" {
  project      = var.project_id
  account_id   = "qip-crawler-${var.environment}"
  display_name = "qip crawler fleet ${var.environment}"
  description  = "The crawler fleet identity inside the scout zone. Federated, never keyed."
}

resource "google_service_account" "egress_proxy" {
  project      = var.project_id
  account_id   = "qip-egress-${var.environment}"
  display_name = "qip scout egress proxy ${var.environment}"
  description  = "The policy proxy identity. Egress leaves only from the proxy subnet through one reserved address."
}

resource "google_compute_address" "egress_static" {
  project      = var.project_id
  name         = "${local.name}-egress-ip"
  region       = var.region
  address_type = "EXTERNAL"
  description  = "Reserved static egress address presented by every scout fetch; AUTO_ONLY would let the address change."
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

# --- firewall: deny by default, proxy-only egress -----------------------------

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

resource "google_compute_firewall" "crawler_deny_egress" {
  project = var.project_id
  name    = "${local.name}-crawler-deny-egress"
  network = google_compute_network.scout.id

  direction = "EGRESS"
  priority  = 65534

  deny {
    protocol = "all"
  }

  destination_ranges = ["0.0.0.0/0"]
  target_tags        = ["${local.name}-crawler"]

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

resource "google_compute_firewall" "policy_proxy_egress" {
  project = var.project_id
  name    = "${local.name}-proxy-egress"
  network = google_compute_network.scout.id

  direction = "EGRESS"
  priority  = 1000

  allow {
    protocol = "tcp"
    ports    = ["80", "443"]
  }

  destination_ranges = ["0.0.0.0/0"]
  target_tags        = ["${local.name}-egress-proxy"]

  log_config {
    metadata = "INCLUDE_ALL_METADATA"
  }
}

# --- audit record of every fetch ----------------------------------------------

resource "google_storage_bucket" "fetch_audit" {
  project  = var.project_id
  name     = local.audit_bucket
  location = var.region

  uniform_bucket_level_access = true
  storage_class               = "STANDARD"

  retention_policy {
    is_locked        = false
    retention_period = 2592000
  }

  versioning {
    enabled = true
  }

  labels = local.labels
}

resource "google_logging_project_sink" "fetch_audit" {
  project = var.project_id
  name    = "${local.name}-fetch-audit"

  destination           = "storage.googleapis.com/${google_storage_bucket.fetch_audit.name}"
  unique_writer_identity = true

  filter      = "resource.type=\"gce_subnetwork\" AND resource.labels.subnetwork_name=\"${google_compute_subnetwork.crawler.name}\""
  description = "Writes every scout-zone crawler subnet flow record to the fetch audit bucket."
}

resource "google_storage_bucket_iam_member" "fetch_audit_writer" {
  bucket = google_storage_bucket.fetch_audit.name
  role   = "roles/storage.objectCreator"
  member = google_logging_project_sink.fetch_audit.writer_identity
}
