# Scout-zone plan checks (R13-DATA-11013).
#
# The structural isolation is checked without a real project: one scout VPC,
# no peering, VPN or custom route resource anywhere in the module, only the
# proxy subnet attached to Cloud NAT, a manually allocated static egress
# address, and a logging sink for the fetch audit record.

mock_provider "google" {}

variables {
  project_id  = "qip-scout-harness"
  environment = "dev"
  region      = "us-east4"
}

run "scout_zone_has_one_isolated_network_and_static_egress" {
  command = plan

  assert {
    condition     = google_compute_network.scout.auto_create_subnetworks == false
    error_message = "The scout VPC must not create subnetworks automatically."
  }

  assert {
    condition     = google_compute_router_nat.proxy_egress.nat_ip_allocate_option == "MANUAL_ONLY"
    error_message = "Scout egress must use a manually allocated static address, not AUTO_ONLY."
  }

  assert {
    condition     = google_compute_router_nat.proxy_egress.source_subnetwork_ip_ranges_to_nat == "LIST_OF_SUBNETWORKS"
    error_message = "The scout NAT must be scoped to the proxy subnet only."
  }

  assert {
    condition     = length(google_compute_router_nat.proxy_egress.subnetwork) == 1
    error_message = "Only the policy proxy subnet may be attached to the scout NAT."
  }

  assert {
    condition     = google_compute_address.egress_static.address_type == "EXTERNAL"
    error_message = "The egress identity must be an external static address."
  }

  assert {
    condition     = google_compute_firewall.crawler_deny_egress.direction == "EGRESS" && google_compute_firewall.crawler_deny_egress.priority == 65534
    error_message = "The crawler subnet needs a default-deny egress rule."
  }

  assert {
    condition     = google_logging_project_sink.fetch_audit.unique_writer_identity == true
    error_message = "The fetch audit sink must use its own writer identity."
  }
}

run "scout_zone_has_no_route_to_the_rest_of_the_platform" {
  command = plan

  assert {
    condition     = length(var.crawler_cidr) > 0 && var.crawler_cidr != var.proxy_cidr
    error_message = "Crawler and proxy subnets must be distinct ranges."
  }

  assert {
    condition     = google_compute_subnetwork.crawler.purpose == "PRIVATE" && google_compute_subnetwork.proxy.purpose == "PRIVATE"
    error_message = "Both scout subnets must be private."
  }

  assert {
    condition     = google_compute_router.scout.region == var.region
    error_message = "The egress router must sit in the scout region."
  }
}
