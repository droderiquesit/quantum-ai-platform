# Scout-zone plan checks (R13-DATA-11013).
#
# The structural isolation is checked without a real project: one scout VPC,
# no peering, VPN or custom route resource anywhere in the module, only the
# proxy subnet attached to Cloud NAT, a manually allocated static egress
# address, egress denied by default and admitted one named source at a time,
# and a logging sink for the fetch audit record.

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
    condition     = google_compute_firewall.scout_deny_egress.direction == "EGRESS" && google_compute_firewall.scout_deny_egress.priority == 65534 && google_compute_firewall.scout_deny_egress.target_tags == null
    error_message = "The scout network needs a default-deny egress rule over every instance in it."
  }

  assert {
    condition     = length(google_compute_firewall.policy_proxy_egress) == 0
    error_message = "A zone given no source has a rule that lets the proxy out."
  }

  assert {
    condition     = google_logging_project_bucket_config.fetch_audit.retention_days == 30 && google_logging_project_bucket_config.fetch_audit.location == "us-east4"
    error_message = "The fetch audit record needs a stated retention in the zone's own region."
  }
}

run "a_named_source_is_the_only_thing_the_proxy_may_reach" {
  command = plan

  variables {
    source_egress = {
      "sec-edgar" = { cidr = "192.0.2.0/24", port = 443, note = "A documentation range standing for a published one." }
    }
  }

  assert {
    condition     = length(google_compute_firewall.policy_proxy_egress) == 1
    error_message = "One source did not make one rule."
  }

  assert {
    condition     = google_compute_firewall.policy_proxy_egress["sec-edgar"].destination_ranges == toset(["192.0.2.0/24"]) && google_compute_firewall.policy_proxy_egress["sec-edgar"].direction == "EGRESS" && google_compute_firewall.policy_proxy_egress["sec-edgar"].priority < google_compute_firewall.scout_deny_egress.priority
    error_message = "The rule for a named source does not admit exactly that source above the deny."
  }
}

run "the_whole_internet_is_not_a_source" {
  command = plan

  variables {
    source_egress = {
      "everything" = { cidr = "0.0.0.0/0", port = 443, note = "Every destination there is." }
    }
  }

  expect_failures = [var.source_egress]
}

run "a_range_broader_than_a_24_is_not_a_source" {
  command = plan

  variables {
    source_egress = {
      "too-wide" = { cidr = "192.0.0.0/16", port = 443, note = "Chosen for convenience." }
    }
  }

  expect_failures = [var.source_egress]
}

run "a_source_nobody_can_trace_is_refused" {
  command = plan

  variables {
    source_egress = {
      "untraced" = { cidr = "192.0.2.0/24", port = 443, note = " " }
    }
  }

  expect_failures = [var.source_egress]
}

run "an_unbounded_audit_retention_is_refused" {
  command = plan

  variables {
    fetch_audit_retention_days = 0
  }

  expect_failures = [var.fetch_audit_retention_days]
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
