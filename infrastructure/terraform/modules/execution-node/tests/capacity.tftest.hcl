# FINOPS-001 and FINOPS-002, planned rather than read.
#
# Reflex capacity is a reservation held in the zone the node runs in, consumed
# by name from the instance template, and it changes only when an operator
# changes node_count -- never because a metric moved. A reservation nothing
# consumes is billed for nothing, and an instance template that names no
# reservation lets a stockout take the machine a blue-green replacement needs,
# so the two halves are asserted together. Per ADR 0069 a harness proves an
# admission and a refusal: the admission is a reservation sized to the group's
# target and consumed by the template; the refusal is a node held at zero,
# which Compute would reject as a zero-size reservation and which therefore
# must plan no reservation and no affinity at all.

mock_provider "google" {}

variables {
  project_id            = "capacity-plan-harness"
  environment           = "dev"
  node_id               = "harness"
  region                = "us-east4"
  zone                  = "us-east4-a"
  network_id            = "projects/capacity-plan-harness/global/networks/harness"
  subnet_cidr           = "10.0.48.0/24"
  boot_image            = "projects/capacity-plan-harness/global/images/qip-node-harness"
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

# Mutation-verified 2026-12-06 (wave 1204 lane B08), each restored with cmp
# identical: deleting the node template's reservation_affinity block failed
# this run ("Test assertion failed", then "Invalid index"); making the
# reservation's count var.node_count + 1 failed it with "Test assertion failed".
run "a_node_with_an_instance_holds_a_reservation_sized_to_its_target_and_consumes_it" {
  command = plan

  variables {
    node_count = 2
  }

  assert {
    condition     = length(google_compute_reservation.node) == 1
    error_message = "a group that holds instances plans no capacity reservation, so a zonal stockout can refuse the machine the node needs"
  }

  assert {
    condition     = google_compute_reservation.node[0].specific_reservation[0].count == 2
    error_message = "the reservation is not sized to the group's target_size (node_count = 2)"
  }

  assert {
    condition     = google_compute_reservation.node[0].specific_reservation[0].instance_properties[0].machine_type == "c4-highcpu-8"
    error_message = "the reservation holds a different machine type from the one the template boots"
  }

  assert {
    condition     = google_compute_reservation.node[0].zone == "us-east4-a"
    error_message = "the reservation is in a different zone from the group, so it holds capacity nothing can use"
  }

  assert {
    condition     = google_compute_reservation.node[0].specific_reservation_required == true
    error_message = "the reservation admits any matching instance in the project, not only this node"
  }

  assert {
    condition     = length(google_compute_instance_template.node.reservation_affinity) == 1
    error_message = "the instance template carries no reservation_affinity, so the reservation is billed and never consumed"
  }

  assert {
    condition     = google_compute_instance_template.node.reservation_affinity[0].type == "SPECIFIC_RESERVATION"
    error_message = "the template's affinity is not SPECIFIC_RESERVATION"
  }

  assert {
    condition     = contains(google_compute_instance_template.node.reservation_affinity[0].specific_reservation[0].values, google_compute_reservation.node[0].name)
    error_message = "the template's affinity names a reservation other than the one this module declares"
  }
}

run "a_node_held_at_zero_plans_no_reservation_and_no_affinity" {
  command = plan

  variables {
    node_count = 0
  }

  assert {
    condition     = length(google_compute_reservation.node) == 0
    error_message = "a node provisioned but not running plans a reservation; Compute refuses a zero-size one and a nonzero one bills for a machine nobody runs"
  }

  assert {
    condition     = length(google_compute_instance_template.node.reservation_affinity) == 0
    error_message = "the template names a reservation that does not exist"
  }
}

# The refusing half: a size no reservation is declared for is refused at
# validation, so capacity can only move by a number a person typed within the
# range the module admits.
run "a_group_larger_than_the_one_machine_per_region_ceiling_is_refused" {
  command = plan

  variables {
    node_count = 3
  }

  expect_failures = [var.node_count]
}

# SEC-013: the venue egress address must be one a venue can allow-list.
run "a_node_that_owns_its_egress_nat_reserves_the_address_it_translates_to" {
  command = plan

  variables {
    node_count        = 1
    create_egress_nat = true
  }

  assert {
    condition     = google_compute_router_nat.egress[0].nat_ip_allocate_option == "MANUAL_ONLY" && length(google_compute_address.nat) == 1
    error_message = "the node NAT draws ephemeral addresses, so a venue cannot allow-list this node"
  }
}

run "a_node_without_its_own_nat_reserves_no_address" {
  command = plan

  variables {
    node_count        = 1
    create_egress_nat = false
  }

  assert {
    condition     = length(google_compute_address.nat) == 0 && length(google_compute_router_nat.egress) == 0
    error_message = "an address was reserved although the module creates no NAT"
  }
}

# GCP-059: the node boots verified. Read off the planned template rather than
# the module text, and with the group held at zero: the template is what a
# later scale-up boots, so a shield that came only with a running instance
# would be missing from the one machine an operator starts in a hurry.
run "the_template_a_node_boots_from_is_shielded_even_while_the_group_is_held_at_zero" {
  command = plan

  variables {
    node_count = 0
  }

  assert {
    condition = alltrue([
      google_compute_instance_template.node.shielded_instance_config[0].enable_secure_boot,
      google_compute_instance_template.node.shielded_instance_config[0].enable_vtpm,
      google_compute_instance_template.node.shielded_instance_config[0].enable_integrity_monitoring,
    ])
    error_message = "the node's template does not enable secure boot, the vTPM and integrity monitoring together, so a tampered image can boot on the hot path"
  }
}

# R12-GCP-8060. The node's route to Google APIs is two settings that only
# work together: Private Google Access on the subnet, and one egress rule to
# the restricted VIP, 199.36.153.4/30, which is the range every googleapis
# zone in modules/network answers with. This harness sets no
# `google_apis_range`, so what is asserted is the module's own default. A
# default on the private VIP (199.36.153.8/30) once sat in two of those
# zones, and a workload there resolved Google APIs to addresses no rule let
# it reach.
run "a_node_reaches_google_apis_privately_on_the_restricted_vip_by_default" {
  command = plan

  assert {
    condition     = google_compute_subnetwork.node.private_ip_google_access == true
    error_message = "The node's subnet must set private_ip_google_access; the node has no external address."
  }

  assert {
    condition     = tolist(google_compute_firewall.google_apis.destination_ranges) == tolist(["199.36.153.4/30"]) && google_compute_firewall.google_apis.direction == "EGRESS"
    error_message = "By default the node's Google-API egress rule must admit exactly the restricted VIP, 199.36.153.4/30."
  }

  assert {
    condition     = length(google_compute_firewall.google_apis.allow) == 1 && alltrue([for rule in google_compute_firewall.google_apis.allow : rule.protocol == "tcp" && tolist(rule.ports) == tolist(["443"])])
    error_message = "The node's Google-API egress rule must allow TCP 443 and nothing else."
  }
}

# R12-FINOPS-8040: a C4 machine boots from a Hyperdisk. Compute refuses
# pd-balanced for the C4 family at apply, so the node would plan, reserve and
# bill, then fail to create. The refusal and the admission are both planned.
run "a_c4_node_boots_from_a_hyperdisk_on_both_templates" {
  command = plan

  variables {
    node_count          = 1
    standby_enabled     = true
    standby_zone        = "us-east4-c"
    standby_subnet_cidr = "10.0.49.0/24"
    fencing_lease_path  = "/var/lib/qip/fencing/lease.json"
  }

  assert {
    condition     = google_compute_instance_template.node.disk[0].disk_type == "hyperdisk-balanced"
    error_message = "the node template does not boot from hyperdisk-balanced, which is the only boot disk a C4 machine admits"
  }

  assert {
    condition     = google_compute_instance_template.standby[0].disk[0].disk_type == "hyperdisk-balanced"
    error_message = "the standby template does not boot from hyperdisk-balanced"
  }
}

run "a_c4_node_with_a_persistent_disk_boot_is_refused_at_plan" {
  command = plan

  variables {
    boot_disk_type = "pd-balanced"
  }

  expect_failures = [var.boot_disk_type]
}

# The reservation affinity key is what makes Compute draw from the named
# reservation: a truncated or misspelt key plans cleanly and consumes nothing.
run "the_template_affinity_names_the_reservation_by_the_key_compute_reads" {
  command = plan

  variables {
    node_count = 2
  }

  assert {
    condition     = google_compute_instance_template.node.reservation_affinity[0].specific_reservation[0].key == "compute.googleapis.com/reservation-name"
    error_message = "the affinity key is not compute.googleapis.com/reservation-name, so the reservation is billed and never consumed"
  }

  assert {
    condition     = google_compute_instance_group_manager.node.target_size == 2
    error_message = "the group's target_size is not node_count"
  }

  assert {
    condition     = google_compute_reservation.node[0].specific_reservation[0].count == google_compute_instance_group_manager.node.target_size
    error_message = "the reservation holds a different number of machines from the group's target_size"
  }
}

# The standby holds its own reservation: same shape, the node's target, its own zone.
run "the_standby_reserves_the_same_machine_in_its_own_zone_and_consumes_it" {
  command = plan

  variables {
    node_count          = 2
    standby_enabled     = true
    standby_zone        = "us-east4-c"
    standby_subnet_cidr = "10.0.49.0/24"
    fencing_lease_path  = "/var/lib/qip/fencing/lease.json"
  }

  assert {
    condition     = google_compute_reservation.standby[0].specific_reservation[0].count == 2
    error_message = "the standby reservation is not sized to node_count"
  }

  assert {
    condition     = google_compute_reservation.standby[0].specific_reservation[0].instance_properties[0].machine_type == "c4-highcpu-8"
    error_message = "the standby reservation holds a different machine from the template"
  }

  assert {
    condition     = google_compute_reservation.standby[0].zone == "us-east4-c"
    error_message = "the standby reservation is not in the standby zone"
  }

  assert {
    condition     = contains(google_compute_instance_template.standby[0].reservation_affinity[0].specific_reservation[0].values, google_compute_reservation.standby[0].name)
    error_message = "the standby template consumes a different reservation"
  }
}

# The C4D branch of the boot-disk rule: every permitted C4/C4D shape refuses a
# persistent boot disk and admits a Hyperdisk.
run "a_c4d_node_with_a_persistent_disk_boot_is_refused" {
  command = plan

  variables {
    machine_type   = "c4d-highcpu-8"
    boot_disk_type = "pd-balanced"
  }

  expect_failures = [var.boot_disk_type]
}

run "a_c4d_sixteen_node_boots_from_a_hyperdisk" {
  command = plan

  variables {
    machine_type = "c4d-highcpu-16"
  }

  assert {
    condition     = google_compute_instance_template.node.disk[0].disk_type == "hyperdisk-balanced"
    error_message = "a c4d node does not boot from hyperdisk-balanced"
  }
}
