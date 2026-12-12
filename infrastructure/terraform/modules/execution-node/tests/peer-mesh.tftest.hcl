# ADR 0116's peer mesh, planned rather than read (R12-MESH-1073, 1074,
# 1075, 1166, 5052, 5063, 5065, 5070, 10112, 10113).
#
# `qip-edge-node` spawns the peer link only when QIP_PEER_MESH_LISTEN and
# QIP_PEER_MESH_PEERS are both set, and until this module rendered them no
# committed configuration could set them: the saga that reserves, declares
# FIRE and unwinds ran on no deployable node. The harness proves both halves
# of the switch — null renders no line and opens no port, a declared map
# renders both lines exactly as the binary parses them and opens the firewall
# for the peers named alone — and that every value the binary would refuse at
# start is refused at plan instead.

mock_provider "google" {}

variables {
  project_id            = "peer-mesh-plan-harness"
  environment           = "stage"
  node_id               = "newyork-1"
  region                = "us-east4"
  zone                  = "us-east4-a"
  network_id            = "projects/peer-mesh-plan-harness/global/networks/harness"
  subnet_cidr           = "10.0.48.0/24"
  boot_image            = "projects/peer-mesh-plan-harness/global/images/qip-node-harness"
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

run "a_node_with_no_peer_mesh_renders_no_mesh_variable_and_opens_no_port" {
  command = plan

  assert {
    condition     = !strcontains(google_compute_instance_template.node.metadata["startup-script"], "QIP_PEER_MESH_")
    error_message = "node.env carries a QIP_PEER_MESH_ line with peer_mesh null; the binary would refuse a half-configured mesh or join one nobody declared"
  }

  assert {
    condition     = length(google_compute_firewall.peer_mesh_ingress) == 0 && length(google_compute_firewall.peer_mesh_egress) == 0
    error_message = "a node with no peers has a peer-mesh firewall rule"
  }
}

run "two_declared_peers_render_both_variables_as_the_binary_parses_them_and_open_the_firewall_for_them_alone" {
  command = plan

  variables {
    peer_mesh = {
      listen_port    = 7441
      clock_bound_ms = 250
      peers = {
        "london-1"    = { address = "10.68.0.10", port = 7441 }
        "frankfurt-1" = { address = "10.69.0.10", port = 7442 }
      }
    }
  }

  assert {
    condition     = strcontains(google_compute_instance_template.node.metadata["startup-script"], "\nQIP_PEER_MESH_LISTEN=0.0.0.0:7441\n")
    error_message = "node.env does not carry QIP_PEER_MESH_LISTEN=0.0.0.0:7441"
  }

  # Name order, as a map iterates: the binary parses
  # `cell=certificate-name@ip:port` entries split on commas and refuses
  # anything else. Each cell is bound to the certificate name CA Service
  # issues its node (lane B108): its service account as a DNS name.
  assert {
    condition     = strcontains(google_compute_instance_template.node.metadata["startup-script"], "\nQIP_PEER_MESH_PEERS=frankfurt-1=qip-exec-frankfurt-1-stage.peer-mesh-plan-harness.iam.gserviceaccount.com@10.69.0.10:7442,london-1=qip-exec-london-1-stage.peer-mesh-plan-harness.iam.gserviceaccount.com@10.68.0.10:7441\n")
    error_message = "node.env does not carry QIP_PEER_MESH_PEERS in the cell=certificate-name@ip:port form the binary reads"
  }

  assert {
    condition     = strcontains(google_compute_instance_template.node.metadata["startup-script"], "\nQIP_PEER_MESH_CLOCK_BOUND_MS=250\n")
    error_message = "node.env does not carry the stated clock bound"
  }

  assert {
    condition     = google_compute_firewall.peer_mesh_ingress[0].source_ranges == toset(["10.68.0.10/32", "10.69.0.10/32"]) && google_compute_firewall.peer_mesh_ingress[0].direction == "INGRESS"
    error_message = "the peer-mesh ingress rule does not admit exactly the two peers' addresses"
  }

  assert {
    condition     = google_compute_firewall.peer_mesh_egress[0].destination_ranges == toset(["10.68.0.10/32", "10.69.0.10/32"]) && google_compute_firewall.peer_mesh_egress[0].direction == "EGRESS"
    error_message = "the peer-mesh egress rule does not reach exactly the two peers' addresses"
  }

  assert {
    condition     = toset(flatten([for rule in google_compute_firewall.peer_mesh_ingress[0].allow : rule.ports])) == toset(["7441"]) && toset(flatten([for rule in google_compute_firewall.peer_mesh_egress[0].allow : rule.ports])) == toset(["7441", "7442"])
    error_message = "the peer-mesh rules do not name the listen port inbound and the peers' ports outbound"
  }
}

run "a_peer_mesh_with_no_clock_bound_leaves_the_binary_its_default" {
  command = plan

  variables {
    peer_mesh = {
      listen_port = 7441
      peers       = { "london-1" = { address = "10.68.0.10", port = 7441 } }
    }
  }

  assert {
    condition     = !strcontains(google_compute_instance_template.node.metadata["startup-script"], "QIP_PEER_MESH_CLOCK_BOUND_MS")
    error_message = "node.env states a clock bound nobody chose"
  }

  assert {
    condition     = strcontains(google_compute_instance_template.node.metadata["startup-script"], "\nQIP_PEER_MESH_PEERS=london-1=qip-exec-london-1-stage.peer-mesh-plan-harness.iam.gserviceaccount.com@10.68.0.10:7441\n")
    error_message = "node.env does not carry the one peer"
  }
}

# Lane B108: the name this node binds a peer cell to is the name that peer's
# own instance of this module issues its certificate under. Planned here as
# the module planning node `london-1` itself: its service account id, as a
# DNS name in this project, is exactly the name `newyork-1` above binds
# `london-1` to. Fails if the binding formula and the service account id
# are written two ways — the drift that refused every frame before.
run "the_name_a_peer_is_bound_to_is_the_name_its_own_node_is_issued" {
  command = plan

  variables {
    node_id = "london-1"
  }

  assert {
    condition     = "${google_service_account.node.account_id}.${var.project_id}.iam.gserviceaccount.com" == "qip-exec-london-1-stage.peer-mesh-plan-harness.iam.gserviceaccount.com"
    error_message = "london-1's own service account, as a DNS name, is not the certificate name a peer binds london-1 to: ${google_service_account.node.account_id}"
  }
}

# The standby's template renders the same binding as the primary's: a
# standby that took over with the old form would refuse every peer frame.
run "the_standby_renders_the_same_bound_peers_as_the_primary" {
  command = plan

  variables {
    standby_enabled     = true
    standby_zone        = "us-east4-c"
    standby_subnet_cidr = "10.0.49.0/24"
    fencing_lease_path  = "/var/lib/qip/fencing/lease.json"
    peer_mesh = {
      listen_port = 7441
      peers       = { "london-1" = { address = "10.68.0.10", port = 7441 } }
    }
  }

  assert {
    condition     = strcontains(google_compute_instance_template.standby[0].metadata["startup-script"], "\nQIP_PEER_MESH_PEERS=london-1=qip-exec-london-1-stage.peer-mesh-plan-harness.iam.gserviceaccount.com@10.68.0.10:7441\n")
    error_message = "the standby's node.env does not bind the peer cell to its certificate name"
  }
}

# A peer key too long to be any node's id: its service account could not
# exist, so no certificate could ever carry the name it would be bound to.
run "a_peer_cell_whose_service_account_could_not_exist_is_refused_at_plan" {
  command = plan

  variables {
    peer_mesh = {
      listen_port = 7441
      peers       = { "a-cell-id-far-too-long-1" = { address = "10.68.0.10", port = 7441 } }
    }
  }

  expect_failures = [var.peer_mesh]
}

run "a_node_named_as_its_own_peer_is_refused_at_plan" {
  command = plan

  variables {
    peer_mesh = {
      listen_port = 7441
      peers       = { "newyork-1" = { address = "10.67.0.10", port = 7441 } }
    }
  }

  expect_failures = [var.peer_mesh]
}

run "a_mesh_naming_no_peer_is_refused_rather_than_rendered_empty" {
  command = plan

  variables {
    peer_mesh = {
      listen_port = 7441
      peers       = {}
    }
  }

  expect_failures = [var.peer_mesh]
}

run "a_peer_at_a_hostname_is_refused_because_the_binary_reads_ip_port" {
  command = plan

  variables {
    peer_mesh = {
      listen_port = 7441
      peers       = { "london-1" = { address = "london-1.internal", port = 7441 } }
    }
  }

  expect_failures = [var.peer_mesh]
}

run "a_clock_bound_of_zero_or_past_a_second_is_refused_at_plan" {
  command = plan

  variables {
    peer_mesh = {
      listen_port    = 7441
      clock_bound_ms = 0
      peers          = { "london-1" = { address = "10.68.0.10", port = 7441 } }
    }
  }

  expect_failures = [var.peer_mesh]
}

run "a_peer_name_a_certificate_cannot_carry_is_refused_at_plan" {
  command = plan

  variables {
    peer_mesh = {
      listen_port = 7441
      peers       = { "London_1" = { address = "10.68.0.10", port = 7441 } }
    }
  }

  expect_failures = [var.peer_mesh]
}

run "a_peer_at_a_public_address_is_refused_because_the_mesh_rule_must_stay_inside_the_proxys_control" {
  command = plan

  variables {
    peer_mesh = {
      listen_port = 7441
      peers       = { "london-1" = { address = "203.0.113.10", port = 7441 } }
    }
  }

  expect_failures = [var.peer_mesh]
}

run "a_mesh_on_a_remote_administration_port_is_refused_at_plan" {
  command = plan

  variables {
    peer_mesh = {
      listen_port = 22
      peers       = { "london-1" = { address = "10.68.0.10", port = 7441 } }
    }
  }

  expect_failures = [var.peer_mesh]
}

# R12-MESH-1073: the stable internal address that fronts a node's listener.
# A peer names this node by an address, and a managed group's machine has
# none that survives a replacement; the front is reserved in the node's own
# subnet and forwards the listen port to whichever machine the group holds.
#
# The rule's backend service and the service's group are ids the mock leaves
# unknown at plan, and this repository runs no apply, so that wiring is held
# by qip-acceptance's release_step_patches reading main.tf.
# Mutations: forward a port other than the listen port and the port
# assertion fails; drop the subnet precondition and the out-of-subnet run
# plans instead of failing; drop `source_tags` and the ingress assertion fails.
run "a_front_address_reserves_one_internal_address_in_the_subnet_and_forwards_the_listen_port_to_the_nodes_group" {
  command = plan

  variables {
    peer_mesh = {
      listen_port   = 7441
      front_address = "10.0.48.10"
      peers         = { "london-1" = { address = "10.68.0.10", port = 7441 } }
    }
  }

  assert {
    condition     = length(google_compute_address.peer_mesh_front) == 1 && google_compute_address.peer_mesh_front[0].address_type == "INTERNAL" && google_compute_address.peer_mesh_front[0].address == "10.0.48.10"
    error_message = "a stated front address does not reserve exactly that one INTERNAL address"
  }

  assert {
    condition = (
      google_compute_forwarding_rule.peer_mesh[0].load_balancing_scheme == "INTERNAL"
      && google_compute_forwarding_rule.peer_mesh[0].ip_address == "10.0.48.10"
      && google_compute_forwarding_rule.peer_mesh[0].ports == toset(["7441"])
    )
    error_message = "the forwarding rule does not take the listen port alone on the front address"
  }

  assert {
    condition = (
      google_compute_region_backend_service.peer_mesh[0].load_balancing_scheme == "INTERNAL"
      && length(google_compute_region_backend_service.peer_mesh[0].backend) == 1
      && one(google_compute_region_backend_service.peer_mesh[0].backend).balancing_mode == "CONNECTION"
      && google_compute_region_backend_service.peer_mesh[0].protocol == "TCP"
    )
    error_message = "the front's backend service is not one TCP connection-balanced backend"
  }

  # The blue-green surge is untouched: fronting needs no fixed machine address.
  assert {
    condition = (
      one(google_compute_instance_group_manager.node.update_policy).replacement_method == "SUBSTITUTE"
      && one(google_compute_instance_group_manager.node.update_policy).max_surge_fixed == 1
    )
    error_message = "fronting the node changed its blue-green replacement"
  }

  assert {
    condition     = google_compute_firewall.peer_mesh_ingress[0].source_tags == toset(["qip-exec-london-1"])
    error_message = "the ingress rule does not admit the peer's machine by its node tag; a fronted peer connects from its machine's own address"
  }
}

run "a_peer_mesh_with_no_front_address_reserves_and_forwards_nothing" {
  command = plan

  variables {
    peer_mesh = {
      listen_port = 7441
      peers       = { "london-1" = { address = "10.68.0.10", port = 7441 } }
    }
  }

  assert {
    condition     = length(google_compute_address.peer_mesh_front) == 0 && length(google_compute_forwarding_rule.peer_mesh) == 0 && length(google_compute_region_backend_service.peer_mesh) == 0
    error_message = "a node that states no front address reserves or forwards one"
  }
}

run "a_front_address_outside_the_nodes_subnet_is_refused_at_plan" {
  command = plan

  variables {
    peer_mesh = {
      listen_port   = 7441
      front_address = "10.0.49.10"
      peers         = { "london-1" = { address = "10.68.0.10", port = 7441 } }
    }
  }

  expect_failures = [google_compute_address.peer_mesh_front]
}

run "a_front_address_google_reserves_in_the_subnet_is_refused_at_plan" {
  command = plan

  variables {
    peer_mesh = {
      listen_port   = 7441
      front_address = "10.0.48.1"
      peers         = { "london-1" = { address = "10.68.0.10", port = 7441 } }
    }
  }

  expect_failures = [google_compute_address.peer_mesh_front]
}

run "a_front_address_that_is_not_an_ipv4_literal_is_refused_at_plan" {
  command = plan

  variables {
    peer_mesh = {
      listen_port   = 7441
      front_address = "front.internal"
      peers         = { "london-1" = { address = "10.68.0.10", port = 7441 } }
    }
  }

  expect_failures = [var.peer_mesh]
}
