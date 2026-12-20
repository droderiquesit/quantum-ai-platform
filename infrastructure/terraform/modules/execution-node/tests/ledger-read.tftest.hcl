# Decisions 33.517, 33.518 and 33.523: the node's own read of the ledger needs a
# network path. The node's egress is denied beyond what is listed, and the
# trust-zone grant alone opens no port, so without this rule `qip-edge-node
# ledger-read` times out on a deployed node. The rule is one destination address
# as a /32, the ledger's port, this node's tag, and nothing while the address is null.
#
# Mutations: delete the resource (the admitted run fails); widen the destination to
# the address's /24 (the /32 assertion fails); drop the target tag (the tag
# assertion fails); make the count unconditional (the null run fails); drop the
# validation (the range and the public address are admitted).

mock_provider "google" {}

variables {
  project_id            = "deployment-plan-harness"
  environment           = "stage"
  node_id               = "harness"
  region                = "us-east4"
  zone                  = "us-east4-a"
  network_id            = "projects/deployment-plan-harness/global/networks/harness"
  subnet_cidr           = "10.0.48.0/24"
  boot_image            = "projects/deployment-plan-harness/global/images/qip-node-harness"
  venues                = { "sim" = { cidr = "192.0.2.0/24", port = 443 } }
  egress_endpoints      = { "gcp" = "http://127.0.0.1:9105" }
  trust_bundle_path     = "/etc/qip/trust/harness.json"
  google_tls_roots_path = "/etc/qip/trust/google-roots.pem"
  workload_certificates = {
    ca_pool              = "projects/harness-project/locations/us-east4/caPools/qip-harness-internal"
    certificate_template = "projects/harness-project/locations/us-east4/certificateTemplates/qip-harness-workload"
    lifetime_secs        = 86400
    trust_roots_pem      = "-----BEGIN CERTIFICATE-----\nMIIB\n-----END CERTIFICATE-----\n"
  }
  region_allocation = "0.25"
  egress_bootstrap  = "static_resources:\n${join("\n", [for i in range(60) : "  # bootstrap line ${i} keeps this fixture past the one-kilobyte floor the module refuses below"])}\n"
  machine_type      = "c4-highcpu-8"
}

run "with_no_ledger_address_no_rule_exists" {
  command = plan

  assert {
    condition     = length(google_compute_firewall.ledger_read_egress) == 0
    error_message = "A ledger-read egress rule exists with no ledger address."
  }
}

run "a_ledger_address_admits_that_machine_alone_on_the_ledgers_port_from_this_nodes_tag" {
  command = plan

  variables {
    ledger_read_address = "10.0.38.10"
  }

  assert {
    condition     = length(google_compute_firewall.ledger_read_egress) == 1
    error_message = "A ledger address opens no egress rule: the node's read of the ledger would time out."
  }

  assert {
    condition = (
      google_compute_firewall.ledger_read_egress[0].direction == "EGRESS"
      && join(",", google_compute_firewall.ledger_read_egress[0].destination_ranges) == "10.0.38.10/32"
      && one(google_compute_firewall.ledger_read_egress[0].allow).protocol == "tcp"
      && join(",", one(google_compute_firewall.ledger_read_egress[0].allow).ports) == "8090"
    )
    error_message = "The rule is not TCP 8090 to the one address as a /32."
  }

  assert {
    condition     = join(",", google_compute_firewall.ledger_read_egress[0].target_tags) == local.node_tag
    error_message = "The rule reaches machines other than this node: its target is not the node's tag."
  }
}

run "the_module_reports_the_destination_it_admits" {
  command = plan

  variables {
    ledger_read_address = "10.0.38.10"
  }

  assert {
    condition     = output.ledger_read_destination == "10.0.38.10/32"
    error_message = "The module reports a destination other than the one its rule admits."
  }
}

run "a_range_is_refused_as_the_ledger_address" {
  command = plan

  variables {
    ledger_read_address = "10.0.38.0/24"
  }

  expect_failures = [var.ledger_read_address]
}

run "a_public_address_is_refused_as_the_ledger_address" {
  command = plan

  variables {
    ledger_read_address = "203.0.113.7"
  }

  expect_failures = [var.ledger_read_address]
}

run "a_port_outside_the_unprivileged_range_is_refused" {
  command = plan

  variables {
    ledger_read_address = "10.0.38.10"
    ledger_read_port    = 80
  }

  expect_failures = [var.ledger_read_port]
}
