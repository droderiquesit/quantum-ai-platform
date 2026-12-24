# Decision 33.524: the one shell door onto the broker.
#
# The post-deploy check of FABRIC-1027 reads the broker's /metrics over IAP
# SSH. The tree held one IAP rule, on the execution node, so the broker had no
# tcp:22 ingress and that read would have timed out on the deployed
# configuration. Mocked provider, `command = plan`: no credential, no project.
#
# Mutations: drop the rule (the exists run fails); widen the source range to
# 35.235.0.0/16 or add 0.0.0.0/0 (the source assertion fails); change the port
# to 2222 (the port assertion fails); target the zone's tag instead of the
# broker's own (the target assertion fails); drop the count (the disabled run
# fails).

mock_provider "google" {}

variables {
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

run "an_enabled_broker_admits_ssh_from_the_iap_range_alone_to_its_own_tag" {
  command = plan

  assert {
    condition     = length(google_compute_firewall.iap_ssh) == 1
    error_message = "An enabled broker has no IAP ssh rule, so the FABRIC-1027 read over IAP SSH times out."
  }

  assert {
    condition     = google_compute_firewall.iap_ssh[0].direction == "INGRESS" && google_compute_firewall.iap_ssh[0].network == "projects/test-project/global/networks/fabric"
    error_message = "The IAP ssh rule is not an ingress rule on the broker's network."
  }

  assert {
    condition     = one(google_compute_firewall.iap_ssh[0].allow).protocol == "tcp" && join(",", one(google_compute_firewall.iap_ssh[0].allow).ports) == "22"
    error_message = "The IAP ssh rule admits something other than tcp 22."
  }

  assert {
    condition     = join(",", google_compute_firewall.iap_ssh[0].source_ranges) == "35.235.240.0/20"
    error_message = "The IAP ssh rule's source is not exactly Google's IAP range, 35.235.240.0/20."
  }

  assert {
    condition     = join(",", google_compute_firewall.iap_ssh[0].target_tags) == "event-fabric-broker"
    error_message = "The IAP ssh rule does not target the broker's own tag alone, so it opens a shell door on other machines in the zone."
  }
}

run "an_enabled_broker_requires_os_login_for_its_iap_ssh_door" {
  command = plan

  assert {
    condition     = google_compute_instance_template.event_fabric_broker[0].metadata["enable-oslogin"] == "TRUE"
    error_message = "The broker template allows SSH without OS Login, so IAP SSH cannot authenticate the operator by identity."
  }

  assert {
    condition     = google_compute_instance_template.event_fabric_broker[0].metadata["block-project-ssh-keys"] == "true"
    error_message = "The broker template admits project-wide SSH keys; the only shell door is IAP with OS Login."
  }
}

run "a_disabled_broker_opens_no_shell_door" {
  command = plan

  variables {
    enabled = false
  }

  assert {
    condition     = length(google_compute_firewall.iap_ssh) == 0
    error_message = "A disabled broker still has an IAP ssh rule."
  }
}

# The rule is only as good as the machine it opens a door to: an enabled broker
# with no address is refused outright, so there is no plan in which the door
# exists and nothing stands behind it.
run "an_enabled_broker_with_no_address_is_refused_so_no_door_stands_alone" {
  command = plan

  variables {
    broker_internal_addresses = []
  }

  expect_failures = [var.broker_internal_addresses]
}
