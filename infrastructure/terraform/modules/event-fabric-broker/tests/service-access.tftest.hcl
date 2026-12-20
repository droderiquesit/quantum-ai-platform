# R12-FABRIC-1027, decision 33.492: the broker's third interface, on the service
# network, through which qip-fastbrain and qip-deepbrain reach it. The pattern of the
# Reflex interface: one small subnet the module owns, one port inbound from the
# two clients' egress ranges only, nothing outward, no forwarding, no peering, no
# hub. Off by default. A machine with fewer vCPUs than interfaces is refused.
#
# Mutations: add 0.0.0.0/0 to the clients (the source assertion fails); widen the
# ports; drop the overlap validation; drop the vCPU precondition.

mock_provider "google" {}

variables {
  project_id                      = "test-project"
  region                          = "us-east4"
  zone                            = "us-east4-a"
  enabled                         = true
  network_id                      = "projects/test-project/global/networks/fabric"
  subnet_id                       = "projects/test-project/regions/us-east4/subnetworks/control-fabric"
  boot_image                      = "projects/test-project/global/images/qip-broker-image"
  service_account_email           = "qip-dev-fabricd@test-project.iam.gserviceaccount.com"
  dns_zone_name                   = "fabric.qip-dev.internal"
  managed_zone                    = "qip-dev-fabric"
  broker_internal_addresses       = ["10.0.20.10"]
  network_tags                    = ["qip-dev-tz-control-fabric"]
  qip_events_config               = "{}"
  partitions                      = 1
  sustained_peak_bytes_per_second = 1638400
  qip_fabricd_config              = "{}"
  deployment                      = "dev"
  google_tls_roots_path           = "/etc/qip/trust/google-roots.pem"
  admitted_peers                  = ["qip-dev-ledgerd.test-project.iam.gserviceaccount.com"]
  peer_accounts = {
    "qip-dev-ledgerd.test-project.iam.gserviceaccount.com" = {
      service_account = "qip-dev-ledgerd@test-project.iam.gserviceaccount.com"
      identity        = "ledger"
    }
  }
  workload_certificates = {
    ca_pool              = "projects/test-project/locations/us-east4/caPools/qip-dev-internal"
    certificate_template = "projects/test-project/locations/us-east4/certificateTemplates/qip-dev-workload"
    lifetime_secs        = 86400
    trust_roots_pem      = "-----BEGIN CERTIFICATE-----\nMIIB\n-----END CERTIFICATE-----\n"
  }
}

run "the_service_interface_is_off_by_default" {
  command = plan

  assert {
    condition     = length(google_compute_subnetwork.service_access) == 0 && length(google_compute_firewall.service_access_ingress) == 0 && length(google_compute_firewall.service_access_deny_egress) == 0 && length(google_compute_address.service_access) == 0
    error_message = "the broker has a service-network interface nobody enabled"
  }

  assert {
    condition     = length(google_compute_instance_template.event_fabric_broker[0].network_interface) == 1
    error_message = "the broker's template has a second interface while service_access is null"
  }
}

run "an_enabled_service_interface_admits_the_broker_port_from_the_two_clients_ranges_alone" {
  command = plan

  variables {
    service_access = {
      network_id     = "projects/test-project/global/networks/service"
      subnet_cidr    = "10.0.40.0/28"
      addresses      = { "10.0.20.10" = "10.0.40.2" }
      client_ranges  = ["10.0.32.0/24", "10.0.34.0/24"]
      occupied_cidrs = ["10.0.36.0/24", "10.0.35.0/24", "10.0.16.0/26"]
    }
  }

  assert {
    condition     = length(google_compute_instance_template.event_fabric_broker[0].network_interface) == 2 && length(google_compute_subnetwork.service_access) == 1 && google_compute_subnetwork.service_access[0].ip_cidr_range == "10.0.40.0/28"
    error_message = "the broker's service-network interface or its subnet is not planned"
  }

  assert {
    condition     = toset(google_compute_firewall.service_access_ingress[0].source_ranges) == toset(["10.0.32.0/24", "10.0.34.0/24"]) && !contains(google_compute_firewall.service_access_ingress[0].source_ranges, "0.0.0.0/0")
    error_message = "the service-network ingress rule admits something other than the two clients' ranges"
  }

  assert {
    condition     = one(google_compute_firewall.service_access_ingress[0].allow).protocol == "tcp" && toset(one(google_compute_firewall.service_access_ingress[0].allow).ports) == toset([tostring(var.broker_port)])
    error_message = "the service-network ingress rule admits something other than TCP on the broker port"
  }

  assert {
    condition     = google_compute_firewall.service_access_deny_egress[0].priority == 900 && google_compute_firewall.service_access_deny_egress[0].priority < google_compute_firewall.service_access_ingress[0].priority && google_compute_instance_template.event_fabric_broker[0].can_ip_forward == false
    error_message = "the broker may originate on the service network, or it forwards"
  }
}

run "a_service_subnet_wider_than_a_slash_28_is_refused" {
  command = plan

  variables {
    service_access = {
      network_id     = "projects/test-project/global/networks/service"
      subnet_cidr    = "10.0.40.0/26"
      addresses      = { "10.0.20.10" = "10.0.40.10" }
      client_ranges  = ["10.0.32.0/24", "10.0.34.0/24"]
      occupied_cidrs = ["10.0.36.0/24", "10.0.35.0/24", "10.0.16.0/26"]
    }
  }

  expect_failures = [var.service_access]
}

run "a_service_subnet_overlapping_a_client_range_is_refused" {
  command = plan

  variables {
    service_access = {
      network_id     = "projects/test-project/global/networks/service"
      subnet_cidr    = "10.0.32.0/28"
      addresses      = { "10.0.20.10" = "10.0.32.2" }
      client_ranges  = ["10.0.32.0/24", "10.0.34.0/24"]
      occupied_cidrs = ["10.0.36.0/24", "10.0.35.0/24", "10.0.16.0/26"]
    }
  }

  expect_failures = [var.service_access]
}

run "a_service_subnet_overlapping_an_occupied_range_is_refused" {
  command = plan

  variables {
    service_access = {
      network_id     = "projects/test-project/global/networks/service"
      subnet_cidr    = "10.0.36.0/28"
      addresses      = { "10.0.20.10" = "10.0.36.2" }
      client_ranges  = ["10.0.32.0/24", "10.0.34.0/24"]
      occupied_cidrs = ["10.0.36.0/24", "10.0.35.0/24", "10.0.16.0/26"]
    }
  }

  expect_failures = [var.service_access]
}

run "a_wide_client_range_is_refused" {
  command = plan

  variables {
    service_access = {
      network_id     = "projects/test-project/global/networks/service"
      subnet_cidr    = "10.0.40.0/28"
      addresses      = { "10.0.20.10" = "10.0.40.2" }
      client_ranges  = ["10.0.0.0/8"]
      occupied_cidrs = ["10.0.36.0/24", "10.0.35.0/24", "10.0.16.0/26"]
    }
  }

  expect_failures = [var.service_access]
}

run "the_default_route_as_a_client_is_refused" {
  command = plan

  variables {
    service_access = {
      network_id     = "projects/test-project/global/networks/service"
      subnet_cidr    = "10.0.40.0/28"
      addresses      = { "10.0.20.10" = "10.0.40.2" }
      client_ranges  = ["0.0.0.0/0"]
      occupied_cidrs = ["10.0.36.0/24", "10.0.35.0/24", "10.0.16.0/26"]
    }
  }

  expect_failures = [var.service_access]
}

run "three_interfaces_on_a_two_vcpu_machine_are_refused" {
  command = plan

  variables {
    machine_type = "c4-standard-2"
    service_access = {
      network_id     = "projects/test-project/global/networks/service"
      subnet_cidr    = "10.0.40.0/28"
      addresses      = { "10.0.20.10" = "10.0.40.2" }
      client_ranges  = ["10.0.32.0/24", "10.0.34.0/24"]
      occupied_cidrs = ["10.0.36.0/24", "10.0.35.0/24", "10.0.16.0/26"]
    }
    reflex_access = {
      network_id            = "projects/test-project/global/networks/reflex"
      subnet_cidr           = "10.67.16.0/28"
      addresses             = { "10.0.20.10" = "10.67.16.10" }
      node_service_accounts = ["qip-dev-exec-newyork-1@test-project.iam.gserviceaccount.com"]
      node_subnet_cidrs     = ["10.67.0.0/20"]
    }
  }

  expect_failures = [google_compute_instance_from_template.event_fabric_broker]
}

run "three_interfaces_on_a_four_vcpu_machine_plan" {
  command = plan

  variables {
    machine_type = "c4-standard-4"
    service_access = {
      network_id     = "projects/test-project/global/networks/service"
      subnet_cidr    = "10.0.40.0/28"
      addresses      = { "10.0.20.10" = "10.0.40.2" }
      client_ranges  = ["10.0.32.0/24", "10.0.34.0/24"]
      occupied_cidrs = ["10.0.36.0/24", "10.0.35.0/24", "10.0.16.0/26"]
    }
    reflex_access = {
      network_id            = "projects/test-project/global/networks/reflex"
      subnet_cidr           = "10.67.16.0/28"
      addresses             = { "10.0.20.10" = "10.67.16.10" }
      node_service_accounts = ["qip-dev-exec-newyork-1@test-project.iam.gserviceaccount.com"]
      node_subnet_cidrs     = ["10.67.0.0/20"]
    }
  }

  assert {
    condition     = length(google_compute_instance_template.event_fabric_broker[0].network_interface) == 3
    error_message = "the broker does not plan its three interfaces on a four-vCPU machine"
  }
}
