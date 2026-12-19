# Three separate VPC networks per environment (GCP-009): Reflex for execution
# nodes, Fabric for control-plane and event-fabric, Service for all other
# workloads. This harness verifies the network module creates and exposes the
# three networks correctly.

mock_provider "google" {}

variables {
  project_id  = "network-three-vpcs-harness"
  region      = "us-central1"
  environment = "dev"
  labels      = {}
}

run "three_networks_are_created" {
  command = plan

  variables {
    console_egress_cidr = null
  }

  assert {
    condition     = length(google_compute_network.vpc) == 3
    error_message = "Expected three networks (Reflex, Fabric, Service), got ${length(google_compute_network.vpc)}"
  }

  assert {
    condition     = contains(keys(google_compute_network.vpc), "reflex")
    error_message = "Reflex network not found"
  }

  assert {
    condition     = contains(keys(google_compute_network.vpc), "fabric")
    error_message = "Fabric network not found"
  }

  assert {
    condition     = contains(keys(google_compute_network.vpc), "service")
    error_message = "Service network not found"
  }
}

run "each_network_has_a_deny_ingress_rule" {
  command = plan

  variables {
    console_egress_cidr = null
  }

  assert {
    condition     = length(google_compute_firewall.deny_ingress) == 3
    error_message = "Each network needs a deny-ingress rule; got ${length(google_compute_firewall.deny_ingress)}"
  }
}

run "reflex_network_is_named_correctly" {
  command = plan

  variables {
    console_egress_cidr = null
  }

  assert {
    condition     = google_compute_network.vpc["reflex"].name == "qip-dev-reflex"
    error_message = "Reflex network name is ${google_compute_network.vpc["reflex"].name}, expected qip-dev-reflex"
  }
}

run "fabric_network_is_named_correctly" {
  command = plan

  variables {
    console_egress_cidr = null
  }

  assert {
    condition     = google_compute_network.vpc["fabric"].name == "qip-dev-fabric"
    error_message = "Fabric network name is ${google_compute_network.vpc["fabric"].name}, expected qip-dev-fabric"
  }
}

run "service_network_is_named_correctly" {
  command = plan

  variables {
    console_egress_cidr = null
  }

  assert {
    condition     = google_compute_network.vpc["service"].name == "qip-dev-service"
    error_message = "Service network name is ${google_compute_network.vpc["service"].name}, expected qip-dev-service"
  }
}

run "console_egress_subnet_is_on_service_network" {
  command = plan

  variables {
    console_egress_cidr = "10.0.16.0/26"
  }

  assert {
    condition     = length(google_compute_subnetwork.console_egress) == 1
    error_message = "Console egress subnet not created"
  }

  # Which network the subnet attaches to is not asserted here: its `network`
  # and the Service network's `id` are both unknown until apply, and
  # Terraform refuses a `plan` run whose condition compares two unknowns
  # ("Unknown condition value") — which also skipped every run below it. It
  # is asserted on the configuration instead, in `qip-acceptance`'s
  # `terraform_plan::the_console_egress_subnet_and_its_rules_attach_to_the_service_network`.
}

# The refusing half, which this file did not have: a range below the /26
# floor direct VPC egress accepts is refused at plan, before any subnet is
# placed on the Service network.
run "a_console_egress_range_below_the_floor_is_refused_before_it_reaches_the_service_network" {
  command = plan

  variables {
    console_egress_cidr = "10.0.16.0/28"
  }

  expect_failures = [var.console_egress_cidr]
}

run "private_googleapis_zone_covers_all_three_networks" {
  command = plan

  variables {
    console_egress_cidr = null
  }

  # Counted through a `for`, not `length()` of the set: each element carries a
  # network id that is unknown at plan, and `length` of a set holding unknowns
  # is itself unknown, because two of them might turn out equal. The module
  # renders one `networks` block per network, and this counts those blocks.
  assert {
    condition     = length([for network in google_dns_managed_zone.googleapis.private_visibility_config[0].networks : network]) == 3
    error_message = "Private Google APIs zone must be visible on all three networks"
  }
}

run "console_egress_rules_are_on_service_network" {
  command = plan

  variables {
    console_egress_cidr = "10.0.16.0/26"
  }

  assert {
    condition     = length(google_compute_firewall.console_egress_deny_egress) == 1
    error_message = "Console egress deny rule not created"
  }

  assert {
    condition     = length(google_compute_firewall.console_egress_google_apis) == 1
    error_message = "Console Google APIs rule not created"
  }

  # That both rules sit on the Service network is asserted on the
  # configuration, for the reason the subnet's attachment is: in
  # `terraform_plan::the_console_egress_subnet_and_its_rules_attach_to_the_service_network`.
}

run "backward_compatibility_outputs_point_to_service_network" {
  command = plan

  variables {
    console_egress_cidr = null
  }

  assert {
    condition     = output.network_name == google_compute_network.vpc["service"].name
    error_message = "Backward compatibility network_name output should point to Service network"
  }

  # The `network_id` half is a network's `id`, unknown until apply, so it is
  # asserted on the configuration instead, beside the three per-network ids
  # this file's `new_network_outputs_are_available` run compared for the same
  # reason and could not evaluate: in
  # `terraform_plan::each_network_id_output_names_the_network_it_is_called_after`.
}

# R12-SEC-10023: one network firewall policy, its catch-all ingress denies,
# and an association binding it to each of the five networks.
run "every_network_is_associated_with_the_baseline_firewall_policy" {
  command = plan

  variables {
    console_egress_cidr = null
  }

  assert {
    condition     = toset(keys(google_compute_network_firewall_policy_association.baseline)) == toset(["reflex", "fabric", "service", "data", "engineering"])
    error_message = "The baseline firewall policy must be associated with all five networks (R12-SEC-10023)."
  }

  assert {
    condition = alltrue([
      for rule in [google_compute_network_firewall_policy_rule.baseline_deny_ingress_ipv4, google_compute_network_firewall_policy_rule.baseline_deny_ingress_ipv6] :
      rule.action == "deny" && rule.direction == "INGRESS" && alltrue([for m in rule.match : alltrue([for l in m.layer4_configs : l.ip_protocol == "all"])])
    ])
    error_message = "The baseline policy's rules must deny all ingress protocols."
  }

  assert {
    condition = (
      contains(flatten([for m in google_compute_network_firewall_policy_rule.baseline_deny_ingress_ipv4.match : m.src_ip_ranges]), "0.0.0.0/0") &&
      contains(flatten([for m in google_compute_network_firewall_policy_rule.baseline_deny_ingress_ipv6.match : m.src_ip_ranges]), "::/0")
    )
    error_message = "The baseline policy must deny ingress from every IPv4 and IPv6 source."
  }
}

# Decision 33.343: the Reflex network's private run.app zone, by which an
# execution node with no external address reaches qip-api's mesh spine
# through the restricted VIP. Off unless asked for, because a run.app answer
# nobody proved (release proof has not yet shown the restricted VIP serves
# run.app) would redirect a Google name in an environment with no node to use
# it. The network the zone is bound to is an id no plan knows, so that it is
# the Reflex network and no other is held on the configuration, in
# `qip-acceptance`'s
# `spine_keyed_infrastructure::the_run_app_zone_renders_on_reflex_only_and_only_with_execution_nodes_enabled`.
#
# Mutations: make the zone's count unconditional (the first run
# fails); bind the zone to every network through `local.networks` (the
# second run counts three bindings); point the wildcard at
# `private.googleapis.com.`, the VIP no egress rule admits, rather than the
# restricted VIP's name (the second run fails on rrdatas).
run "no_run_app_zone_exists_unless_the_root_asks_for_one" {
  command = plan

  variables {
    console_egress_cidr = null
  }

  assert {
    condition     = length(google_dns_managed_zone.run_app) == 0 && length(google_dns_record_set.run_app_wildcard) == 0
    error_message = "a run.app zone or record exists although run_app_private_zone was left at its default"
  }

  assert {
    condition     = output.run_app_zone == null
    error_message = "the run_app_zone output names a zone although none was asked for"
  }
}

run "an_asked_for_run_app_zone_answers_one_network_with_the_restricted_vip" {
  command = plan

  variables {
    console_egress_cidr  = null
    run_app_private_zone = true
  }

  assert {
    condition     = length(google_dns_managed_zone.run_app) == 1 && google_dns_managed_zone.run_app[0].dns_name == "run.app." && google_dns_managed_zone.run_app[0].visibility == "private"
    error_message = "run_app_private_zone did not produce one private run.app zone"
  }

  # Counted through a `for` for the reason the googleapis zone's bindings
  # are, above: `length` of a set holding unknown ids is unknown.
  assert {
    condition     = length([for network in google_dns_managed_zone.run_app[0].private_visibility_config[0].networks : network]) == 1
    error_message = "the run.app zone answers more than one network; it is for the Reflex network's execution nodes alone"
  }

  assert {
    condition = (
      length(google_dns_record_set.run_app_wildcard) == 1 &&
      google_dns_record_set.run_app_wildcard[0].name == "*.run.app." &&
      google_dns_record_set.run_app_wildcard[0].type == "CNAME" &&
      google_dns_record_set.run_app_wildcard[0].rrdatas == tolist(["restricted.googleapis.com."])
    )
    error_message = "the run.app zone does not send every run.app name to restricted.googleapis.com, the name the googleapis zone answers with the restricted VIP"
  }

  assert {
    condition     = output.run_app_zone == "qip-dev-reflex-run-app"
    error_message = "the run_app_zone output does not name the zone"
  }
}

# R12-SEC-9064 (decision 33.391): the scout VPC. Off by default it plans no
# network and exports null; on, it plans one network of its own with deny-all
# ingress, the private Google APIs zone and the baseline policy association.
# The refusal half of this harness is `three_networks_are_created`'s
# neighbours above; the runs below are the admission and the default-off pair.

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
