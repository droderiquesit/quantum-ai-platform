# The scout VPC, planned (R12-SEC-9064, decision 33.391).
#
# Paired: off by default it plans no network and exports null; on, it plans
# one network of its own with deny-all ingress, the private Google APIs zone
# and the baseline policy association, and it plans no peering, route or VPN
# beside it. Mocked provider, `command = plan`: nothing is created.

mock_provider "google" {}

variables {
  project_id  = "network-plan-harness"
  region      = "us-east4"
  environment = "dev"
  labels      = {}
}

run "the_scout_vpc_is_off_by_default_and_exports_null" {
  command = plan

  assert {
    condition     = length(google_compute_network.scout_vpc) == 0 && length(google_compute_firewall.scout_vpc_deny_ingress) == 0 && length(google_dns_managed_zone.scout_googleapis) == 0
    error_message = "A scout VPC, its firewall or its DNS zone was planned with scout_vpc_enabled unset."
  }

  assert {
    condition     = output.scout_vpc_id == null && output.scout_vpc_name == null
    error_message = "The scout VPC outputs are not null while it is off."
  }

  assert {
    condition     = length(google_compute_network_firewall_policy_association.baseline_scout) == 0
    error_message = "The baseline policy is associated with a scout VPC that does not exist."
  }
}

run "an_enabled_scout_vpc_is_its_own_network_with_deny_ingress_and_private_google_apis" {
  command = plan

  variables {
    scout_vpc_enabled = true
  }

  assert {
    condition     = google_compute_network.scout_vpc[0].name == "qip-dev-scout" && google_compute_network.scout_vpc[0].auto_create_subnetworks == false && google_compute_network.scout_vpc[0].routing_mode == "REGIONAL"
    error_message = "The scout VPC is not a separate, regional, manual-subnet network named for the scout."
  }

  assert {
    condition     = google_compute_firewall.scout_vpc_deny_ingress[0].direction == "INGRESS" && google_compute_firewall.scout_vpc_deny_ingress[0].priority == 65534
    error_message = "The scout VPC has no deny-all ingress at priority 65534."
  }

  assert {
    condition     = google_dns_managed_zone.scout_googleapis[0].visibility == "private" && contains(google_dns_record_set.scout_restricted_vip[0].rrdatas, "199.36.153.4") && contains(google_dns_record_set.scout_googleapis_wildcard[0].rrdatas, "restricted.googleapis.com.")
    error_message = "The scout VPC does not resolve Google APIs privately to the restricted VIP."
  }

  assert {
    condition     = length(google_compute_network_firewall_policy_association.baseline_scout) == 1
    error_message = "The baseline firewall policy is not associated with the scout VPC."
  }
}
