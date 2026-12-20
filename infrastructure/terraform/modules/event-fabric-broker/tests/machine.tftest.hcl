# W4.2: the broker is a machine, not only a template.
#
# Until this harness the module declared an instance template and two DNS
# records and no instance, so `enabled = true` published a name for an
# address no machine held, and the template's startup script named a
# journal device (`/dev/sdb`) the template did not declare. Mocked
# provider, `command = plan`: no credential, no project.

mock_provider "google" {}

variables {
  # The managed log needs the proxy it reaches Spanner through (R12-OBS-9146).
  egress_bootstrap = file("../../../egress/envoy.yaml")
  egress_endpoint  = "http://127.0.0.1:9101"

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

run "an_enabled_broker_with_a_zone_is_one_machine_on_its_stable_address" {
  command = plan

  assert {
    condition     = length(google_compute_instance_from_template.event_fabric_broker) == 1
    error_message = "One address and a zone were given and the plan does not create exactly one broker machine."
  }

  assert {
    condition     = google_compute_instance_from_template.event_fabric_broker["10.0.20.10"].network_interface[0].network_ip == "10.0.20.10"
    error_message = "The broker machine is not on the address the A record names."
  }

  assert {
    condition     = length(google_compute_instance_from_template.event_fabric_broker["10.0.20.10"].network_interface[0].access_config) == 0
    error_message = "The broker machine has an external address (FABRIC-089)."
  }
}

run "the_template_declares_the_journal_disk_its_script_mounts" {
  command = plan

  # By position: the boot disk's device name is chosen by Google at apply,
  # so a filter over both disks cannot be evaluated at plan. The journal is
  # the second disk the template declares.
  assert {
    condition = (
      length(google_compute_instance_template.event_fabric_broker[0].disk) == 2
      && google_compute_instance_template.event_fabric_broker[0].disk[1].device_name == "qip-journal"
      && !google_compute_instance_template.event_fabric_broker[0].disk[1].boot
      && !google_compute_instance_template.event_fabric_broker[0].disk[1].auto_delete
    )
    error_message = "The template declares no persistent `qip-journal` disk, so the journal device the script mounts does not exist."
  }

  assert {
    condition     = strcontains(google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"], "/dev/disk/by-id/google-qip-journal")
    error_message = "The startup script does not mount the disk the template declares."
  }

  assert {
    condition     = contains(google_compute_instance_template.event_fabric_broker[0].tags, "qip-dev-tz-control-fabric")
    error_message = "The broker does not carry its trust zone's tag, so the zone's firewall rules do not apply to it."
  }
}

run "no_zone_is_no_machine" {
  command = plan

  variables {
    zone = ""
  }

  assert {
    condition     = length(google_compute_instance_from_template.event_fabric_broker) == 0
    error_message = "A broker machine was planned with no zone named."
  }
}

# RF1 on the local fabric: a second address with no managed log is a second
# writer of one chain.
run "a_second_broker_is_refused_under_rf1" {
  command = plan

  variables {
    broker_internal_addresses = ["10.0.20.10", "10.0.20.11"]
  }

  expect_failures = [var.broker_internal_addresses]
}

# FABRIC-8096, ADR 0111: two to three instances per region behind the
# Spanner lease are admitted, and each is told the lease it contends for.
run "three_brokers_behind_the_spanner_lease_are_three_machines" {
  command = plan

  variables {
    broker_internal_addresses = ["10.0.20.10", "10.0.20.11", "10.0.20.12"]
    managed_log = {
      spanner_database = "projects/test-project/instances/qip-dev/databases/fabric"
    }
    broker_zones = {
      "10.0.20.10" = "us-east4-a"
      "10.0.20.11" = "us-east4-b"
      "10.0.20.12" = "us-east4-c"
    }
  }

  assert {
    condition     = length(google_compute_instance_from_template.event_fabric_broker) == 3
    error_message = "Three addresses behind the managed log did not plan three machines."
  }

  assert {
    condition = alltrue([
      for line in [
        "\nQIP_EVENT_FABRIC_MANAGED_LOG=spanner\n",
        "\nQIP_EVENT_FABRIC_SPANNER_DATABASE=projects/test-project/instances/qip-dev/databases/fabric\n",
        "\nQIP_EVENT_FABRIC_LEASE_TTL_MS=10000\n",
        "\nQIP_EVENT_FABRIC_REGION=us-east4\n",
        "\nQIP_EVENT_FABRIC_INSTANCE=$instance_name\n",
      ] : strcontains(google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"], line)
    ])
    error_message = "The brokers are not told the managed log and the lease they contend for."
  }
}

run "a_fourth_broker_in_a_region_is_refused" {
  command = plan

  variables {
    broker_internal_addresses = ["10.0.20.10", "10.0.20.11", "10.0.20.12", "10.0.20.13"]
    managed_log = {
      spanner_database = "projects/test-project/instances/qip-dev/databases/fabric"
    }
  }

  expect_failures = [var.broker_internal_addresses]
}

# Items 8 and 10: what qip-fabricd refuses to start without outside `local`.
run "the_broker_is_told_its_deployment_its_certificate_and_whom_it_admits" {
  command = plan

  assert {
    condition = alltrue([
      for line in [
        "\nQIP_DEPLOYMENT=dev\n",
        "\nQIP_TLS_MODE=cas\n",
        "\nQIP_CAS_CA_POOL=projects/test-project/locations/us-east4/caPools/qip-dev-internal\n",
        "\nQIP_CAS_CERTIFICATE_TEMPLATE=projects/test-project/locations/us-east4/certificateTemplates/qip-dev-workload\n",
        "\nQIP_CAS_LIFETIME_SECS=86400\n",
        "\nQIP_TLS_TRUST_ROOTS_PATH=/etc/qip/tls-trust-roots.pem\n",
        "\nQIP_GOOGLE_TLS_ROOTS_PATH=/etc/qip/trust/google-roots.pem\n",
        "\nQIP_EVENT_FABRIC_ADMITTED_PEERS=qip-dev-ledgerd.test-project.iam.gserviceaccount.com\n",
      ] : strcontains(google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"], line)
    ])
    error_message = "The broker's environment file lacks a variable qip-fabricd refuses to start without."
  }

  # The local fabric's single broker names no lease.
  assert {
    condition     = !strcontains(google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"], "QIP_EVENT_FABRIC_MANAGED_LOG")
    error_message = "A single local broker was told a managed log nobody configured."
  }
}

run "a_broker_admitting_nobody_by_name_is_refused" {
  command = plan

  variables {
    admitted_peers = []
  }

  expect_failures = [var.admitted_peers]
}

run "an_admitted_peer_that_is_not_a_service_account_san_is_refused" {
  command = plan

  variables {
    admitted_peers = ["qip-dev-ledgerd.test-project.iam.gserviceaccount.com,evil.example.com"]
  }

  expect_failures = [var.admitted_peers]
}

run "a_broker_deployed_as_local_is_refused" {
  command = plan

  variables {
    deployment = "local"
  }

  expect_failures = [var.deployment]
}

run "a_journal_device_carrying_shell_syntax_is_refused" {
  command = plan

  variables {
    qip_storage_journal_device = "/dev/sdb; reboot"
  }

  expect_failures = [var.qip_storage_journal_device]
}

# R12-OBS-9146: the health port the Ops Agent scrapes is never the protocol's
# own. qip-fabricd refuses to serve health on the listen address, so a module
# that let the two be equal would render a broker that cannot start.
run "a_health_port_equal_to_the_broker_port_is_refused" {
  command = plan

  variables {
    health_port = 9200
  }

  expect_failures = [var.health_port]
}

run "the_default_health_port_is_rendered_into_the_startup_script_and_admitted" {
  command = plan

  assert {
    condition     = strcontains(google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"], "QIP_EVENT_FABRIC_HEALTH_LISTEN=127.0.0.1:9201")
    error_message = "The startup script does not give qip-fabricd the loopback health address from health_port."
  }
}

# FABRIC-8097: the journal every acknowledgement fsyncs to is sized for
# throughput, not only for capacity. Before this run the disk declared a type
# and a size and nothing else, so its IOPS and throughput were whatever Google
# derived from 100 GB. Positional for the reason the journal-disk run gives.
run "the_journal_disk_is_provisioned_for_iops_and_throughput" {
  command = plan

  variables {
    journal_provisioned_iops             = 6000
    journal_provisioned_throughput_mibps = 400
  }

  assert {
    condition = (
      google_compute_instance_template.event_fabric_broker[0].disk[1].device_name == "qip-journal"
      && google_compute_instance_template.event_fabric_broker[0].disk[1].provisioned_iops == 6000
      && google_compute_instance_template.event_fabric_broker[0].disk[1].provisioned_throughput == 400
    )
    error_message = "The journal disk does not carry the IOPS and throughput the module was given."
  }
}

run "a_journal_throughput_outside_the_hyperdisk_range_is_refused" {
  command = plan

  variables {
    journal_provisioned_throughput_mibps = 100
  }

  expect_failures = [var.journal_provisioned_throughput_mibps]
}

run "provisioned_journal_performance_on_a_persistent_disk_type_is_refused" {
  command = plan

  variables {
    disk_type = "pd-balanced"
  }

  expect_failures = [var.disk_type]
}

# FABRIC-8099: every broker address is a reserved INTERNAL address in the
# broker's subnet, and the machine takes its address from that reservation
# rather than from the literal, so a replaced machine cannot leave the name
# pointing at an address anything else may claim.
run "each_broker_address_is_a_reserved_internal_address_the_machine_takes" {
  command = plan

  variables {
    broker_internal_addresses = ["10.0.20.10", "10.0.20.11", "10.0.20.12"]
    managed_log = {
      spanner_database = "projects/test-project/instances/qip-dev/databases/fabric"
    }
    broker_zones = {
      "10.0.20.10" = "us-east4-a"
      "10.0.20.11" = "us-east4-b"
      "10.0.20.12" = "us-east4-c"
    }
  }

  assert {
    condition     = length(google_compute_address.event_fabric_broker) == 3
    error_message = "Three broker addresses were given and the plan does not reserve three."
  }

  assert {
    condition = alltrue([
      for address, reserved in google_compute_address.event_fabric_broker :
      reserved.address_type == "INTERNAL"
      && reserved.address == address
      && reserved.subnetwork == "projects/test-project/regions/us-east4/subnetworks/control-fabric"
    ])
    error_message = "A broker address is not reserved as INTERNAL in the broker's subnet."
  }

  assert {
    condition = alltrue([
      for address, machine in google_compute_instance_from_template.event_fabric_broker :
      machine.network_interface[0].network_ip == google_compute_address.event_fabric_broker[address].address
      && length(machine.network_interface[0].access_config) == 0
    ])
    error_message = "A broker machine is not on its reserved address, or has an external one."
  }
}

# FABRIC-008/7011: three brokers behind the lease sit in three zones, so one
# zone's outage leaves two of them.
run "three_brokers_are_placed_in_three_zones" {
  command = plan

  variables {
    broker_internal_addresses = ["10.0.20.10", "10.0.20.11", "10.0.20.12"]
    managed_log = {
      spanner_database = "projects/test-project/instances/qip-dev/databases/fabric"
    }
    broker_zones = {
      "10.0.20.10" = "us-east4-a"
      "10.0.20.11" = "us-east4-b"
      "10.0.20.12" = "us-east4-c"
    }
  }

  assert {
    condition = (
      length(google_compute_instance_from_template.event_fabric_broker) == 3
      && length(distinct([for machine in google_compute_instance_from_template.event_fabric_broker : machine.zone])) == 3
      && google_compute_instance_from_template.event_fabric_broker["10.0.20.11"].zone == "us-east4-b"
    )
    error_message = "Three brokers were named into three zones and the plan does not place one in each."
  }
}

# Two brokers in one zone are refused: the zone's loss would be both.
run "two_brokers_in_one_zone_are_refused" {
  command = plan

  variables {
    broker_internal_addresses = ["10.0.20.10", "10.0.20.11"]
    managed_log = {
      spanner_database = "projects/test-project/instances/qip-dev/databases/fabric"
    }
  }

  expect_failures = [google_compute_instance_from_template.event_fabric_broker]
}

run "a_broker_zone_outside_the_region_is_refused" {
  command = plan

  variables {
    broker_zones = {
      "10.0.20.10" = "europe-west2-a"
    }
  }

  expect_failures = [google_compute_instance_from_template.event_fabric_broker]
}

# FABRIC-8096: the broker shape is C4 or C4D.
run "a_c3_broker_shape_is_refused" {
  command = plan

  variables {
    machine_type = "c3-standard-4"
  }

  expect_failures = [var.machine_type]
}

# R12-FABRIC-10026: the journal persists on a Hyperdisk, and Local SSD is
# cache only. The run above proves a second, non-boot, kept disk exists; it
# says nothing of what that disk is made of, and a journal on a local SSD
# vanishes with the host that held it while every other assertion holds.
run "the_journal_disk_is_a_persistent_hyperdisk" {
  command = plan

  assert {
    condition = (
      startswith(google_compute_instance_template.event_fabric_broker[0].disk[1].disk_type, "hyperdisk-")
      && google_compute_instance_template.event_fabric_broker[0].disk[1].device_name == "qip-journal"
    )
    error_message = "The journal disk the template declares is not a Hyperdisk, so the broker's journal is not on persistent provisioned storage."
  }
}

# A standard persistent disk is refused by
# provisioned_journal_performance_on_a_persistent_disk_type_is_refused above.
run "a_local_ssd_journal_is_refused" {
  command = plan

  variables {
    disk_type = "local-ssd"
  }

  expect_failures = [var.disk_type]
}

# R12-FINOPS-10028: each broker holds a specific reservation in its own zone and
# consumes it by name. A reservation nothing consumes is billed for nothing and
# an instance that names none takes on-demand capacity a stockout can refuse.
run "each_broker_holds_a_specific_reservation_in_its_zone_and_consumes_it" {
  command = plan

  assert {
    condition     = length(google_compute_reservation.event_fabric_broker) == 1
    error_message = "one broker address plans no single capacity reservation"
  }

  assert {
    condition     = google_compute_reservation.event_fabric_broker["10.0.20.10"].zone == "us-east4-a"
    error_message = "the reservation is not in the broker's zone, so it holds capacity nothing can use"
  }

  assert {
    condition     = google_compute_reservation.event_fabric_broker["10.0.20.10"].specific_reservation_required == true
    error_message = "the reservation admits any matching instance in the project"
  }

  assert {
    condition     = google_compute_reservation.event_fabric_broker["10.0.20.10"].specific_reservation[0].count == 1
    error_message = "the reservation does not hold exactly the one machine the address names"
  }

  assert {
    condition     = google_compute_reservation.event_fabric_broker["10.0.20.10"].specific_reservation[0].instance_properties[0].machine_type == "c4-standard-4"
    error_message = "the reservation holds a different machine type from the one the template boots"
  }

  assert {
    condition     = google_compute_instance_from_template.event_fabric_broker["10.0.20.10"].reservation_affinity[0].type == "SPECIFIC_RESERVATION"
    error_message = "the broker's affinity is not SPECIFIC_RESERVATION"
  }

  assert {
    condition     = google_compute_instance_from_template.event_fabric_broker["10.0.20.10"].reservation_affinity[0].specific_reservation[0].key == "compute.googleapis.com/reservation-name"
    error_message = "the affinity key is not the one Compute reads, so the reservation is never consumed"
  }

  assert {
    condition     = contains(google_compute_instance_from_template.event_fabric_broker["10.0.20.10"].reservation_affinity[0].specific_reservation[0].values, google_compute_reservation.event_fabric_broker["10.0.20.10"].name)
    error_message = "the broker's affinity names a reservation other than the one declared for it"
  }
}

run "a_broker_with_two_addresses_in_two_zones_holds_one_reservation_in_each_zone" {
  command = plan

  variables {
    managed_log = {
      spanner_database = "projects/test-project/instances/qip-dev/databases/fabric"
    }
    broker_internal_addresses = ["10.0.20.10", "10.0.20.11"]
    broker_zones              = { "10.0.20.10" = "us-east4-a", "10.0.20.11" = "us-east4-b" }
  }

  assert {
    condition     = length(google_compute_reservation.event_fabric_broker) == 2
    error_message = "two brokers do not plan two reservations"
  }

  assert {
    condition     = google_compute_reservation.event_fabric_broker["10.0.20.10"].name != google_compute_reservation.event_fabric_broker["10.0.20.11"].name
    error_message = "two brokers' reservations share a name"
  }

  assert {
    condition = alltrue([
      for address in ["10.0.20.10", "10.0.20.11"] :
      contains(google_compute_instance_from_template.event_fabric_broker[address].reservation_affinity[0].specific_reservation[0].values, google_compute_reservation.event_fabric_broker[address].name)
    ])
    error_message = "a broker's affinity names a reservation other than its own"
  }

  assert {
    condition = alltrue([
      for address in ["10.0.20.10", "10.0.20.11"] :
      google_compute_instance_from_template.event_fabric_broker[address].zone == google_compute_reservation.event_fabric_broker[address].zone
    ])
    error_message = "a broker runs in a different zone from its own reservation"
  }

  assert {
    condition = (
      google_compute_reservation.event_fabric_broker["10.0.20.10"].zone == "us-east4-a"
      && google_compute_reservation.event_fabric_broker["10.0.20.11"].zone == "us-east4-b"
    )
    error_message = "a reservation is not in its own broker's zone"
  }
}

run "a_disabled_module_plans_no_reservation" {
  command = plan

  variables {
    enabled = false
  }

  assert {
    condition     = length(google_compute_reservation.event_fabric_broker) == 0
    error_message = "a disabled fabric reserves capacity for no machine"
  }
}

# R12-OBS-9146, R12-FABRIC-7136 (c): the managed log's one outbound path. A
# broker that takes a Spanner lease through a client with no TLS and no route
# can only refuse to start, so the plan refuses it; with the proxy given, the
# script writes the loopback endpoint, the metadata-server credential and the
# proxy unit, and a broker with no managed log carries none of them.
run "a_managed_log_with_no_egress_proxy_is_refused" {
  command = plan

  variables {
    managed_log = {
      spanner_database = "projects/test-project/instances/qip-dev/databases/fabric"
    }
    egress_bootstrap = null
    egress_endpoint  = null
  }

  expect_failures = [google_compute_instance_from_template.event_fabric_broker]
}

run "a_managed_log_broker_runs_the_egress_proxy_and_reaches_spanner_through_it" {
  command = plan

  variables {
    managed_log = {
      spanner_database = "projects/test-project/instances/qip-dev/databases/fabric"
    }
  }

  assert {
    condition = alltrue([
      for line in [
        "\nQIP_GCP_ENDPOINT=http://127.0.0.1:9101\n",
        "\nQIP_GCP_METADATA_SERVER=1\n",
        "/usr/local/bin/envoy -c /etc/qip/egress/envoy.yaml",
        "systemctl enable --now qip-egress.service",
      ] : strcontains(google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"], line)
    ])
    error_message = "A managed-log broker's script does not write the loopback endpoint, the metadata credential and the proxy unit."
  }
}

run "a_broker_without_a_managed_log_carries_no_egress_proxy" {
  command = plan

  assert {
    condition = alltrue([
      for line in ["QIP_GCP_ENDPOINT=", "qip-egress.service", "QIP_GCP_METADATA_SERVER"] :
      !strcontains(google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"], line)
    ])
    error_message = "A broker with no managed log has an outbound proxy it does not need."
  }
}

# R12-FABRIC-9182: qip-fabricd requires QIP_EVENT_FABRIC_PARTITIONS and refuses
# to start without it; the template wrote none until 2026-12-19.
run "the_broker_is_told_how_many_partitions_each_stream_has" {
  command = plan

  assert {
    condition     = strcontains(google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"], "\nQIP_EVENT_FABRIC_PARTITIONS=1\n")
    error_message = "The broker's environment file does not state its partition count, so qip-fabricd refuses to start."
  }
}

# Reader r105 (R12-FABRIC-9182): the run above pins only the default count of
# one, which a template that hard-coded 1 would also render. A count other
# than one shows the value reaches the broker's environment from the
# variable. Mutation (fired 2026-12-19): `QIP_EVENT_FABRIC_PARTITIONS=1` in
# place of `${partitions}` in startup.sh.tftpl fails this run.
run "the_broker_is_told_a_partition_count_other_than_one" {
  command = plan

  variables {
    partitions = 4
  }

  assert {
    condition     = strcontains(google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"], "\nQIP_EVENT_FABRIC_PARTITIONS=4\n")
    error_message = "The broker's environment file does not carry the partition count it was given."
  }

  assert {
    condition     = !strcontains(google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"], "\nQIP_EVENT_FABRIC_PARTITIONS=1\n")
    error_message = "The broker's environment file states a partition count other than the one it was given."
  }
}

run "zero_partitions_are_refused" {
  command = plan

  variables {
    partitions = 0
  }

  expect_failures = [var.partitions]
}

# Reader r109 (R12-FABRIC-9182): zero_partitions_are_refused holds only the
# floor of the partitions validation. The three runs below hold its other two
# clauses and the edge of the range, so a validation narrowed or widened at
# either end fails here rather than reaching qip-fabricd, which refuses a
# count outside 1 to 1024 at start-up and leaves the region with no broker.
# Mutations, each fired on 2026-12-20 against variables.tf's partitions
# condition and restored byte for byte:
#   - the `var.partitions == floor(var.partitions)` clause dropped fails
#     a_fractional_partition_count_is_refused;
#   - `var.partitions <= 1024` widened to `<= 2048` fails
#     partitions_past_the_ceiling_are_refused;
#   - `var.partitions <= 1024` narrowed to `< 1024` fails
#     the_largest_accepted_partition_count_is_admitted.
run "partitions_past_the_ceiling_are_refused" {
  command = plan

  variables {
    partitions = 1025
  }

  expect_failures = [var.partitions]
}

run "a_fractional_partition_count_is_refused" {
  command = plan

  variables {
    partitions = 2.5
  }

  expect_failures = [var.partitions]
}

run "the_largest_accepted_partition_count_is_admitted" {
  command = plan

  variables {
    partitions = 1024
  }

  assert {
    condition     = strcontains(google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"], "\nQIP_EVENT_FABRIC_PARTITIONS=1024\n")
    error_message = "A partition count of 1024, the largest qip-fabricd accepts, did not reach the broker's environment file."
  }
}

# Decision 33.137: any single broker carries the region's full sustained peak
# at or below 50% utilisation. The catalogue's four streams sum to 1,638,400
# B/s; the default journal throughput of 140 MiB/s is 146,800,640 B/s, so the
# good plan sits at about 2% and is admitted, and a peak over half the
# provisioned throughput is refused.
run "a_peak_within_half_the_journal_throughput_is_admitted" {
  command = plan

  variables {
    sustained_peak_bytes_per_second = 73400320
  }
}

run "a_peak_over_half_the_journal_throughput_is_refused" {
  command = plan

  variables {
    sustained_peak_bytes_per_second = 73400321
  }

  expect_failures = [var.sustained_peak_bytes_per_second]
}

run "a_zero_peak_is_refused_rather_than_read_as_unlimited_headroom" {
  command = plan

  variables {
    sustained_peak_bytes_per_second = 0
  }

  expect_failures = [var.sustained_peak_bytes_per_second]
}

# Decision 33.479, withdrawing 33.471's division by the broker count: one
# surviving broker carries the whole peak at half its journal, so three
# brokers admit exactly what one does. A peak of 100,000,000 B/s is
# 200,000,000 against one journal's 146,800,640 B/s (140 MiB/s) and is
# refused at one broker and at three alike; 73,400,320 B/s, half of one
# journal, is admitted at three and plans three machines.
#
# Mutation (fired 2026-12-19): put `* length(var.broker_internal_addresses)`
# back on the right of the comparison. `three_brokers_are_refused_a_peak_one_survivor_cannot_carry`
# fails with "Missing expected failure", because three brokers then admit
# what a lone survivor cannot carry.
# Mutation (fired 2026-12-19): change `* 2` to `* 1`.
# `a_peak_over_half_the_journal_throughput_is_refused` fails with "Missing
# expected failure", and the runs after it are skipped.
run "one_broker_is_refused_a_peak_over_half_its_journal" {
  command = plan

  variables {
    sustained_peak_bytes_per_second = 100000000
  }

  expect_failures = [var.sustained_peak_bytes_per_second]
}

run "three_brokers_are_refused_a_peak_one_survivor_cannot_carry" {
  command = plan

  variables {
    sustained_peak_bytes_per_second = 100000000
    broker_internal_addresses       = ["10.0.20.10", "10.0.20.11", "10.0.20.12"]
    managed_log = {
      spanner_database = "projects/test-project/instances/qip-dev/databases/fabric"
    }
    broker_zones = {
      "10.0.20.10" = "us-east4-a"
      "10.0.20.11" = "us-east4-b"
      "10.0.20.12" = "us-east4-c"
    }
  }

  expect_failures = [var.sustained_peak_bytes_per_second]
}

run "three_brokers_admit_the_peak_one_survivor_carries_at_half" {
  command = plan

  variables {
    sustained_peak_bytes_per_second = 73400320
    broker_internal_addresses       = ["10.0.20.10", "10.0.20.11", "10.0.20.12"]
    managed_log = {
      spanner_database = "projects/test-project/instances/qip-dev/databases/fabric"
    }
    broker_zones = {
      "10.0.20.10" = "us-east4-a"
      "10.0.20.11" = "us-east4-b"
      "10.0.20.12" = "us-east4-c"
    }
  }

  assert {
    condition     = length(google_compute_instance_from_template.event_fabric_broker) == 3
    error_message = "Three brokers at a peak one survivor carries at half its journal did not plan three machines."
  }
}

# Reader r104: the same refusal at a different journal throughput, so a
# broker-count factor in any spelling is caught by behaviour and not only by
# the acceptance test's text. At 280 MiB/s half of one journal is 146,800,640
# B/s: admitted at three brokers, and one byte more refused at three.
#
# Mutation (fired 2026-12-19): apply the broker count only above 140 MiB/s,
# `* (var.journal_provisioned_throughput_mibps > 140 ? length(var.broker_internal_addresses) : 1)`,
# which every 140 MiB/s run admits.
# `three_brokers_at_280_mibps_are_refused_one_byte_over_half_a_journal`
# fails with "Missing expected failure" (55 passed, 1 failed, 1 skipped).
run "three_brokers_at_280_mibps_admit_half_a_journal" {
  command = plan

  variables {
    sustained_peak_bytes_per_second      = 146800640
    journal_provisioned_throughput_mibps = 280
    broker_internal_addresses            = ["10.0.20.10", "10.0.20.11", "10.0.20.12"]
    managed_log = {
      spanner_database = "projects/test-project/instances/qip-dev/databases/fabric"
    }
    broker_zones = {
      "10.0.20.10" = "us-east4-a"
      "10.0.20.11" = "us-east4-b"
      "10.0.20.12" = "us-east4-c"
    }
  }

  assert {
    condition     = length(google_compute_instance_from_template.event_fabric_broker) == 3
    error_message = "Three brokers at half of one 280 MiB/s journal did not plan three machines."
  }
}

run "three_brokers_at_280_mibps_are_refused_one_byte_over_half_a_journal" {
  command = plan

  variables {
    sustained_peak_bytes_per_second      = 146800641
    journal_provisioned_throughput_mibps = 280
    broker_internal_addresses            = ["10.0.20.10", "10.0.20.11", "10.0.20.12"]
    managed_log = {
      spanner_database = "projects/test-project/instances/qip-dev/databases/fabric"
    }
    broker_zones = {
      "10.0.20.10" = "us-east4-a"
      "10.0.20.11" = "us-east4-b"
      "10.0.20.12" = "us-east4-c"
    }
  }

  expect_failures = [var.sustained_peak_bytes_per_second]
}

run "no_broker_with_a_declared_catalogue_is_refused" {
  command = plan

  variables {
    broker_internal_addresses = []
  }

  # The address list's own validation refuses an empty list before the
  # headroom check is evaluated: Terraform skips a validation whose other
  # variable is itself invalid. So the refusal a person sees, and the one
  # this run holds, is the empty list's, whatever the catalogue declares.
  # This run is the whole of the zero-broker guarantee since reader r105:
  # the headroom check no longer carries a clause for it, because that
  # clause could never be evaluated. Mutation (fired 2026-12-19): deleting
  # the address list's `length(var.broker_internal_addresses) > 0`
  # validation fails this run.
  expect_failures = [var.broker_internal_addresses]
}

# Decision 33.268 (R12-SEC-8100): the broker is given the committed
# SAN-to-account table and told where it is; an empty table, a malformed name
# and two names for one identity are each refused at plan, where the broker
# would refuse them at start.
run "the_peer_table_is_written_and_named_to_the_broker" {
  command = plan

  assert {
    condition = alltrue([
      strcontains(google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"], "/etc/qip/fabricd-peer-accounts"),
      strcontains(google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"], base64encode("qip-dev-ledgerd.test-project.iam.gserviceaccount.com qip-dev-ledgerd@test-project.iam.gserviceaccount.com ledger\n")),
    ])
    error_message = "The broker is not given the committed SAN-to-account table."
  }
}

run "an_empty_peer_table_is_refused" {
  command = plan

  variables {
    peer_accounts = {}
  }

  expect_failures = [var.peer_accounts]
}

run "two_certificate_names_for_one_identity_are_refused" {
  command = plan

  variables {
    peer_accounts = {
      "qip-dev-ledgerd.test-project.iam.gserviceaccount.com" = {
        service_account = "qip-dev-ledgerd@test-project.iam.gserviceaccount.com"
        identity        = "ledger"
      }
      "qip-dev-fastbrain.test-project.iam.gserviceaccount.com" = {
        service_account = "qip-dev-fastbrain@test-project.iam.gserviceaccount.com"
        identity        = "ledger"
      }
    }
  }

  expect_failures = [var.peer_accounts]
}

run "a_certificate_name_carrying_a_newline_is_refused" {
  command = plan

  variables {
    peer_accounts = {
      "qip-dev-ledgerd.test-project.iam.gserviceaccount.com\nsecond-row" = {
        service_account = "qip-dev-ledgerd@test-project.iam.gserviceaccount.com"
        identity        = "ledger"
      }
    }
  }

  expect_failures = [var.peer_accounts]
}
