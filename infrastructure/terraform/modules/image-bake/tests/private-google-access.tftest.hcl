# R12-GCP-8060: the bake's builder reaches Google APIs privately and reaches
# nothing else.
#
# The builder has no external address and no NAT. Its payload is in Cloud
# Storage and its logs go to Cloud Logging, so Private Google Access on its
# subnet is its whole route to both, and the one egress rule it holds admits
# the restricted VIP alone. Nothing asserted either: the trust zones' and the
# console's subnets were under test and this one, which every execution
# node's boot image is baked on, was held by a comment. With the flag off the
# bake fails; with the allow rule widened it succeeds and a provisioning
# script can fetch from anywhere.
#
# A plan against a mocked provider: no credential, no project, nothing
# created.

mock_provider "google" {}

variables {
  project_id  = "bake-test-harness"
  environment = "dev"
  region      = "us-east4"
  network_id  = "projects/bake-test-harness/global/networks/qip-dev-engineering"
  subnet_cidr = "10.0.37.0/28"
}

run "the_builder_subnet_has_private_google_access_and_its_one_allow_is_the_restricted_vip" {
  command = plan

  assert {
    condition     = google_compute_subnetwork.builder.private_ip_google_access == true
    error_message = "The builder's subnet must set private_ip_google_access: the machine has no external address, so this is its only route to the staged payload."
  }

  assert {
    condition     = google_compute_subnetwork.builder.ip_cidr_range == "10.0.37.0/28"
    error_message = "Premise: the subnet under test is the one this run declared."
  }

  # The allow rule names the restricted VIP and only it, on 443.
  assert {
    condition     = tolist(google_compute_firewall.builder_google_apis.destination_ranges) == tolist(["199.36.153.4/30"]) && google_compute_firewall.builder_google_apis.direction == "EGRESS"
    error_message = "The builder's Google-API egress rule must admit exactly the restricted VIP, 199.36.153.4/30."
  }

  assert {
    condition     = length(google_compute_firewall.builder_google_apis.allow) == 1 && alltrue([for rule in google_compute_firewall.builder_google_apis.allow : rule.protocol == "tcp" && tolist(rule.ports) == tolist(["443"])])
    error_message = "The builder's Google-API egress rule must allow TCP 443 and nothing else."
  }

  # And everything else out is denied at a lower priority than the allow.
  assert {
    condition     = tolist(google_compute_firewall.builder_deny_egress.destination_ranges) == tolist(["0.0.0.0/0"]) && length(google_compute_firewall.builder_deny_egress.deny) == 1 && google_compute_firewall.builder_deny_egress.priority > google_compute_firewall.builder_google_apis.priority
    error_message = "The builder must deny all other egress, at a priority below the one allow."
  }
}

# The builder's range is one throwaway machine's. A range wide enough to
# collide with a trust zone's is refused before anything is planned. Fails if
# the prefix bound on subnet_cidr is deleted.
run "a_builder_range_wider_than_a_slash_24_is_refused" {
  command = plan

  variables {
    subnet_cidr = "10.0.0.0/16"
  }

  expect_failures = [var.subnet_cidr]
}
