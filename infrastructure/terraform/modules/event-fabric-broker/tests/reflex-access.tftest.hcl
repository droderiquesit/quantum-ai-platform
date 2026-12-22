# R12-SEC-9128, decision 33.338: the broker's Reflex interface.
#
# Reflex and Fabric are unpeered VPCs (GCP-009); the node is on one and the
# broker on the other. This interface is the one admitted crossing: one small
# subnet the module owns, one port inbound from the execution nodes' service
# accounts, nothing outward, and no forwarding on the broker. Off by default.
#
# Mutations: set can_ip_forward = true (the forwarding assertions fail); add
# a source range to the ingress rule (the source assertion fails); widen its
# ports (the port assertion fails); lower the deny-egress rule below the
# allows (the priority assertion fails); drop the overlap validation (the
# overlap run's expected failure is missing).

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


run "the_reflex_interface_is_off_by_default_and_the_broker_never_forwards" {
  command = plan

  assert {
    condition     = length(google_compute_subnetwork.reflex_access) == 0 && length(google_compute_firewall.reflex_access_ingress) == 0 && length(google_compute_address.reflex_access) == 0
    error_message = "the broker has a Reflex interface nobody enabled"
  }

  assert {
    condition     = length(google_compute_instance_template.event_fabric_broker[0].network_interface) == 1
    error_message = "the broker's template has a second interface while reflex_access is null"
  }

  assert {
    condition     = google_compute_instance_template.event_fabric_broker[0].can_ip_forward == false
    error_message = "the broker forwards packets"
  }
}

run "an_enabled_reflex_interface_admits_the_broker_port_from_the_nodes_accounts_alone" {
  command = plan

  variables {
    reflex_access = {
      network_id            = "projects/test-project/global/networks/reflex"
      subnet_cidr           = "10.67.16.0/28"
      addresses             = { "10.0.20.10" = "10.67.16.10" }
      node_service_accounts = ["qip-dev-exec-newyork-1@test-project.iam.gserviceaccount.com"]
      node_subnet_cidrs     = ["10.67.0.0/20"]
    }
  }

  assert {
    condition     = google_compute_instance_template.event_fabric_broker[0].can_ip_forward == false
    error_message = "a broker with interfaces on two VPCs forwards packets; it would join Reflex to Fabric"
  }

  assert {
    condition     = google_compute_subnetwork.reflex_access[0].ip_cidr_range == "10.67.16.0/28" && google_compute_subnetwork.reflex_access[0].network == "projects/test-project/global/networks/reflex"
    error_message = "the broker-access subnet is not the declared range on the Reflex VPC"
  }

  assert {
    condition     = google_compute_instance_from_template.event_fabric_broker["10.0.20.10"].network_interface[1].network_ip == "10.67.16.10"
    error_message = "the broker's second interface is not on its reserved Reflex address"
  }

  assert {
    condition     = google_compute_instance_from_template.event_fabric_broker["10.0.20.10"].network_interface[0].network_ip == "10.0.20.10"
    error_message = "the broker's Fabric interface moved"
  }

  assert {
    condition = alltrue([
      for nic in google_compute_instance_from_template.event_fabric_broker["10.0.20.10"].network_interface : length(nic.access_config) == 0
    ])
    error_message = "an interface of the broker has an external address (FABRIC-089)"
  }

  assert {
    condition     = google_compute_firewall.reflex_access_ingress[0].direction == "INGRESS" && one(google_compute_firewall.reflex_access_ingress[0].allow).protocol == "tcp" && one(google_compute_firewall.reflex_access_ingress[0].allow).ports == tolist(["9200"])
    error_message = "the Reflex ingress admits something other than tcp on the broker port"
  }

  assert {
    condition     = tolist(google_compute_firewall.reflex_access_ingress[0].source_service_accounts) == tolist(["qip-dev-exec-newyork-1@test-project.iam.gserviceaccount.com"])
    error_message = "the Reflex ingress admits a source other than the execution nodes' accounts"
  }

  assert {
    condition     = length(coalesce(google_compute_firewall.reflex_access_ingress[0].source_ranges, [])) == 0 && length(coalesce(google_compute_firewall.reflex_access_ingress[0].source_tags, [])) == 0
    error_message = "the Reflex ingress admits a range or a tag; only service accounts may reach the broker port"
  }

  assert {
    condition     = tolist(google_compute_firewall.reflex_access_ingress[0].target_service_accounts) == tolist(["qip-dev-fabricd@test-project.iam.gserviceaccount.com"])
    error_message = "the Reflex ingress targets something other than the broker"
  }

  assert {
    condition     = google_compute_firewall.reflex_access_deny_egress[0].direction == "EGRESS" && one(google_compute_firewall.reflex_access_deny_egress[0].deny).protocol == "all" && tolist(google_compute_firewall.reflex_access_deny_egress[0].destination_ranges) == tolist(["0.0.0.0/0"])
    error_message = "the broker's Reflex interface may originate traffic"
  }

  assert {
    condition     = google_compute_firewall.reflex_access_deny_egress[0].priority < 1000 && google_compute_firewall.reflex_access_deny_egress[0].network == "projects/test-project/global/networks/reflex"
    error_message = "the deny-egress rule is not above the allows on the Reflex VPC"
  }
}

run "a_broker_access_range_overlapping_a_node_subnet_is_refused" {
  command = plan

  variables {
    reflex_access = {
      network_id            = "projects/test-project/global/networks/reflex"
      subnet_cidr           = "10.67.15.240/28"
      addresses             = { "10.0.20.10" = "10.67.15.250" }
      node_service_accounts = ["qip-dev-exec-newyork-1@test-project.iam.gserviceaccount.com"]
      node_subnet_cidrs     = ["10.67.0.0/20"]
    }
  }

  expect_failures = [var.reflex_access]
}

run "a_source_wider_than_a_service_account_is_refused" {
  command = plan

  variables {
    reflex_access = {
      network_id            = "projects/test-project/global/networks/reflex"
      subnet_cidr           = "10.67.16.0/28"
      addresses             = { "10.0.20.10" = "10.67.16.10" }
      node_service_accounts = ["10.67.0.0/16"]
      node_subnet_cidrs     = ["10.67.0.0/20"]
    }
  }

  expect_failures = [var.reflex_access]
}

run "a_broker_access_range_wider_than_a_slash_28_is_refused" {
  command = plan

  variables {
    reflex_access = {
      network_id            = "projects/test-project/global/networks/reflex"
      subnet_cidr           = "10.67.16.0/24"
      addresses             = { "10.0.20.10" = "10.67.16.10" }
      node_service_accounts = ["qip-dev-exec-newyork-1@test-project.iam.gserviceaccount.com"]
      node_subnet_cidrs     = ["10.67.0.0/20"]
    }
  }

  expect_failures = [var.reflex_access]
}

run "a_reflex_address_outside_the_broker_access_range_is_refused" {
  command = plan

  variables {
    reflex_access = {
      network_id            = "projects/test-project/global/networks/reflex"
      subnet_cidr           = "10.67.16.0/28"
      addresses             = { "10.0.20.10" = "10.67.17.10" }
      node_service_accounts = ["qip-dev-exec-newyork-1@test-project.iam.gserviceaccount.com"]
      node_subnet_cidrs     = ["10.67.0.0/20"]
    }
  }

  expect_failures = [var.reflex_access]
}

# R12-SEC-9128, round 53 pass 2: the broker listens on its Reflex address.
# Round 53 found the node's fabric URL naming the broker's Reflex address
# while the template bound qip-fabricd to network-interfaces/0, the Fabric
# interface, alone. The second listener is written from the second
# interface's own address, and only when that interface exists: a broker
# without one has no network-interfaces/1, and a read of it there would stop
# every Fabric-only broker at boot.
#
# Mutations: drop the `%{ if reflex_access ~}` around the Reflex read (the
# first run's absence assertion fails); drop the listener line (the second
# run's listener assertion fails); point the read at network-interfaces/0
# (the second run's interface assertion fails).

run "a_broker_without_the_reflex_interface_neither_reads_nor_listens_on_one" {
  command = plan

  assert {
    condition     = strcontains(google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"], "\nQIP_EVENT_FABRIC_LISTEN=$internal_ip:9200\n")
    error_message = "premise: the broker's Fabric listener is written"
  }

  assert {
    condition     = !strcontains(google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"], "network-interfaces/1") && !strcontains(google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"], "QIP_EVENT_FABRIC_LISTEN_REFLEX")
    error_message = "a broker with no Reflex interface reads one or listens on one; it would refuse to boot"
  }
}

run "a_broker_with_the_reflex_interface_listens_on_that_interfaces_own_address" {
  command = plan

  variables {
    reflex_access = {
      network_id            = "projects/test-project/global/networks/reflex"
      subnet_cidr           = "10.67.16.0/28"
      addresses             = { "10.0.20.10" = "10.67.16.10" }
      node_service_accounts = ["qip-dev-exec-newyork-1@test-project.iam.gserviceaccount.com"]
      node_subnet_cidrs     = ["10.67.0.0/20"]
    }
  }

  assert {
    condition     = strcontains(google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"], "\nQIP_EVENT_FABRIC_LISTEN=$internal_ip:9200\n")
    error_message = "the broker's Fabric listener changed when the Reflex interface was added"
  }

  assert {
    condition     = strcontains(google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"], "\nQIP_EVENT_FABRIC_LISTEN_REFLEX=$reflex_ip:9200\n")
    error_message = "the broker with a Reflex interface does not listen on it"
  }

  assert {
    condition     = strcontains(google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"], "if ! reflex_ip=\"$(curl -fs -H \"Metadata-Flavor: Google\" \\\n  http://metadata.google.internal/computeMetadata/v1/instance/network-interfaces/1/ip)\"; then")
    error_message = "the Reflex listener's address is not read from the second interface, or a failed read does not stop the broker"
  }

  assert {
    condition     = google_compute_instance_from_template.event_fabric_broker["10.0.20.10"].network_interface[1].network_ip == "10.67.16.10"
    error_message = "premise: the second interface the listener reads is on the broker's reserved Reflex address"
  }
}

# R12-SEC-9128, round 53 pass 3: the broker's replies to a node leave by its
# Reflex interface. The guest's default route leaves the first interface,
# the Fabric one, and a node's subnet is not the broker-access range, so
# without a policy rule a reply to the node would leave by Fabric and never
# arrive. Under reflex_access the template reads the second interface's
# gateway and MAC, each fatally, finds the device by that MAC, and sends
# everything sourced from the Reflex address to a table of its own whose
# default route is that gateway out of that device, before the environment
# file is written and the broker restarted. Without reflex_access none of it
# is rendered.
#
# Mutations: drop the `%{ if reflex_access ~}` guard around the routing (the
# first run's absence assertion fails); read the gateway from
# network-interfaces/0 (the second run's gateway assertions fail); drop the
# gateway read's `exit 1` (the second run's fail-closed assertion fails);
# set reflex_table=40000, the rule's priority, past the main table's rule at
# 32766 (the second run's priority assertion fails; the review of round 53's
# third pass found this passing every run here before that assertion).
#
# The review of the rework found that assertion reading only a plain
# `reflex_table=<n>` line, so `reflex_table+=00` after `reflex_table=338`
# made the priority 33800 and every run here still passed. The table and
# the priority are now numbers on the lines that use them, and the
# priority assertion reads the number on the rule line itself. The same
# review found the rule installed at boot alone; the template now writes
# the install as /etc/qip/reflex-route.sh, runs it before the broker
# starts, and has qip-reflex-route.timer run it every 15 seconds, doing
# nothing while the rule and the route are present and installing both
# when either is missing. The mutations each assertion below was run
# against are named beside it.

run "a_broker_without_the_reflex_interface_installs_no_reflex_route" {
  command = plan

  assert {
    condition     = strcontains(google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"], "\nsystemctl restart qip-fabricd.service\n")
    error_message = "premise: the rendered script restarts the broker"
  }

  assert {
    condition = (
      !strcontains(google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"], "/gateway)")
      && !strcontains(google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"], "/mac)")
      && !strcontains(google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"], "/sys/class/net/")
      && !strcontains(google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"], "ip -4 route")
      && !strcontains(google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"], "ip -4 rule")
    )
    error_message = "a broker with no Reflex interface reads a gateway or a MAC for one, or installs a route or rule; it has no network-interfaces/1 and would refuse to boot"
  }

  # Mutation: the timer's start moved below the guard's `%{ endif ~}`.
  assert {
    condition     = !strcontains(google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"], "reflex-route")
    error_message = "a broker with no Reflex interface writes, runs or times the Reflex route's re-check; it has no Reflex address to route from"
  }
}

run "a_broker_with_the_reflex_interface_routes_replies_from_its_reflex_address_out_of_that_interface" {
  command = plan

  variables {
    reflex_access = {
      network_id            = "projects/test-project/global/networks/reflex"
      subnet_cidr           = "10.67.16.0/28"
      addresses             = { "10.0.20.10" = "10.67.16.10" }
      node_service_accounts = ["qip-dev-exec-newyork-1@test-project.iam.gserviceaccount.com"]
      node_subnet_cidrs     = ["10.67.0.0/20"]
    }
  }

  assert {
    condition     = strcontains(google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"], "if ! reflex_gateway=\"$(curl -fs -H \"Metadata-Flavor: Google\" \\\n  http://metadata.google.internal/computeMetadata/v1/instance/network-interfaces/1/gateway)\"; then\n  echo \"refusing to start: reflex_access is set and the metadata server gave no gateway for the Reflex interface (network-interfaces/1)\" >&2\n  exit 1\nfi\n")
    error_message = "the Reflex route's gateway is not read from the second interface, or a failed read does not stop the broker"
  }

  assert {
    condition     = !strcontains(google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"], "network-interfaces/0/gateway")
    error_message = "the broker reads its Fabric interface's gateway; the Reflex route must leave by the Reflex gateway"
  }

  assert {
    condition     = strcontains(google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"], "if ! reflex_mac=\"$(curl -fs -H \"Metadata-Flavor: Google\" \\\n  http://metadata.google.internal/computeMetadata/v1/instance/network-interfaces/1/mac)\"; then\n  echo \"refusing to start: reflex_access is set and the metadata server gave no MAC for the Reflex interface (network-interfaces/1)\" >&2\n  exit 1\nfi\n")
    error_message = "the Reflex interface's MAC is not read from the second interface, or a failed read does not stop the broker"
  }

  assert {
    condition     = strcontains(google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"], "for address_file in /sys/class/net/*/address; do\n  [ \"$(cat \"$address_file\")\" = \"$reflex_mac\" ] || continue\n")
    error_message = "the Reflex device is not found by the second interface's MAC"
  }

  # The install, inside the script the boot and the timer both run: table
  # 338 written as a number on every line, routes replaced and the table's
  # rules cleared before its one rule is added. Mutations: the table written
  # as "$reflex_table" again; the rule-clearing loop dropped.
  assert {
    condition = alltrue([
      for line in [
        "\nip -4 route replace \"$reflex_gateway\" dev \"$reflex_device\" scope link table 338\n",
        "\nip -4 route replace default via \"$reflex_gateway\" dev \"$reflex_device\" table 338\n",
        "\nwhile ip -4 rule del table 338 2>/dev/null; do :; done\nip -4 rule add from \"$reflex_ip/32\" table 338 priority ",
      ] : strcontains(split("\nEOF\n", split("cat > /etc/qip/reflex-route.sh <<'EOF'\n", google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"])[1])[0], line)
    ])
    error_message = "the rule from the Reflex address and table 338's route via the Reflex gateway are not installed, idempotently, by /etc/qip/reflex-route.sh"
  }

  # The rule's priority is the number on the rule line, read from that line:
  # the one rule the script adds, below the main table's rule at 32766 or
  # the main table answers first and the replies leave by Fabric. Read here
  # rather than from an assignment, which a later compound assignment could
  # move. Mutations: `priority 40000`; `priority 32766`; `priority 0`;
  # `priority "$reflex_table"` with `reflex_table=338` and `reflex_table+=00`
  # above it (the review's probe); a second `ip -4 rule add` line.
  assert {
    condition = (
      length(regexall("ip -4 rule add ", google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"])) == 1
      && length(regexall("\nip -4 rule add from \"\\$reflex_ip/32\" table 338 priority [0-9]+\n", google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"])) == 1
      && try(tonumber(regex("\nip -4 rule add from \"\\$reflex_ip/32\" table 338 priority ([0-9]+)\n", google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"])[0]), 0) >= 1
      && try(tonumber(regex("\nip -4 rule add from \"\\$reflex_ip/32\" table 338 priority ([0-9]+)\n", google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"])[0]), 32766) <= 32765
    )
    error_message = "the rule from the Reflex address is not the one rule added, at a priority written as a number between 1 and 32765 on its own line; at or after the main table's rule at 32766 the main table's default route via the Fabric interface answers first and the replies leave by Fabric"
  }

  # The re-check: the script does nothing while the rule from the Reflex
  # address at priority 338 into table 338 and table 338's default route
  # via the Reflex gateway on the Reflex device are both present, and falls
  # through to the install when either is missing. Mutations: the check's
  # priority written as "339:"; its `exit 0` replaced by `true`.
  assert {
    condition     = strcontains(google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"], "\nset -euo pipefail\n. /etc/qip/reflex-route.vars\nif ip -4 rule show | awk -v from=\"$reflex_ip\" '$1 == \"338:\" && $2 == \"from\" && $3 == from && $4 == \"lookup\" && $5 == \"338\" { found = 1 } END { exit !found }' \\\n  && ip -4 route show table 338 | awk -v via=\"$reflex_gateway\" -v dev=\"$reflex_device\" '$1 == \"default\" && $2 == \"via\" && $3 == via && $4 == \"dev\" && $5 == dev { found = 1 } END { exit !found }'; then\n  exit 0\nfi\nip -4 route replace ")
    error_message = "the Reflex route script does not skip the install only while the rule at priority 338 into table 338 and that table's default route via the Reflex gateway are both present"
  }

  # The boot runs the script once, over this boot's values, before the
  # environment file and the restart. Mutations: the run moved below the
  # restart; the vars line dropping reflex_device.
  assert {
    condition     = strcontains(split("cat > /etc/qip/fabricd.env <<EOF", google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"])[0], "\ndeclare -p reflex_ip reflex_gateway reflex_device > /etc/qip/reflex-route.vars\nchmod 0600 /etc/qip/reflex-route.vars\ncat > /etc/qip/reflex-route.sh <<'EOF'\n") && strcontains(split("cat > /etc/qip/fabricd.env <<EOF", google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"])[0], "\nEOF\nchmod 0700 /etc/qip/reflex-route.sh\n/bin/bash /etc/qip/reflex-route.sh\n")
    error_message = "the Reflex route script is not written over this boot's address, gateway and device and run before the environment file and the restart, so the broker could serve before its replies can arrive"
  }

  # Between boots, the timer runs the same script every 15 seconds; it is
  # started, never enabled, after the boot's own run. Mutations: the
  # service's ExecStart pointed elsewhere; OnUnitActiveSec dropped; the
  # timer's start dropped.
  assert {
    condition     = strcontains(split("cat > /etc/qip/fabricd.env <<EOF", google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"])[0], "\n/bin/bash /etc/qip/reflex-route.sh\ncat > /etc/systemd/system/qip-reflex-route.service <<'EOF'\n[Unit]\nDescription=Reinstall the event-fabric broker's Reflex reply route when it is missing\n\n[Service]\nType=oneshot\nExecStart=/bin/bash /etc/qip/reflex-route.sh\nEOF\ncat > /etc/systemd/system/qip-reflex-route.timer <<'EOF'\n[Unit]\nDescription=Re-check the event-fabric broker's Reflex reply route every 15 seconds\n\n[Timer]\nOnActiveSec=15s\nOnUnitActiveSec=15s\nAccuracySec=1s\nEOF\nsystemctl daemon-reload\nsystemctl restart qip-reflex-route.timer\n")
    error_message = "the broker does not re-check its Reflex reply route between boots: no qip-reflex-route.timer running /etc/qip/reflex-route.sh every 15 seconds is written and started before the broker starts"
  }

  assert {
    condition     = !strcontains(google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"], "reflex_table") && !strcontains(google_compute_instance_template.event_fabric_broker[0].metadata["startup-script"], "systemctl enable qip-reflex-route")
    error_message = "the Reflex table or priority is written through a variable, which a later assignment could move, or the re-check timer is enabled, so a timer from an earlier boot could run before this boot's values are written"
  }

  assert {
    condition     = google_compute_instance_from_template.event_fabric_broker["10.0.20.10"].network_interface[1].network_ip == "10.67.16.10"
    error_message = "premise: the second interface whose gateway and MAC the script reads is on the broker's reserved Reflex address"
  }
}
