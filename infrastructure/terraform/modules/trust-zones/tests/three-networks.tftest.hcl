# Three separate VPC networks per environment (GCP-009): Reflex for execution
# nodes, Fabric for control-plane and event-fabric, Service for all other
# workloads. This harness verifies zones are placed on the correct networks.

mock_provider "google" {}

variables {
  project_id  = "tz-three-networks-harness"
  environment = "dev"
  region      = "us-east4"

  # Three mock networks for Reflex, Fabric, and Service.
  reflex_network_id  = "projects/tz-three-networks-harness/global/networks/reflex"
  fabric_network_id  = "projects/tz-three-networks-harness/global/networks/fabric"
  service_network_id = "projects/tz-three-networks-harness/global/networks/service"
}

run "execution_zone_is_placed_on_reflex_network" {
  command = plan

  variables {
    zones = {
      "execution" = { region = "us-east4", subnet_cidr = "10.90.8.0/24" }
    }
  }

  assert {
    condition     = length(google_compute_subnetwork.zone) == 1
    error_message = "Execution zone subnet not created"
  }

  assert {
    condition     = google_compute_subnetwork.zone["execution"].network == "projects/tz-three-networks-harness/global/networks/reflex"
    error_message = "Execution zone should be on Reflex network"
  }
}

run "control_fabric_zone_is_placed_on_fabric_network" {
  command = plan

  variables {
    zones = {
      "control-fabric" = { region = "us-east4", subnet_cidr = "10.90.7.0/24" }
    }
  }

  assert {
    condition     = length(google_compute_subnetwork.zone) == 1
    error_message = "Control-fabric zone subnet not created"
  }

  assert {
    condition     = google_compute_subnetwork.zone["control-fabric"].network == "projects/tz-three-networks-harness/global/networks/fabric"
    error_message = "Control-fabric zone should be on Fabric network"
  }
}

run "all_other_zones_are_placed_on_service_network" {
  command = plan

  variables {
    zones = {
      "public-edge"          = { region = "us-east4", subnet_cidr = "10.90.0.0/24" }
      "application-identity" = { region = "us-east4", subnet_cidr = "10.90.1.0/24" }
      "ingestion-discovery"  = { region = "us-east4", subnet_cidr = "10.90.2.0/24" }
      "cognition"            = { region = "us-east4", subnet_cidr = "10.90.3.0/24" }
      "valuation"            = { region = "us-east4", subnet_cidr = "10.90.4.0/24" }
      "intelligence"         = { region = "us-east4", subnet_cidr = "10.90.5.0/24" }
      "optimisation"         = { region = "us-east4", subnet_cidr = "10.90.6.0/24" }
      "ledger"               = { region = "us-east4", subnet_cidr = "10.90.9.0/24" }
      "wallet-read"          = { region = "us-east4", subnet_cidr = "10.90.10.0/24" }
      "treasury-write"       = { region = "us-east4", subnet_cidr = "10.90.11.0/24" }
      "management"           = { region = "us-east4", subnet_cidr = "10.90.12.0/24" }
    }
  }

  assert {
    condition     = alltrue([for zone, subnet in google_compute_subnetwork.zone : subnet.network == "projects/tz-three-networks-harness/global/networks/service" if zone != "execution" && zone != "control-fabric"])
    error_message = "All non-execution, non-fabric zones should be on Service network"
  }
}

run "execution_firewall_rules_are_on_reflex_network" {
  command = plan

  variables {
    zones = {
      "execution" = { region = "us-east4", subnet_cidr = "10.90.8.0/24" }
    }
  }

  assert {
    condition     = alltrue([for _, rule in google_compute_firewall.deny_egress : rule.network == "projects/tz-three-networks-harness/global/networks/reflex" if strcontains(rule.name, "execution")])
    error_message = "Execution zone firewall rules should be on Reflex network"
  }

  assert {
    condition     = alltrue([for _, rule in google_compute_firewall.deny_ingress : rule.network == "projects/tz-three-networks-harness/global/networks/reflex" if strcontains(rule.name, "execution")])
    error_message = "Execution zone firewall rules should be on Reflex network"
  }

  assert {
    condition     = alltrue([for _, rule in google_compute_firewall.google_apis : rule.network == "projects/tz-three-networks-harness/global/networks/reflex" if strcontains(rule.name, "execution")])
    error_message = "Execution zone Google APIs rule should be on Reflex network"
  }
}

run "control_fabric_firewall_rules_are_on_fabric_network" {
  command = plan

  variables {
    zones = {
      "control-fabric" = { region = "us-east4", subnet_cidr = "10.90.7.0/24" }
    }
  }

  assert {
    condition     = alltrue([for _, rule in google_compute_firewall.deny_egress : rule.network == "projects/tz-three-networks-harness/global/networks/fabric" if strcontains(rule.name, "fabric")])
    error_message = "Control-fabric zone firewall rules should be on Fabric network"
  }

  assert {
    condition     = alltrue([for _, rule in google_compute_firewall.deny_ingress : rule.network == "projects/tz-three-networks-harness/global/networks/fabric" if strcontains(rule.name, "fabric")])
    error_message = "Control-fabric zone firewall rules should be on Fabric network"
  }
}

run "service_zone_firewall_rules_are_on_service_network" {
  command = plan

  variables {
    zones = {
      "public-edge" = { region = "us-east4", subnet_cidr = "10.90.0.0/24" }
    }
  }

  assert {
    condition     = alltrue([for _, rule in google_compute_firewall.deny_egress : rule.network == "projects/tz-three-networks-harness/global/networks/service" if strcontains(rule.name, "public-edge")])
    error_message = "Public-edge zone firewall rules should be on Service network"
  }

  assert {
    condition     = alltrue([for _, rule in google_compute_firewall.deny_ingress : rule.network == "projects/tz-three-networks-harness/global/networks/service" if strcontains(rule.name, "public-edge")])
    error_message = "Public-edge zone firewall rules should be on Service network"
  }
}

run "path_rules_use_source_zone_network_for_egress" {
  command = plan

  variables {
    zones = {
      "execution"      = { region = "us-east4", subnet_cidr = "10.90.8.0/24" }
      "control-fabric" = { region = "us-east4", subnet_cidr = "10.90.7.0/24" }
    }

    permitted_paths = {
      "fabric-to-execution" = {
        from  = "control-fabric"
        to    = "execution"
        mode  = "publish"
        ports = [5005]
        note  = "Control fabric publishes to execution"
      }
    }
  }

  # Path egress rule uses the source zone's network (control-fabric on Fabric).
  assert {
    condition     = alltrue([for _, rule in google_compute_firewall.path_egress : rule.network == "projects/tz-three-networks-harness/global/networks/fabric" if strcontains(rule.name, "fabric-to-execution")])
    error_message = "Path egress rule should use source zone's network (Fabric)"
  }

  # Path ingress rule uses the destination zone's network (execution on Reflex).
  assert {
    condition     = alltrue([for _, rule in google_compute_firewall.path_ingress : rule.network == "projects/tz-three-networks-harness/global/networks/reflex" if strcontains(rule.name, "fabric-to-execution")])
    error_message = "Path ingress rule should use destination zone's network (Reflex)"
  }
}

run "external_egress_rules_use_zone_network" {
  command = plan

  variables {
    zones = {
      "execution" = { region = "us-east4", subnet_cidr = "10.90.8.0/24" }
    }

    external_egress = {
      "execution-to-venue" = {
        zone    = "execution"
        cidr    = "198.51.100.0/24"
        port    = 443
        purpose = "venue"
        note    = "Execution can reach venues"
      }
    }
  }

  assert {
    condition     = alltrue([for _, rule in google_compute_firewall.external_egress : rule.network == "projects/tz-three-networks-harness/global/networks/reflex" if strcontains(rule.name, "execution-to-venue")])
    error_message = "External egress rule should use zone's network (Reflex for execution)"
  }
}

run "public_ingress_rules_use_zone_network" {
  command = plan

  variables {
    zones = {
      "public-edge" = { region = "us-east4", subnet_cidr = "10.90.0.0/24" }
    }

    public_ingress = {
      "public-edge-https" = {
        zone = "public-edge"
        port = 443
        note = "HTTPS from load balancer"
      }
    }
  }

  assert {
    condition     = alltrue([for _, rule in google_compute_firewall.public_ingress : rule.network == "projects/tz-three-networks-harness/global/networks/service" if strcontains(rule.name, "public-edge-https")])
    error_message = "Public ingress rule should use zone's network (Service for public-edge)"
  }
}

# The refusing half, which this file did not have. Placement is a lookup by
# zone name, so a misspelt execution zone would have no network the hot path
# was meant for. The module refuses a name outside §46.1's thirteen at plan,
# before any subnet is placed on any of the three networks.
run "a_misspelt_execution_zone_is_refused_rather_than_placed" {
  command = plan

  variables {
    zones = {
      "executon" = { region = "us-east4", subnet_cidr = "10.90.8.0/24" }
    }
  }

  expect_failures = [var.zones]
}

# R12-SEC-9064: the scout zone may have a network of its own. Paired: set, it
# lands there and nothing else moves; null, it stays on Service; and a scout
# network that is one of the other three is refused.
run "a_scout_network_places_only_the_ingestion_discovery_zone" {
  command = plan

  variables {
    scout_network_id = "projects/tz-three-networks-harness/global/networks/scout"
    zones = {
      "ingestion-discovery" = { region = "us-east4", subnet_cidr = "10.90.2.0/24" }
      "cognition"           = { region = "us-east4", subnet_cidr = "10.90.3.0/24" }
    }
  }

  assert {
    condition     = google_compute_subnetwork.zone["ingestion-discovery"].network == "projects/tz-three-networks-harness/global/networks/scout"
    error_message = "The ingestion-discovery zone is not on the scout network."
  }

  assert {
    condition     = google_compute_subnetwork.zone["cognition"].network == "projects/tz-three-networks-harness/global/networks/service"
    error_message = "A scout network moved a zone other than ingestion-discovery."
  }
}

run "without_a_scout_network_ingestion_discovery_stays_on_service" {
  command = plan

  variables {
    zones = {
      "ingestion-discovery" = { region = "us-east4", subnet_cidr = "10.90.2.0/24" }
    }
  }

  assert {
    condition     = google_compute_subnetwork.zone["ingestion-discovery"].network == "projects/tz-three-networks-harness/global/networks/service"
    error_message = "With no scout network the zone left the Service network."
  }
}

run "a_scout_network_that_is_the_service_network_is_refused" {
  command = plan

  variables {
    scout_network_id = "projects/tz-three-networks-harness/global/networks/service"
    zones = {
      "ingestion-discovery" = { region = "us-east4", subnet_cidr = "10.90.2.0/24" }
    }
  }

  expect_failures = [var.scout_network_id]
}

# R12-SEC-9064: with a scout network, the scout zone's egress leaves through a
# Cloud Router of its own on that network and every other zone's through the
# shared router, so no NAT lists a subnet of the other. Before this, the one
# router's precondition refused the mix outright.
run "a_scout_zone_and_a_service_zone_with_egress_get_a_router_each_on_their_own_networks" {
  command = plan

  variables {
    scout_network_id = "projects/tz-three-networks-harness/global/networks/scout"
    zones = {
      "ingestion-discovery" = { region = "us-east4", subnet_cidr = "10.90.2.0/24" }
      "optimisation"        = { region = "us-east4", subnet_cidr = "10.90.6.0/24" }
    }
    external_egress = {
      "reference-data-feed" = {
        zone    = "ingestion-discovery"
        cidr    = "203.0.113.0/24"
        port    = 443
        purpose = "information-source"
        note    = "a crawler destination"
      }
      "quantum-runtime" = {
        zone    = "optimisation"
        cidr    = "198.51.100.0/24"
        port    = 443
        purpose = "ibm-quantum"
        note    = "a service-network zone beside the scout"
      }
    }
  }

  assert {
    condition     = length(google_compute_router.egress) == 2 && google_compute_router.egress["scout"].network == "projects/tz-three-networks-harness/global/networks/scout" && google_compute_router.egress["shared"].network == "projects/tz-three-networks-harness/global/networks/service"
    error_message = "The scout and service egress zones do not each have a router on their own network."
  }

  assert {
    condition     = google_compute_router_nat.egress["ingestion-discovery"].router == google_compute_router.egress["scout"].name && google_compute_router_nat.egress["optimisation"].router == google_compute_router.egress["shared"].name
    error_message = "A NAT is on the other network's router: the scout's translation is shared, or the service zone's is on the scout router."
  }

  assert {
    condition     = google_compute_router.egress["scout"].name != google_compute_router.egress["shared"].name
    error_message = "The two routers share a name."
  }
}

run "without_a_scout_network_the_scout_zone_shares_the_one_router" {
  command = plan

  variables {
    zones = {
      "ingestion-discovery" = { region = "us-east4", subnet_cidr = "10.90.2.0/24" }
    }
    external_egress = {
      "reference-data-feed" = {
        zone    = "ingestion-discovery"
        cidr    = "203.0.113.0/24"
        port    = 443
        purpose = "information-source"
        note    = "a crawler destination"
      }
    }
  }

  assert {
    condition     = length(google_compute_router.egress) == 1 && contains(keys(google_compute_router.egress), "shared") && google_compute_router_nat.egress["ingestion-discovery"].router == "qip-dev-tz-router"
    error_message = "With no scout network the egress is not on the one shared router."
  }
}
